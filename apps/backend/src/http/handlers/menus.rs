use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Menu, MenuCategory, MenuVariant};

#[laravel::query]
pub struct MenuFilters {
    pub category: Option<MenuCategory>,
}

#[derive(Serialize)]
pub struct MenuListResponse {
    pub data: Vec<MenuResource>,
    pub meta: MenuListMeta,
}

#[derive(Serialize)]
pub struct MenuListMeta {
    pub category: Option<MenuCategory>,
    pub total: usize,
}

#[derive(Serialize)]
pub struct MenuResource {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub category: MenuCategory,
    pub description: Option<String>,
    pub base_price: i32,
    pub badge: Option<String>,
    pub image_url: Option<String>,
    pub is_available: bool,
    pub is_active: bool,
    pub sort_order: i32,
    pub variants: Vec<VariantResource>,
}

#[derive(Serialize)]
pub struct VariantResource {
    pub id: i64,
    pub menu_id: i64,
    pub name: String,
    pub group_name: Option<String>,
    pub price_delta: i32,
    pub effective_price: i32,
    pub is_default: bool,
    pub is_available: bool,
    pub sort_order: i32,
}

impl VariantResource {
    pub fn from_model(variant: &MenuVariant, base_price: i32) -> Self {
        Self {
            id: variant.id,
            menu_id: variant.menu_id,
            name: variant.name.clone(),
            group_name: variant.group_name.clone(),
            price_delta: variant.price_delta,
            effective_price: (base_price + variant.price_delta).max(0),
            is_default: variant.is_default,
            is_available: variant.is_available,
            sort_order: variant.sort_order,
        }
    }
}

impl MenuResource {
    pub fn from_model(menu: Menu) -> Self {
        let base_price = menu.base_price;
        let variants = menu
            .variants
            .iter()
            .map(|variant| VariantResource::from_model(variant, base_price))
            .collect();

        Self {
            id: menu.id,
            name: menu.name,
            slug: menu.slug,
            category: menu.category,
            description: menu.description,
            base_price,
            badge: menu.badge,
            image_url: menu.image_url,
            is_available: menu.is_available,
            is_active: menu.is_active,
            sort_order: menu.sort_order,
            variants,
        }
    }
}

pub async fn index(Query(filters): Query<MenuFilters>) -> laravel::Result<Json<MenuListResponse>> {
    let mut query = Menu::query()
        .filter(Menu::is_active.eq(true))
        .with(Menu::variants.query(|variants| {
            variants
                .order_by(MenuVariant::sort_order.asc())
                .order_by(MenuVariant::id.asc())
        }))
        .order_by(Menu::sort_order.asc())
        .order_by(Menu::id.asc());

    if let Some(category) = filters.category {
        query = query.filter(Menu::category.eq(category));
    }

    let menus: Vec<MenuResource> = query
        .get()
        .await?
        .into_iter()
        .map(MenuResource::from_model)
        .collect();
    let total = menus.len();

    Ok(Json(MenuListResponse {
        data: menus,
        meta: MenuListMeta {
            category: filters.category,
            total,
        },
    }))
}
