use laravel::config::Section;
use laravel::prelude::*;
use serde::Serialize;

use crate::config::services::{PaymentGateway, SocialAuthConfig};
use crate::models::Setting;

#[derive(Serialize)]
pub struct StoreResponse {
    pub data: StoreStatus,
}

#[derive(Serialize)]
pub struct StoreStatus {
    pub store_name: String,
    pub is_open: bool,
    pub open_hours_text: Option<String>,
    pub admin_whatsapp: Option<String>,
    pub currency: &'static str,
    pub delivery: DeliveryConfig,
    pub payment: PaymentConfig,
    pub ordering: OrderingConfig,
    pub auth: AuthConfig,
}

#[derive(Serialize)]
pub struct DeliveryConfig {
    pub rate_per_km: i32,
    pub max_radius_meters: i32,
    pub has_store_coordinates: bool,
}

#[derive(Serialize)]
pub struct PaymentConfig {
    pub countdown_seconds: i32,
    pub grace_seconds: i32,
    pub gateway_configured: bool,
}

#[derive(Serialize)]
pub struct OrderingConfig {
    pub max_add_on_count: Option<i16>,
    pub daily_ticket_reset: bool,
}

#[derive(Serialize)]
pub struct AuthConfig {
    pub whatsapp_otp: bool,
    pub google_configured: bool,
    pub google_redirect_path: &'static str,
}

impl StoreStatus {
    fn from_setting(
        setting: Setting,
        gateway: &PaymentGateway,
        social: &SocialAuthConfig,
    ) -> Self {
        let has_store_coordinates = setting.has_store_coordinates();

        Self {
            store_name: setting.store_name,
            is_open: setting.is_open,
            open_hours_text: setting.open_hours_text,
            admin_whatsapp: setting.admin_whatsapp,
            currency: "IDR",
            delivery: DeliveryConfig {
                rate_per_km: setting.delivery_rate_per_km,
                max_radius_meters: setting.max_delivery_radius_meters,
                has_store_coordinates,
            },
            payment: PaymentConfig {
                countdown_seconds: setting.payment_countdown_seconds,
                grace_seconds: setting.payment_grace_seconds,
                gateway_configured: gateway.is_configured(),
            },
            ordering: OrderingConfig {
                max_add_on_count: setting.max_add_on_count,
                daily_ticket_reset: setting.daily_ticket_reset,
            },
            auth: AuthConfig {
                whatsapp_otp: social.is_whatsapp_otp_enabled(),
                google_configured: social.is_google_configured(),
                google_redirect_path: "/auth/google/redirect",
            },
        }
    }
}

pub async fn show(
    gateway: Section<PaymentGateway>,
    social: Section<SocialAuthConfig>,
) -> laravel::Result<Json<StoreResponse>> {
    let setting = Setting::current().await?;

    Ok(Json(StoreResponse {
        data: StoreStatus::from_setting(setting, &gateway, &social),
    }))
}
