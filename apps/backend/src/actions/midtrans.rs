use laravel::http::client;
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha512};

use crate::config::services::{FrontendConfig, PaymentGateway};
use crate::models::{PaymentInstruction, PaymentInstructionStatus, PaymentMethod};

pub struct SnapChargeParams<'a> {
    pub payment_reference: &'a str,
    pub order_public_token: laravel::str::Uuid,
    pub gross_amount: i32,
    pub payment_method: PaymentMethod,
    pub customer_name: &'a str,
    pub customer_whatsapp: &'a str,
    pub expiry_seconds: i32,
}

#[derive(Deserialize)]
struct SnapTransactionResponse {
    redirect_url: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidtransWebhookAction {
    Paid,
    Expired,
    Ignore,
}

pub fn enabled_payments_for(method: PaymentMethod) -> &'static [&'static str] {
    match method {
        PaymentMethod::Qris => &["other_qris", "gopay", "shopeepay"],
        PaymentMethod::Ewallet => &["gopay", "shopeepay"],
        PaymentMethod::Va => &["bca_va", "bni_va", "bri_va", "echannel", "permata_va"],
        PaymentMethod::CashOnPickup => &[
            "other_qris",
            "gopay",
            "shopeepay",
            "bca_va",
            "bni_va",
            "bri_va",
            "echannel",
            "permata_va",
        ],
    }
}

pub fn build_payment_reference(kind: &str, record_id: i64) -> String {
    let ts = laravel::now().timestamp().as_millisecond();
    let token = laravel::str::uuid7().to_string();
    let suffix = &token[..8];
    format!("KT-{kind}-{record_id}-{ts}-{suffix}")
}

/// Request a Midtrans Snap Redirect checkout URL for an online bill.
/// Returns `Ok(None)` when Midtrans is not configured; falls back gracefully to
/// `PaymentInstruction::gateway_unavailable` on upstream network/API failure so
/// the local order record stays intact.
pub async fn create_snap_instruction(
    gateway: &PaymentGateway,
    frontend: &FrontendConfig,
    params: SnapChargeParams<'_>,
) -> laravel::Result<Option<PaymentInstruction>> {
    if !gateway.is_midtrans_configured() || params.gross_amount <= 0 {
        return Ok(None);
    }

    let Some(server_key) = gateway.midtrans_server_key() else {
        return Ok(None);
    };

    if !gateway.midtrans_is_production && !server_key.starts_with("SB-") {
        tracing::warn!(
            payment_reference = params.payment_reference,
            "MIDTRANS_IS_PRODUCTION=false but MIDTRANS_SERVER_KEY does not start with 'SB-' (check Sandbox vs Production key)"
        );
    } else if gateway.midtrans_is_production && server_key.starts_with("SB-") {
        tracing::warn!(
            payment_reference = params.payment_reference,
            "MIDTRANS_IS_PRODUCTION=true but MIDTRANS_SERVER_KEY starts with 'SB-' (Sandbox key cannot be used in Production)"
        );
    }

    let enabled = enabled_payments_for(params.payment_method);
    let expiry_minutes = u32::try_from(params.expiry_seconds.max(60)).unwrap_or(60).div_ceil(60);
    let finish_url = format!(
        "{}/pesanan/{}",
        frontend.url.trim_end_matches('/'),
        params.order_public_token
    );

    let mut payload = json!({
        "transaction_details": {
            "order_id": params.payment_reference,
            "gross_amount": params.gross_amount,
        },
        "customer_details": {
            "first_name": truncate_chars(params.customer_name, 50),
            "phone": truncate_chars(params.customer_whatsapp, 32),
        },
        "expiry": {
            "unit": "minutes",
            "duration": expiry_minutes,
        },
        "callbacks": {
            "finish": finish_url,
        },
    });

    if !enabled.is_empty() {
        payload["enabled_payments"] = json!(enabled);
    }

    let endpoint = format!("{}/snap/v1/transactions", gateway.midtrans_snap_base_url());
    let response = match client::post(&endpoint)
        .basic_auth(server_key, "")
        .accept_json()
        .timeout(15.seconds())
        .json(payload)
        .await
    {
        Ok(res) => res,
        Err(error) => {
            tracing::warn!(
                payment_reference = params.payment_reference,
                error = %error,
                "midtrans snap request failed"
            );
            return Ok(Some(PaymentInstruction::gateway_unavailable(
                Some("midtrans".to_owned()),
                Some(params.payment_reference.to_owned()),
            )));
        }
    };

    if !response.successful() {
        let body_preview = truncate_chars(response.text().as_ref(), 300);
        tracing::warn!(
            payment_reference = params.payment_reference,
            status = %response.status(),
            body = %body_preview,
            "midtrans snap returned non-2xx response"
        );
        return Ok(Some(PaymentInstruction::gateway_unavailable(
            Some("midtrans".to_owned()),
            Some(params.payment_reference.to_owned()),
        )));
    }

    let parsed: SnapTransactionResponse = match response.json() {
        Ok(body) => body,
        Err(error) => {
            tracing::warn!(
                payment_reference = params.payment_reference,
                error = %error,
                "midtrans snap response JSON decode failed"
            );
            return Ok(Some(PaymentInstruction::gateway_unavailable(
                Some("midtrans".to_owned()),
                Some(params.payment_reference.to_owned()),
            )));
        }
    };

    let Some(checkout_url) = parsed
        .redirect_url
        .filter(|url| is_allowed_midtrans_snap_url(url, gateway.midtrans_is_production))
    else {
        tracing::warn!(
            payment_reference = params.payment_reference,
            "midtrans snap response missing valid redirect_url"
        );
        return Ok(Some(PaymentInstruction::gateway_unavailable(
            Some("midtrans".to_owned()),
            Some(params.payment_reference.to_owned()),
        )));
    };

    Ok(Some(PaymentInstruction {
        status: PaymentInstructionStatus::Ready,
        provider: Some("midtrans".to_owned()),
        payment_reference: Some(params.payment_reference.to_owned()),
        checkout_url: Some(checkout_url),
        qris_payload: None,
        qris_image_url: None,
        va_bank: None,
        va_number: None,
        message: None,
    }))
}

/// Best-effort expiry of an unpaid Midtrans transaction using the `/v2/{order_id}/expire` API.
pub async fn expire_transaction(gateway: &PaymentGateway, payment_reference: &str) {
    if !gateway.is_midtrans_configured() || payment_reference.trim().is_empty() {
        return;
    }

    let Some(server_key) = gateway.midtrans_server_key() else {
        return;
    };

    let endpoint = format!("{}/v2/{{order_id}}/expire", gateway.midtrans_core_base_url());
    match client::post(&endpoint)
        .url_parameters([("order_id", payment_reference)])
        .basic_auth(server_key, "")
        .accept_json()
        .timeout(10.seconds())
        .await
    {
        Ok(response) if response.successful() => {
            tracing::debug!(payment_reference, "expired pending midtrans transaction");
        }
        Ok(response) => {
            tracing::debug!(
                payment_reference,
                status = %response.status(),
                "midtrans expire returned non-2xx (ignored)"
            );
        }
        Err(error) => {
            tracing::debug!(
                payment_reference,
                error = %error,
                "midtrans expire request failed (ignored)"
            );
        }
    }
}

/// Verify Midtrans official SHA-512 webhook signature in constant time:
/// `SHA512(order_id + status_code + gross_amount + server_key)`.
pub fn verify_notification_signature(
    order_id: &str,
    status_code: &str,
    gross_amount: &str,
    server_key: &str,
    provided_signature: &str,
) -> bool {
    let Ok(provided_bytes) = hex::decode(provided_signature.trim()) else {
        return false;
    };

    let mut hasher = Sha512::new();
    hasher.update(order_id.as_bytes());
    hasher.update(status_code.as_bytes());
    hasher.update(gross_amount.as_bytes());
    hasher.update(server_key.as_bytes());
    let expected = hasher.finalize();

    constant_time_eq(expected.as_slice(), &provided_bytes)
}

/// Parse Midtrans `gross_amount` (e.g. `"12000.00"` or `"12000"`) strictly as integer IDR.
/// Rejects negative values, malformed strings, and non-zero fractional cents.
pub fn parse_gross_amount_idr(raw: &str) -> Option<i32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let (integer_part, fractional_part) = match trimmed.split_once('.') {
        Some((int_p, frac_p)) => (int_p, Some(frac_p)),
        None => (trimmed, None),
    };

    if integer_part.is_empty() || !integer_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    if let Some(frac) = fractional_part
        && (frac.is_empty() || !frac.bytes().all(|b| b == b'0'))
    {
        return None;
    }

    integer_part.parse::<i32>().ok().filter(|value| *value >= 0)
}

pub fn map_notification_status(transaction_status: &str, fraud_status: Option<&str>) -> MidtransWebhookAction {
    match transaction_status.trim().to_ascii_lowercase().as_str() {
        "settlement" => MidtransWebhookAction::Paid,
        "capture" => match fraud_status.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            None | Some("accept") => MidtransWebhookAction::Paid,
            Some("deny") => MidtransWebhookAction::Expired,
            Some(_) => MidtransWebhookAction::Ignore,
        },
        "expire" | "cancel" | "deny" => MidtransWebhookAction::Expired,
        _ => MidtransWebhookAction::Ignore,
    }
}

fn is_allowed_midtrans_snap_url(url: &str, is_production: bool) -> bool {
    let expected_prefix = if is_production {
        "https://app.midtrans.com/"
    } else {
        "https://app.sandbox.midtrans.com/"
    };
    !url.chars().any(char::is_whitespace) && url.starts_with(expected_prefix)
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    value.trim().chars().take(max_chars).collect()
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }

    let mut diff: u8 = 0;
    for (&a, &b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }

    diff == 0
}
