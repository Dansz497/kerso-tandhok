use laravel::prelude::*;

use crate::actions::orders;
use crate::http::handlers::orders::{OrderDetailResponse, OrderResource};
use crate::models::{AdminPolicy, Order, OrderStatus, Setting};

#[laravel::input]
#[validate(authorize(AdminPolicy::manage))]
pub struct UpdateOrderStatus {
    pub status: Option<OrderStatus>,
    pub clear_alerts: Option<bool>,
}

pub async fn update(
    order: Order,
    Valid(form): Valid<UpdateOrderStatus>,
) -> laravel::Result<Json<OrderDetailResponse>> {
    let order = orders::advance_status(order, form.status, form.clear_alerts.unwrap_or(false))
        .await?;
    let setting = Setting::current().await?;
    let waiting = orders::waiting_count(&order, &setting).await?;

    Ok(Json(OrderDetailResponse {
        data: OrderResource::from_model(order, waiting, &setting),
    }))
}
