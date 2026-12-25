use laravel::auth::Auth;
use laravel::auth::social::Provider;
use laravel::config::Section;
use laravel::http::NoContent;
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::member_auth::{self, OtpRequestResult};
use crate::actions::orders;
use crate::config::services::{AppSecretConfig, SocialAuthConfig};
use crate::http::handlers::orders::OrderResource;
use crate::models::{Order, OrderAddon, OrderItem, Setting, User};

#[derive(Serialize)]
pub struct OtpRequestResponse {
    pub data: OtpRequestResult,
}

#[derive(Serialize)]
pub struct MemberResponse {
    pub data: MemberResource,
}

#[derive(Serialize)]
pub struct MemberResource {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub whatsapp: Option<String>,
    pub provider: Option<Provider>,
    pub is_admin: bool,
    pub has_promo_access: bool,
}

#[derive(Serialize)]
pub struct MemberOrdersResponse {
    pub data: Vec<OrderResource>,
    pub meta: MemberOrdersMeta,
}

#[derive(Serialize)]
pub struct MemberOrdersMeta {
    pub total: usize,
}

impl From<User> for MemberResource {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            name: user.name,
            email: user.email,
            whatsapp: user.whatsapp,
            provider: user.provider,
            is_admin: user.is_admin,
            has_promo_access: true,
        }
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct RequestWhatsAppOtp {
    #[validate(required, max_length(32))]
    pub whatsapp: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct VerifyWhatsAppOtp {
    #[validate(required, max_length(32))]
    pub whatsapp: String,
    #[validate(required, max_length(12))]
    pub code: String,
    #[validate(max_length(100))]
    pub name: Option<String>,
    #[serde(default = "default_remember")]
    pub remember: bool,
}

fn default_remember() -> bool {
    true
}

pub async fn request_whatsapp_otp(
    social: Section<SocialAuthConfig>,
    secret: Section<AppSecretConfig>,
    request: Request,
) -> laravel::Result<Json<OtpRequestResponse>> {
    if !social.is_whatsapp_otp_enabled() {
        return Err(laravel::abort(404));
    }

    let form: RequestWhatsAppOtp = request.validate().await?;
    let signing_key = secret.otp_signing_key()?;
    let result = member_auth::request_whatsapp_otp(&form.whatsapp, signing_key).await?;

    Ok(Json(OtpRequestResponse { data: result }))
}

pub async fn verify_whatsapp_otp(
    auth: Auth<User>,
    social: Section<SocialAuthConfig>,
    secret: Section<AppSecretConfig>,
    request: Request,
) -> laravel::Result<Json<MemberResponse>> {
    if !social.is_whatsapp_otp_enabled() {
        return Err(laravel::abort(404));
    }

    let form: VerifyWhatsAppOtp = request.validate().await?;
    let signing_key = secret.otp_signing_key()?;
    let user = member_auth::verify_whatsapp_otp(&form.whatsapp, &form.code, form.name.as_deref(), signing_key).await?;

    auth.login(&user).remember(form.remember).await?;

    Ok(Json(MemberResponse {
        data: MemberResource::from(user),
    }))
}

pub async fn show(Authenticated(user): Authenticated<User>) -> Json<MemberResponse> {
    Json(MemberResponse {
        data: MemberResource::from(user),
    })
}

pub async fn destroy(auth: Auth<User>) -> laravel::Result<NoContent> {
    auth.logout().await?;

    Ok(NoContent)
}

pub async fn orders_index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<MemberOrdersResponse>> {
    let setting = Setting::current().await?;

    let member_orders = Order::query()
        .filter(Order::user_id.eq(user.id))
        .with((
            Order::items.query(|items| {
                items
                    .order_by(OrderItem::addon_batch.asc())
                    .order_by(OrderItem::id.asc())
            }),
            Order::addons.query(|addons| addons.order_by(OrderAddon::id.asc())),
        ))
        .order_by(Order::created_at.desc())
        .order_by(Order::id.desc())
        .get()
        .await?;

    let mut resources = Vec::with_capacity(member_orders.len());

    for order in member_orders {
        let waiting = orders::waiting_count(&order, &setting).await?;
        resources.push(OrderResource::from_model(order, waiting, &setting));
    }

    let total = resources.len();

    Ok(Json(MemberOrdersResponse {
        data: resources,
        meta: MemberOrdersMeta { total },
    }))
}
