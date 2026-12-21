use hmac::{Hmac, KeyInit, Mac};
use laravel::config::Section;
use laravel::prelude::*;
use laravel::str::Uuid;
use serde::Serialize;
use sha2::Sha256;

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

pub async fn store(
    Params(provider): Params<String>,
    gateway: Section<PaymentGateway>,
    request: Request,
) -> laravel::Result<Json<PaymentWebhookResponse>> {
    let secret = gateway
        .webhook_secret
        .as_deref()
        .filter(|value| !value.is_empty())
        .or_abort(503)?;

    let raw_body = request.content().or_abort(400)?;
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

fn verify_signature(secret: &str, payload: &[u8], header_value: &str) -> laravel::Result<()> {
    let hex_digest = header_value.trim().trim_start_matches("sha256=");
    let provided = hex::decode(hex_digest).map_err(|_| laravel::abort(401))?;

    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).map_err(|_| laravel::abort(500))?;
    mac.update(payload);
    mac.verify_slice(&provided)
        .map_err(|_| laravel::abort(401))?;

    Ok(())
}
