use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::Menu;

#[model]
pub struct MenuVariant {
    pub id: i64,
    pub menu_id: i64,
    pub name: String,
    pub group_name: Option<String>,
    #[default]
    pub price_delta: i32,
    #[default]
    pub is_default: bool,
    #[default]
    pub is_available: bool,
    #[default]
    pub sort_order: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub menu: BelongsTo<Menu>,
}
