use hmac::{Hmac, KeyInit, Mac};
use laravel::config::Section;
use laravel::prelude::*;
use laravel::str::Uuid;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::actions::midtrans::{self, MidtransWebhookAction};
use crate::actions::orders::{self, PaymentWebhookParams, WebhookOutcome, WebhookPaymentStatus};
use crate::config::services::PaymentGateway;
use crate::http::handlers::orders::OrderResource;
use crate::models::Setting;

type HmacSha256 = Hmac<Sha256>;

#[derive(Serialize)]
pub struct PaymentWebhookResponse {
    pub outcome: WebhookOutcome,
    pub data: OrderResource,
}

#[laravel::input]
#[validate(anyone)]
pub struct StorePaymentWebhook {
    pub order_public_token: Option<Uuid>,
    pub addon_public_token: Option<Uuid>,
    #[validate(max_length(255))]
    pub payment_reference: Option<String>,
    pub status: WebhookPaymentStatus,
    #[validate(min_value(0))]
    pub paid_amount: Option<i32>,
    #[validate(max_length(255))]
    pub event_id: Option<String>,
}

#[derive(Deserialize)]
struct MidtransNotification {
    order_id: String,
    status_code: String,
    gross_amount: String,
    signature_key: String,
    transaction_status: String,
    fraud_status: Option<String>,
    transaction_id: Option<String>,
}

pub async fn store(
    Params(provider): Params<String>,
    gateway: Section<PaymentGateway>,
    request: Request,
) -> laravel::Result<Json<PaymentWebhookResponse>> {
    let raw_body = request.content().or_abort(400)?;

    // Official Midtrans HTTP notification uses JSON body `signature_key` (SHA-512)
    // when no custom `x-payment-signature` HMAC header is sent.
    if provider.eq_ignore_ascii_case("midtrans") && request.header("x-payment-signature").is_none() {
        if let Some(signing_key) = gateway.midtrans_webhook_signing_key() {
            return handle_midtrans_notification(raw_body, signing_key).await;
        }

        if gateway
            .webhook_secret
            .as_deref()
            .is_none_or(|value| value.trim().is_empty())
        {
            return Err(laravel::abort(503));
        }

        return Err(laravel::abort(401));
    }

    let secret = gateway
        .webhook_secret
        .as_deref()
        .filter(|value| !value.is_empty())
        .or_abort(503)?;

    let signature = request.header("x-payment-signature").or_abort(401)?;

    verify_signature(secret, raw_body, signature)?;

    let form: StorePaymentWebhook = request.validate().await?;
    let (order, outcome) = orders::handle_payment_webhook(PaymentWebhookParams {
        provider,
        order_public_token: form.order_public_token,
        addon_public_token: form.addon_public_token,
        payment_reference: form.payment_reference,
        status: form.status,
        paid_amount: form.paid_amount,
        event_id: form.event_id,
    })
    .await?;

    let setting = Setting::current().await?;
    let waiting = orders::waiting_count(&order, &setting).await?;

    Ok(Json(PaymentWebhookResponse {
        outcome,
        data: OrderResource::from_model(order, waiting, &setting),
    }))
}

async fn handle_midtrans_notification(
    raw_body: &[u8],
    server_key: &str,
) -> laravel::Result<Json<PaymentWebhookResponse>> {
    let notification: MidtransNotification = serde_json::from_slice(raw_body).map_err(|_| laravel::abort(400))?;

    if !midtrans::verify_notification_signature(
        &notification.order_id,
        &notification.status_code,
        &notification.gross_amount,
        server_key,
        &notification.signature_key,
    ) {
        return Err(laravel::abort(401));
    }

    let paid_amount = midtrans::parse_gross_amount_idr(&notification.gross_amount);
    let action = midtrans::map_notification_status(
        &notification.status_code,
        &notification.transaction_status,
        notification.fraud_status.as_deref(),
    )
    .or_abort(401)?;

    let setting = Setting::current().await?;

    if action == MidtransWebhookAction::Ignore {
        let order = orders::find_order_by_payment_reference(&notification.order_id).await?;
        let waiting = orders::waiting_count(&order, &setting).await?;
        return Ok(Json(PaymentWebhookResponse {
            outcome: WebhookOutcome::Ignored,
            data: OrderResource::from_model(order, waiting, &setting),
        }));
    }

    let status = match action {
        MidtransWebhookAction::Paid => WebhookPaymentStatus::Paid,
        MidtransWebhookAction::Expired => WebhookPaymentStatus::Expired,
        MidtransWebhookAction::Ignore => unreachable!(),
    };

    let (order, outcome) = orders::handle_payment_webhook(PaymentWebhookParams {
        provider: "midtrans".to_owned(),
        order_public_token: None,
        addon_public_token: None,
        payment_reference: Some(notification.order_id),
        status,
        paid_amount,
        event_id: notification.transaction_id,
    })
    .await?;

    let waiting = orders::waiting_count(&order, &setting).await?;

    Ok(Json(PaymentWebhookResponse {
        outcome,
        data: OrderResource::from_model(order, waiting, &setting),
    }))
}

fn verify_signature(secret: &str, payload: &[u8], header_value: &str) -> laravel::Result<()> {
    let hex_digest = header_value.trim().trim_start_matches("sha256=");
    let provided = hex::decode(hex_digest).map_err(|_| laravel::abort(401))?;

    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).map_err(|_| laravel::abort(500))?;
    mac.update(payload);
    mac.verify_slice(&provided).map_err(|_| laravel::abort(401))?;

    Ok(())
}
