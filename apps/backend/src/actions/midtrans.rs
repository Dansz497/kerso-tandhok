use laravel::http::client;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha512};

use crate::config::services::{FrontendConfig, PaymentGateway};
use crate::models::{PaymentInstruction, PaymentInstructionStatus, PaymentMethod};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum VaBank {
    #[default]
    Bca,
    Bni,
    Bri,
    Permata,
}

impl VaBank {
    pub fn as_midtrans_code(self) -> &'static str {
        match self {
            Self::Bca => "bca",
            Self::Bni => "bni",
            Self::Bri => "bri",
            Self::Permata => "permata",
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::Bca => "BCA",
            Self::Bni => "BNI",
            Self::Bri => "BRI",
            Self::Permata => "Permata",
        }
    }

    pub fn from_label(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "bca" => Some(Self::Bca),
            "bni" => Some(Self::Bni),
            "bri" => Some(Self::Bri),
            "permata" => Some(Self::Permata),
            _ => None,
        }
    }
}

pub struct ChargeParams<'a> {
    pub kind: &'a str,
    pub record_id: i64,
    pub order_public_token: laravel::str::Uuid,
    pub gross_amount: i32,
    pub payment_method: PaymentMethod,
    pub va_bank: Option<VaBank>,
    pub customer_name: &'a str,
    pub customer_whatsapp: &'a str,
    pub expiry_seconds: i32,
}

#[derive(Deserialize)]
struct CoreChargeResponse {
    status_code: Option<String>,
    status_message: Option<String>,
    qr_string: Option<String>,
    permata_va_number: Option<String>,
    #[serde(default)]
    va_numbers: Vec<CoreVaNumber>,
    #[serde(default)]
    actions: Vec<CoreAction>,
}

#[derive(Deserialize)]
struct CoreVaNumber {
    bank: Option<String>,
    va_number: Option<String>,
}

#[derive(Deserialize)]
struct CoreAction {
    name: Option<String>,
    url: Option<String>,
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
    let suffix = &token[token.len() - 8..];
    format!("KT-{kind}-{record_id}-{ts}-{suffix}")
}

/// Create a Midtrans payment instruction using Core API (`POST /v2/charge`) first so QRIS,
/// Virtual Account, and GoPay QR render natively on our own ticket page without slow Snap
/// redirects. Automatically falls back to Snap Redirect (`POST /snap/v1/transactions`) with a
/// fresh `order_id` if the Core API channel is unavailable or rejected.
///
/// Returns `Ok(None)` when Midtrans is not configured; returns `Ok(Some((reference, instruction)))`
/// where `reference` is the exact `order_id` accepted by Midtrans (or attempted on fallback).
pub async fn create_payment_instruction(
    gateway: &PaymentGateway,
    frontend: &FrontendConfig,
    params: ChargeParams<'_>,
) -> laravel::Result<Option<(String, PaymentInstruction)>> {
    if !gateway.is_midtrans_configured() || params.gross_amount <= 0 {
        return Ok(None);
    }

    let Some(server_key) = gateway.midtrans_server_key() else {
        return Ok(None);
    };

    warn_if_key_env_mismatch(gateway, server_key, params.kind, params.record_id);

    let core_reference = build_payment_reference(params.kind, params.record_id);
    if let Some(instruction) = try_core_charge(gateway, frontend, server_key, &core_reference, &params).await {
        return Ok(Some((core_reference, instruction)));
    }

    // Core API failed or channel not activated: fall back to Snap Redirect with a fresh order_id.
    let snap_reference = build_payment_reference(params.kind, params.record_id);
    let instruction = create_snap_instruction(gateway, frontend, server_key, &snap_reference, &params).await;

    Ok(Some((snap_reference, instruction)))
}

async fn try_core_charge(
    gateway: &PaymentGateway,
    frontend: &FrontendConfig,
    server_key: &str,
    payment_reference: &str,
    params: &ChargeParams<'_>,
) -> Option<PaymentInstruction> {
    let expiry_minutes = u32::try_from(params.expiry_seconds.max(60)).unwrap_or(60).div_ceil(60);
    let finish_url = format!(
        "{}/pesanan/{}",
        frontend.url.trim_end_matches('/'),
        params.order_public_token
    );

    let customer_details = json!({
        "first_name": truncate_chars(params.customer_name, 50),
        "phone": truncate_chars(params.customer_whatsapp, 32),
    });
    let transaction_details = json!({
        "order_id": payment_reference,
        "gross_amount": params.gross_amount,
    });
    let custom_expiry = json!({
        "expiry_duration": expiry_minutes,
        "unit": "minute",
    });

    let chosen_va_bank = params.va_bank.unwrap_or_default();
    let payload = match params.payment_method {
        PaymentMethod::Qris | PaymentMethod::CashOnPickup => json!({
            "payment_type": "qris",
            "transaction_details": transaction_details,
            "qris": { "acquirer": "gopay" },
            "customer_details": customer_details,
            "custom_expiry": custom_expiry,
        }),
        PaymentMethod::Va => json!({
            "payment_type": "bank_transfer",
            "transaction_details": transaction_details,
            "bank_transfer": { "bank": chosen_va_bank.as_midtrans_code() },
            "customer_details": customer_details,
            "custom_expiry": custom_expiry,
        }),
        PaymentMethod::Ewallet => json!({
            "payment_type": "gopay",
            "transaction_details": transaction_details,
            "gopay": {
                "enable_callback": true,
                "callback_url": finish_url,
            },
            "customer_details": customer_details,
            "custom_expiry": custom_expiry,
        }),
    };

    let endpoint = format!("{}/v2/charge", gateway.midtrans_core_base_url());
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
                payment_reference,
                error = %error,
                "midtrans core charge failed; falling back to snap"
            );
            return None;
        }
    };

    if !response.successful() {
        let body_preview = truncate_chars(response.text().as_ref(), 300);
        tracing::warn!(
            payment_reference,
            status = %response.status(),
            body = %body_preview,
            "midtrans core charge returned non-2xx; falling back to snap"
        );
        return None;
    }

    let parsed: CoreChargeResponse = match response.json() {
        Ok(body) => body,
        Err(error) => {
            tracing::warn!(
                payment_reference,
                error = %error,
                "midtrans core charge JSON decode failed; falling back to snap"
            );
            return None;
        }
    };

    if parsed.status_code.as_deref() != Some("201") {
        tracing::warn!(
            payment_reference,
            status_code = ?parsed.status_code,
            status_message = ?parsed.status_message,
            "midtrans core charge rejected; falling back to snap"
        );
        return None;
    }

    match params.payment_method {
        PaymentMethod::Qris | PaymentMethod::CashOnPickup | PaymentMethod::Ewallet => {
            let qr_payload = parsed
                .qr_string
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty());
            let qr_image_url = if qr_payload.is_some() {
                // Prefer rendering local QR from `qr_string` for instant display without remote image lag.
                None
            } else {
                extract_qr_image_url(&parsed.actions, gateway.midtrans_is_production)
            };

            if qr_payload.is_none() && qr_image_url.is_none() {
                tracing::warn!(
                    payment_reference,
                    "midtrans core charge missing qr_string and qr image URL; falling back to snap"
                );
                return None;
            }

            let message = match params.payment_method {
                PaymentMethod::Ewallet => "Pindai kode QR di atas lewat GoPay atau aplikasi e-wallet Anda.",
                _ => "Pindai kode QRIS di atas lewat GoPay, DANA, OVO, ShopeePay, atau m-banking.",
            };

            Some(PaymentInstruction {
                status: PaymentInstructionStatus::Ready,
                provider: Some("midtrans".to_owned()),
                payment_reference: Some(payment_reference.to_owned()),
                checkout_url: None,
                qris_payload: qr_payload,
                qris_image_url: qr_image_url,
                va_bank: None,
                va_number: None,
                message: Some(message.to_owned()),
            })
        }
        PaymentMethod::Va => {
            let (bank_label, va_number) = extract_va_details(&parsed, chosen_va_bank)?;

            Some(PaymentInstruction {
                status: PaymentInstructionStatus::Ready,
                provider: Some("midtrans".to_owned()),
                payment_reference: Some(payment_reference.to_owned()),
                checkout_url: None,
                qris_payload: None,
                qris_image_url: None,
                va_bank: Some(bank_label),
                va_number: Some(va_number),
                message: Some("Transfer sesuai total tagihan ke nomor Virtual Account di atas.".to_owned()),
            })
        }
    }
}

async fn create_snap_instruction(
    gateway: &PaymentGateway,
    frontend: &FrontendConfig,
    server_key: &str,
    payment_reference: &str,
    params: &ChargeParams<'_>,
) -> PaymentInstruction {
    let enabled = enabled_payments_for(params.payment_method);
    let expiry_minutes = u32::try_from(params.expiry_seconds.max(60)).unwrap_or(60).div_ceil(60);
    let finish_url = format!(
        "{}/pesanan/{}",
        frontend.url.trim_end_matches('/'),
        params.order_public_token
    );

    let mut payload = json!({
        "transaction_details": {
            "order_id": payment_reference,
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
                payment_reference,
                error = %error,
                "midtrans snap request failed"
            );
            return PaymentInstruction::gateway_unavailable(
                Some("midtrans".to_owned()),
                Some(payment_reference.to_owned()),
            );
        }
    };

    if !response.successful() {
        let body_preview = truncate_chars(response.text().as_ref(), 300);
        tracing::warn!(
            payment_reference,
            status = %response.status(),
            body = %body_preview,
            "midtrans snap returned non-2xx response"
        );
        return PaymentInstruction::gateway_unavailable(
            Some("midtrans".to_owned()),
            Some(payment_reference.to_owned()),
        );
    }

    let parsed: SnapTransactionResponse = match response.json() {
        Ok(body) => body,
        Err(error) => {
            tracing::warn!(
                payment_reference,
                error = %error,
                "midtrans snap response JSON decode failed"
            );
            return PaymentInstruction::gateway_unavailable(
                Some("midtrans".to_owned()),
                Some(payment_reference.to_owned()),
            );
        }
    };

    let Some(checkout_url) = parsed
        .redirect_url
        .filter(|url| is_allowed_midtrans_snap_url(url, gateway.midtrans_is_production))
    else {
        tracing::warn!(payment_reference, "midtrans snap response missing valid redirect_url");
        return PaymentInstruction::gateway_unavailable(
            Some("midtrans".to_owned()),
            Some(payment_reference.to_owned()),
        );
    };

    PaymentInstruction {
        status: PaymentInstructionStatus::Ready,
        provider: Some("midtrans".to_owned()),
        payment_reference: Some(payment_reference.to_owned()),
        checkout_url: Some(checkout_url),
        qris_payload: None,
        qris_image_url: None,
        va_bank: None,
        va_number: None,
        message: None,
    }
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
/// `SHA512(order_id + status_code + gross_amount + signing_key)`.
pub fn verify_notification_signature(
    order_id: &str,
    status_code: &str,
    gross_amount: &str,
    signing_key: &str,
    provided_signature: &str,
) -> bool {
    let Ok(provided_bytes) = hex::decode(provided_signature.trim()) else {
        return false;
    };

    let mut hasher = Sha512::new();
    hasher.update(order_id.as_bytes());
    hasher.update(status_code.as_bytes());
    hasher.update(gross_amount.as_bytes());
    hasher.update(signing_key.as_bytes());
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

/// Map Midtrans `transaction_status` + `fraud_status` while strictly binding the signed
/// `status_code` field. Midtrans SHA-512 `signature_key` covers only
/// `order_id + status_code + gross_amount + signing_key` (without delimiters or
/// `transaction_status`), so rejecting mismatched/malformed `status_code` values prevents
/// replaying a signed `201` (`pending`) or `202` (`expire`/`deny`) notification with a forged
/// `transaction_status: "settlement"` or shifting digits from `status_code` into `gross_amount`.
pub fn map_notification_status(
    status_code: &str,
    transaction_status: &str,
    fraud_status: Option<&str>,
) -> Option<MidtransWebhookAction> {
    let code = status_code.trim();
    if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    match transaction_status.trim().to_ascii_lowercase().as_str() {
        "settlement" => (code == "200").then_some(MidtransWebhookAction::Paid),
        "capture" => match fraud_status.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            None | Some("accept") => (code == "200").then_some(MidtransWebhookAction::Paid),
            Some("challenge") => matches!(code, "200" | "201").then_some(MidtransWebhookAction::Ignore),
            Some("deny") => matches!(code, "200" | "202").then_some(MidtransWebhookAction::Expired),
            Some(_) => None,
        },
        "pending" => (code == "201").then_some(MidtransWebhookAction::Ignore),
        "expire" => matches!(code, "200" | "202" | "407").then_some(MidtransWebhookAction::Expired),
        "cancel" | "deny" => matches!(code, "200" | "202").then_some(MidtransWebhookAction::Expired),
        "authorize" | "refund" | "partial_refund" | "chargeback" | "partial_chargeback" => {
            Some(MidtransWebhookAction::Ignore)
        }
        _ => None,
    }
}

fn warn_if_key_env_mismatch(gateway: &PaymentGateway, server_key: &str, kind: &str, record_id: i64) {
    if !gateway.midtrans_is_production && !server_key.starts_with("SB-") {
        tracing::warn!(
            kind,
            record_id,
            "MIDTRANS_IS_PRODUCTION=false but MIDTRANS_SERVER_KEY does not start with 'SB-' (check Sandbox vs Production key)"
        );
    } else if gateway.midtrans_is_production && server_key.starts_with("SB-") {
        tracing::warn!(
            kind,
            record_id,
            "MIDTRANS_IS_PRODUCTION=true but MIDTRANS_SERVER_KEY starts with 'SB-' (Sandbox key cannot be used in Production)"
        );
    }
}

fn extract_qr_image_url(actions: &[CoreAction], is_production: bool) -> Option<String> {
    let preferred = ["generate-qr-code-v2", "generate-qr-code"];
    for target in preferred {
        if let Some(url) = actions
            .iter()
            .find(|action| action.name.as_deref() == Some(target))
            .and_then(|action| action.url.as_deref())
            .filter(|url| is_allowed_midtrans_core_url(url, is_production))
        {
            return Some(url.to_owned());
        }
    }

    None
}

fn extract_va_details(response: &CoreChargeResponse, fallback_bank: VaBank) -> Option<(String, String)> {
    if let Some(entry) = response.va_numbers.first()
        && let Some(number) = entry
            .va_number
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
    {
        let label = entry
            .bank
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(format_bank_label)
            .unwrap_or_else(|| fallback_bank.display_label().to_owned());
        return Some((label, number.to_owned()));
    }

    if let Some(number) = response
        .permata_va_number
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return Some(("Permata".to_owned(), number.to_owned()));
    }

    None
}

fn format_bank_label(raw: &str) -> String {
    match raw.to_ascii_lowercase().as_str() {
        "bca" => "BCA".to_owned(),
        "bni" => "BNI".to_owned(),
        "bri" => "BRI".to_owned(),
        "permata" => "Permata".to_owned(),
        other => other.to_ascii_uppercase(),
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

fn is_allowed_midtrans_core_url(url: &str, is_production: bool) -> bool {
    let expected_prefix = if is_production {
        "https://api.midtrans.com/"
    } else {
        "https://api.sandbox.midtrans.com/"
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
