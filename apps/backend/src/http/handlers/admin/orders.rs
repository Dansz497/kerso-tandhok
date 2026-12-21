use laravel::prelude::*;
use serde::Serialize;

use crate::actions::orders;
use crate::http::handlers::orders::OrderResource;
use crate::models::{Order, OrderAddon, OrderItem, OrderStatus, QueueKind, Setting};

#[laravel::query]
pub struct AdminOrderFilters {
    pub status: Option<OrderStatus>,
}

#[derive(Serialize)]
pub struct AdminOrderBoardResponse {
    pub data: AdminOrderBoard,
    pub meta: AdminOrderBoardMeta,
}

#[derive(Serialize)]
pub struct AdminOrderBoard {
    pub queue_now: Vec<OrderResource>,
    pub scheduled_pickups: Vec<OrderResource>,
    pub alerts: AdminOrderAlerts,
}

#[derive(Serialize)]
pub struct AdminOrderAlerts {
    pub needs_admin_review: Vec<OrderResource>,
    pub addon_added: Vec<OrderResource>,
    pub out_of_radius: Vec<OrderResource>,
    pub delivery_fee_refund_pending: Vec<OrderResource>,
}

#[derive(Serialize)]
pub struct AdminOrderBoardMeta {
    pub status: Option<OrderStatus>,
    pub queue_now_count: usize,
    pub scheduled_pickups_count: usize,
    pub alerts_count: usize,
}

pub async fn index(
    Query(filters): Query<AdminOrderFilters>,
) -> laravel::Result<Json<AdminOrderBoardResponse>> {
    let setting = Setting::current().await?;

    let mut query = Order::query()
        .with((
            Order::items.query(|items| {
                items
                    .order_by(OrderItem::addon_batch.asc())
                    .order_by(OrderItem::id.asc())
            }),
            Order::addons.query(|addons| addons.order_by(OrderAddon::id.asc())),
        ))
        .order_by(Order::ticket_date.desc())
        .order_by(Order::ticket_number.asc())
        .order_by(Order::id.desc());

    if let Some(status) = filters.status {
        query = query.filter(Order::status.eq(status));
    } else {
        // Keep unpaid standard orders out of the kitchen board; still surface out-of-radius or late-payment alerts.
        query = query.filter(
            Order::status.ne(OrderStatus::MenungguPembayaran)
                | Order::is_out_of_radius.eq(true)
                | Order::needs_admin_review.eq(true),
        );
    }

    let rows = query.get().await?;

    let mut queue_now = Vec::new();
    let mut scheduled_pickups = Vec::new();
    let mut needs_admin_review = Vec::new();
    let mut addon_added = Vec::new();
    let mut out_of_radius = Vec::new();
    let mut delivery_fee_refund_pending = Vec::new();

    for order in rows {
        let waiting = orders::waiting_count(&order, &setting).await?;
        let has_review = order.needs_admin_review;
        let has_addon = order.has_addon_alert;
        let is_radius = order.is_out_of_radius && order.status == OrderStatus::MenungguPembayaran;
        let has_refund = order.delivery_fee_refund_pending;
        let is_unpaid_only = order.status == OrderStatus::MenungguPembayaran;
        let kind = order.queue_kind;

        if has_review {
            needs_admin_review.push(OrderResource::from_model(order.clone(), waiting, &setting));
        }
        if has_addon {
            addon_added.push(OrderResource::from_model(order.clone(), waiting, &setting));
        }
        if is_radius {
            out_of_radius.push(OrderResource::from_model(order.clone(), waiting, &setting));
        }
        if has_refund {
            delivery_fee_refund_pending.push(OrderResource::from_model(
                order.clone(),
                waiting,
                &setting,
            ));
        }

        if is_unpaid_only && filters.status.is_none() {
            continue;
        }

        let resource = OrderResource::from_model(order, waiting, &setting);
        match kind {
            QueueKind::Now => queue_now.push(resource),
            QueueKind::ScheduledPickup => scheduled_pickups.push(resource),
        }
    }

    let queue_now_count = queue_now.len();
    let scheduled_pickups_count = scheduled_pickups.len();
    let alerts_count = needs_admin_review.len()
        + addon_added.len()
        + out_of_radius.len()
        + delivery_fee_refund_pending.len();

    Ok(Json(AdminOrderBoardResponse {
        data: AdminOrderBoard {
            queue_now,
            scheduled_pickups,
            alerts: AdminOrderAlerts {
                needs_admin_review,
                addon_added,
                out_of_radius,
                delivery_fee_refund_pending,
            },
        },
        meta: AdminOrderBoardMeta {
            status: filters.status,
            queue_now_count,
            scheduled_pickups_count,
            alerts_count,
        },
    }))
}
