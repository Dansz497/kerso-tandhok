use laravel::auth::Auth;
use laravel::prelude::*;

use crate::actions::midtrans::VaBank;
use crate::actions::orders::{self, OrderItemInput};
use crate::http::handlers::orders::{OrderDetailResponse, OrderResource, StoreOrderItem};
use crate::models::{ActorType, Order, PaymentMethod, Setting, User};

#[laravel::input]
#[validate(anyone)]
pub struct StoreOrderAddon {
    pub payment_method: PaymentMethod,
    pub va_bank: Option<VaBank>,
    #[validate(required, min_items(1), max_items(50))]
    pub items: Vec<StoreOrderItem>,
}

pub async fn store(
    order: Order,
    auth: Auth<User>,
    Valid(form): Valid<StoreOrderAddon>,
) -> laravel::Result<Json<OrderDetailResponse>> {
    let actor_type = if auth.check().await? {
        ActorType::Member
    } else {
        ActorType::Guest
    };

    let order = orders::add_items(
        order,
        form.payment_method,
        form.va_bank,
        form.items
            .into_iter()
            .map(|item| OrderItemInput {
                menu_id: item.menu_id,
                menu_variant_id: item.menu_variant_id,
                quantity: item.quantity,
                notes: item.notes,
            })
            .collect(),
        actor_type,
    )
    .await?;

    let setting = Setting::current().await?;
    let waiting = orders::waiting_count(&order, &setting).await?;

    Ok(Json(OrderDetailResponse {
        data: OrderResource::from_model(order, waiting, &setting),
    }))
}
