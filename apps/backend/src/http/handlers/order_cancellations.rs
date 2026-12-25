use laravel::auth::Auth;
use laravel::prelude::*;

use crate::actions::orders;
use crate::http::handlers::orders::{OrderDetailResponse, OrderResource};
use crate::models::{ActorType, Order, Setting, User};

pub async fn store(order: Order, auth: Auth<User>) -> laravel::Result<Json<OrderDetailResponse>> {
    let actor_type = if auth.check().await? {
        ActorType::Member
    } else {
        ActorType::Guest
    };

    let order = orders::cancel(order, actor_type).await?;
    let setting = Setting::current().await?;
    let waiting = orders::waiting_count(&order, &setting).await?;

    Ok(Json(OrderDetailResponse {
        data: OrderResource::from_model(order, waiting, &setting),
    }))
}
