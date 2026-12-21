use laravel::validation::invalid;
use serde::Serialize;

use crate::models::Setting;

const EARTH_RADIUS_METERS: f64 = 6_371_000.0;

#[derive(Debug, Clone, Serialize)]
pub struct DeliveryQuote {
    pub distance_meters: i32,
    pub rate_per_km: i32,
    pub max_radius_meters: i32,
    pub is_out_of_radius: bool,
    pub delivery_fee: Option<i32>,
    pub currency: &'static str,
    pub requires_admin_whatsapp: bool,
    pub admin_whatsapp: Option<String>,
}

/// Calculates great-circle distance in whole meters using the Haversine formula.
pub fn haversine_meters(lat1: f64, lng1: f64, lat2: f64, lng2: f64) -> i32 {
    let lat1_rad = lat1.to_radians();
    let lat2_rad = lat2.to_radians();
    let d_lat = (lat2 - lat1).to_radians();
    let d_lng = (lng2 - lng1).to_radians();

    let sin_half_lat = (d_lat / 2.0).sin();
    let sin_half_lng = (d_lng / 2.0).sin();
    let a = sin_half_lat * sin_half_lat
        + lat1_rad.cos() * lat2_rad.cos() * sin_half_lng * sin_half_lng;
    let c = 2.0 * a.sqrt().atan2((1.0 - a).max(0.0).sqrt());

    (EARTH_RADIUS_METERS * c).round() as i32
}

pub fn quote(setting: &Setting, lat: f64, lng: f64) -> laravel::Result<DeliveryQuote> {
    let (Some(store_lat), Some(store_lng)) = (setting.store_lat, setting.store_lng) else {
        invalid!(store_coordinates => "Koordinat warung belum diatur oleh admin.");
    };

    let distance_meters = haversine_meters(store_lat, store_lng, lat, lng);
    let is_out_of_radius = setting.is_out_of_radius(distance_meters);
    let delivery_fee = (!is_out_of_radius).then(|| setting.delivery_fee_for_meters(distance_meters));

    Ok(DeliveryQuote {
        distance_meters,
        rate_per_km: setting.delivery_rate_per_km,
        max_radius_meters: setting.max_delivery_radius_meters,
        is_out_of_radius,
        delivery_fee,
        currency: "IDR",
        requires_admin_whatsapp: is_out_of_radius,
        admin_whatsapp: setting.admin_whatsapp.clone(),
    })
}
