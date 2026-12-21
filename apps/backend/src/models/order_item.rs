use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{Menu, MenuVariant, Order};

#[model]
pub struct OrderItem {
    pub id: i64,
    pub order_id: i64,
    pub menu_id: Option<i64>,
    pub menu_variant_id: Option<i64>,
    pub menu_name: String,
    pub variant_name: Option<String>,
    pub unit_price: i32,
    pub quantity: i32,
    pub line_total: i32,
    pub notes: Option<String>,
    #[default]
    pub addon_batch: i16,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to]
    pub menu: BelongsTo<Option<Menu>>,
    #[belongs_to]
    pub menu_variant: BelongsTo<Option<MenuVariant>>,
}
