use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde::Serialize;

use crate::models::{AdminPolicy, Setting};

#[derive(Serialize)]
pub struct AdminSettingResponse {
    pub data: Setting,
}

#[laravel::input(fills = Setting)]
#[validate(authorize(AdminPolicy::manage))]
pub struct UpdateSetting {
    #[validate(required, max_length(255))]
    pub store_name: Sometimes<String>,
    pub is_open: Sometimes<bool>,
    #[validate(between(-90.0, 90.0))]
    pub store_lat: Sometimes<Option<f64>>,
    #[validate(between(-180.0, 180.0))]
    pub store_lng: Sometimes<Option<f64>>,
    #[validate(min_value(0))]
    pub delivery_rate_per_km: Sometimes<i32>,
    #[validate(min_value(1))]
    pub max_delivery_radius_meters: Sometimes<i32>,
    #[validate(min_value(1))]
    pub payment_countdown_seconds: Sometimes<i32>,
    #[validate(min_value(0))]
    pub payment_grace_seconds: Sometimes<i32>,
    #[validate(min_value(0))]
    pub max_add_on_count: Sometimes<Option<i16>>,
    pub daily_ticket_reset: Sometimes<bool>,
    #[validate(max_length(32))]
    pub admin_whatsapp: Sometimes<Option<String>>,
    #[validate(max_length(255))]
    pub open_hours_text: Sometimes<Option<String>>,
}

pub async fn show() -> laravel::Result<Json<AdminSettingResponse>> {
    let setting = Setting::current().await?;

    Ok(Json(AdminSettingResponse { data: setting }))
}

pub async fn update(
    Valid(form): Valid<UpdateSetting>,
) -> laravel::Result<Json<AdminSettingResponse>> {
    let mut setting = Setting::current().await?;

    update!(setting { ..form }).await?;

    Ok(Json(AdminSettingResponse { data: setting }))
}
