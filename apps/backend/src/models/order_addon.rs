use laravel::db;
use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Order, PaymentInstruction, PaymentMethod};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AddonStatus {
    PendingPayment,
    Paid,
    Expired,
    NeedsAdminReview,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingAddonItem {
    pub menu_id: i64,
    pub menu_variant_id: Option<i64>,
    pub menu_name: String,
    pub variant_name: Option<String>,
    pub unit_price: i32,
    pub quantity: i32,
    pub line_total: i32,
    pub notes: Option<String>,
}

#[model]
pub struct OrderAddon {
    pub id: i64,
    pub public_token: Uuid,
    pub order_id: i64,
    pub payment_method: PaymentMethod,
    #[default]
    pub status: AddonStatus,
    pub total_amount: i32,
    pub items_payload: db::Json<Vec<PendingAddonItem>>,
    pub payment_provider: Option<String>,
    pub payment_reference: Option<String>,
    pub payment_instruction: Option<db::Json<PaymentInstruction>>,
    pub expires_at: Timestamp,
    pub paid_at: Option<Timestamp>,
    pub addon_batch: Option<i16>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub order: BelongsTo<Order>,
}
