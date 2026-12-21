use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::actions::orders::{self, SwitchFulfillmentParams};
use crate::http::handlers::orders::{OrderDetailResponse, OrderResource};
use crate::models::{ActorType, FulfillmentMethod, Order, Setting, User};

#[laravel::input]
#[validate(anyone)]
pub struct StoreFulfillmentSwitch {
    pub fulfillment_method: FulfillmentMethod,
    pub scheduled_pickup_at: Option<Timestamp>,
    #[validate(max_length(500))]
    pub delivery_address: Option<String>,
    #[validate(between(-90.0, 90.0))]
    pub delivery_lat: Option<f64>,
    #[validate(between(-180.0, 180.0))]
    pub delivery_lng: Option<f64>,
}

pub async fn store(
    order: Order,
    auth: Auth<User>,
    Valid(form): Valid<StoreFulfillmentSwitch>,
) -> laravel::Result<Json<OrderDetailResponse>> {
    let actor_type = if auth.check().await? {
        ActorType::Member
    } else {
        ActorType::Guest
    };

    let order = orders::switch_fulfillment(
        order,
        SwitchFulfillmentParams {
            fulfillment_method: form.fulfillment_method,
            scheduled_pickup_at: form.scheduled_pickup_at,
            delivery_address: form.delivery_address,
            delivery_lat: form.delivery_lat,
            delivery_lng: form.delivery_lng,
        },
        actor_type,
    )
    .await?;

    let setting = Setting::current().await?;
    let waiting = orders::waiting_count(&order, &setting).await?;

    Ok(Json(OrderDetailResponse {
        data: OrderResource::from_model(order, waiting, &setting),
    }))
}
