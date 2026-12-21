use laravel::event::Event;
use laravel::str::Uuid;

use crate::models::{FulfillmentMethod, OrderStatus, PaymentMethod, QueueKind};

#[derive(Event)]
#[event(broadcast(name = "order.confirmed", private = "admin.orders"))]
pub struct OrderConfirmed {
    pub order_id: i64,
    pub public_token: Uuid,
    pub ticket_number: i32,
    pub formatted_ticket: String,
    pub customer_name: String,
    pub fulfillment_method: FulfillmentMethod,
    pub queue_kind: QueueKind,
    pub payment_method: PaymentMethod,
    pub total_amount: i32,
}

#[derive(Event)]
#[event(broadcast(name = "order.addon_added", private = "admin.orders"))]
pub struct OrderAddonAdded {
    pub order_id: i64,
    pub public_token: Uuid,
    pub ticket_number: Option<i32>,
    pub formatted_ticket: Option<String>,
    pub addon_batch: i16,
    pub added_items_count: usize,
    pub added_amount: i32,
    pub total_amount: i32,
}

#[derive(Event)]
#[event(broadcast(name = "order.method_switched", private = "admin.orders"))]
pub struct OrderMethodSwitched {
    pub order_id: i64,
    pub public_token: Uuid,
    pub ticket_number: Option<i32>,
    pub formatted_ticket: Option<String>,
    pub from_method: FulfillmentMethod,
    pub to_method: FulfillmentMethod,
    pub delivery_fee: i32,
    pub delivery_fee_refund_pending: bool,
}

#[derive(Event)]
#[event(broadcast(name = "order.late_payment_flagged", private = "admin.orders"))]
pub struct OrderLatePaymentFlagged {
    pub order_id: i64,
    pub public_token: Uuid,
    pub customer_name: String,
    pub customer_whatsapp: String,
    pub payment_provider: Option<String>,
    pub payment_reference: Option<String>,
    pub total_amount: i32,
}

#[derive(Event)]
#[event(broadcast(name = "order.status_changed", private = "admin.orders"))]
pub struct OrderStatusChanged {
    pub order_id: i64,
    pub public_token: Uuid,
    pub ticket_number: Option<i32>,
    pub formatted_ticket: Option<String>,
    pub from_status: OrderStatus,
    pub to_status: OrderStatus,
}
