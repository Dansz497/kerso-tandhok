use laravel::db;
use laravel::model::{BelongsTo, HasMany, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};

use crate::models::{OrderAddon, OrderEvent, OrderItem, PaymentInstruction, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum FulfillmentMethod {
    Pickup,
    Delivery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum QueueKind {
    Now,
    ScheduledPickup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PaymentMethod {
    Qris,
    Ewallet,
    Va,
    CashOnPickup,
}

impl PaymentMethod {
    pub fn is_online(self) -> bool {
        !matches!(self, Self::CashOnPickup)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PaymentStatus {
    Unpaid,
    Paid,
    Expired,
    NeedsAdminReview,
    CashOnPickup,
    Refunded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    MenungguPembayaran,
    PesananDibuat,
    Memasak,
    ProsesPengantaran,
    Selesai,
    Dibatalkan,
    Kedaluwarsa,
}

#[model(route_key = "public_token")]
pub struct Order {
    pub id: i64,
    pub public_token: Uuid,
    pub user_id: Option<u64>,
    pub ticket_date: Option<Date>,
    pub ticket_number: Option<i32>,
    pub customer_name: String,
    pub customer_whatsapp: String,
    pub fulfillment_method: FulfillmentMethod,
    #[default]
    pub queue_kind: QueueKind,
    pub scheduled_pickup_at: Option<Timestamp>,
    pub delivery_address: Option<String>,
    pub delivery_lat: Option<f64>,
    pub delivery_lng: Option<f64>,
    pub delivery_distance_meters: Option<i32>,
    #[default]
    pub is_out_of_radius: bool,
    #[default]
    pub delivery_fee: i32,
    #[default]
    pub subtotal: i32,
    #[default]
    pub discount_amount: i32,
    #[default]
    pub total_amount: i32,
    pub payment_method: PaymentMethod,
    #[default]
    pub payment_status: PaymentStatus,
    pub payment_provider: Option<String>,
    pub payment_reference: Option<String>,
    pub payment_instruction: Option<db::Json<PaymentInstruction>>,
    pub payment_expires_at: Option<Timestamp>,
    pub paid_at: Option<Timestamp>,
    #[default]
    pub status: OrderStatus,
    #[default]
    pub needs_admin_review: bool,
    #[default]
    pub has_addon_alert: bool,
    #[default]
    pub addon_count: i16,
    pub pending_delivery_switch_expires_at: Option<Timestamp>,
    #[default]
    pub delivery_fee_refund_pending: bool,
    pub notes: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[has_many]
    pub items: HasMany<OrderItem>,
    #[has_many]
    pub addons: HasMany<OrderAddon>,
    #[has_many]
    pub events: HasMany<OrderEvent>,
}

impl Order {
    pub fn formatted_ticket(&self) -> Option<String> {
        self.ticket_number.map(|number| format!("#{number:03}"))
    }

    pub fn is_in_kitchen_queue(&self) -> bool {
        matches!(self.status, OrderStatus::PesananDibuat | OrderStatus::Memasak)
    }

    pub fn can_add_items_on_same_ticket(&self, payment_method: PaymentMethod, max_add_on_count: Option<i16>) -> bool {
        match self.status {
            OrderStatus::MenungguPembayaran => true,
            OrderStatus::PesananDibuat => {
                self.payment_method.is_online()
                    && self.payment_method == payment_method
                    && max_add_on_count.is_none_or(|limit| self.addon_count < limit)
            }
            OrderStatus::Memasak
            | OrderStatus::ProsesPengantaran
            | OrderStatus::Selesai
            | OrderStatus::Dibatalkan
            | OrderStatus::Kedaluwarsa => false,
        }
    }

    pub fn can_switch_fulfillment_method(&self) -> bool {
        matches!(
            self.status,
            OrderStatus::MenungguPembayaran | OrderStatus::PesananDibuat | OrderStatus::Memasak
        )
    }

    pub fn can_cancel(&self) -> bool {
        self.status == OrderStatus::MenungguPembayaran
    }
}
