use laravel::model::{HasMany, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::MenuVariant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MenuCategory {
    Makanan,
    Minuman,
}

#[model]
pub struct Menu {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub category: MenuCategory,
    pub description: Option<String>,
    #[default]
    pub base_price: i32,
    pub badge: Option<String>,
    pub image_url: Option<String>,
    #[default]
    pub is_available: bool,
    #[default]
    pub is_active: bool,
    #[default]
    pub sort_order: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub variants: HasMany<MenuVariant>,
}
