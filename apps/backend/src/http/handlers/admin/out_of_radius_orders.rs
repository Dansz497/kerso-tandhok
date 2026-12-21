use laravel::prelude::*;

use crate::actions::orders;
use crate::http::handlers::orders::{OrderDetailResponse, OrderResource};
use crate::models::{AdminPolicy, Order, Setting};

#[laravel::input]
#[validate(authorize(AdminPolicy::manage))]
pub struct SetOutOfRadiusFee {
    #[validate(min_value(0))]
    pub delivery_fee: i32,
}

pub async fn update(
    order: Order,
    Valid(form): Valid<SetOutOfRadiusFee>,
) -> laravel::Result<Json<OrderDetailResponse>> {
    let order = orders::set_out_of_radius_fee(order, form.delivery_fee).await?;
    let setting = Setting::current().await?;
    let waiting = orders::waiting_count(&order, &setting).await?;

    Ok(Json(OrderDetailResponse {
        data: OrderResource::from_model(order, waiting, &setting),
    }))
}
