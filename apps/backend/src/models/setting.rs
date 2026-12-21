use laravel::model::{create, model};
use laravel::time::Timestamp;

#[model]
pub struct Setting {
    pub id: i64,
    #[default]
    pub store_name: String,
    #[default]
    pub is_open: bool,
    pub store_lat: Option<f64>,
    pub store_lng: Option<f64>,
    #[default]
    pub delivery_rate_per_km: i32,
    #[default]
    pub max_delivery_radius_meters: i32,
    #[default]
    pub payment_countdown_seconds: i32,
    #[default]
    pub payment_grace_seconds: i32,
    #[default]
    pub max_add_on_count: Option<i16>,
    #[default]
    pub daily_ticket_reset: bool,
    pub admin_whatsapp: Option<String>,
    pub open_hours_text: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Setting {
    pub async fn current() -> laravel::Result<Self> {
        if let Some(setting) = Self::query().order_by(Self::id.asc()).first().await? {
            return Ok(setting);
        }

        create!(Self {}).await
    }

    pub fn has_store_coordinates(&self) -> bool {
        self.store_lat.is_some() && self.store_lng.is_some()
    }

    /// Proportional delivery fee without ceil or 1 km minimum (`Math.round(meters / 1000 * rate)`).
    pub fn delivery_fee_for_meters(&self, distance_meters: i32) -> i32 {
        let meters = i64::from(distance_meters.max(0));
        let rate = i64::from(self.delivery_rate_per_km.max(0));

        ((meters * rate + 500) / 1000) as i32
    }

    pub fn is_out_of_radius(&self, distance_meters: i32) -> bool {
        distance_meters > self.max_delivery_radius_meters
    }
}
