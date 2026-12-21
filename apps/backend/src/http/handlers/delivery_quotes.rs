use laravel::prelude::*;
use serde::Serialize;

use crate::actions::delivery::{self, DeliveryQuote};
use crate::models::Setting;

#[derive(Serialize)]
pub struct DeliveryQuoteResponse {
    pub data: DeliveryQuote,
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreDeliveryQuote {
    #[validate(between(-90.0, 90.0))]
    pub lat: f64,
    #[validate(between(-180.0, 180.0))]
    pub lng: f64,
}

pub async fn store(
    Valid(form): Valid<StoreDeliveryQuote>,
) -> laravel::Result<Json<DeliveryQuoteResponse>> {
    let setting = Setting::current().await?;
    let quote = delivery::quote(&setting, form.lat, form.lng)?;

    Ok(Json(DeliveryQuoteResponse { data: quote }))
}
