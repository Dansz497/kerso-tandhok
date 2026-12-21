use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Sometimes, invalid};
use serde::Serialize;

use crate::http::handlers::menus::{MenuFilters, MenuListMeta, MenuListResponse, MenuResource};
use crate::models::{AdminPolicy, Menu, MenuCategory, MenuVariant};

#[derive(Serialize)]
pub struct MenuSingleResponse {
    pub data: MenuResource,
}

#[laravel::input]
#[validate(authorize(AdminPolicy::manage))]
pub struct StoreMenu {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(255), alpha_dash)]
    pub slug: Option<String>,
    pub category: MenuCategory,
    #[validate(max_length(2000))]
    pub description: Option<String>,
    #[validate(min_value(0))]
    pub base_price: Option<i32>,
    #[validate(max_length(64))]
    pub badge: Option<String>,
    #[validate(max_length(2048))]
    pub image_url: Option<String>,
    pub is_available: Option<bool>,
    pub is_active: Option<bool>,
    pub sort_order: Option<i32>,
}

#[laravel::input(fills = Menu)]
#[validate(authorize(AdminPolicy::manage))]
pub struct UpdateMenu {
    #[validate(required, max_length(255))]
    pub name: Sometimes<String>,
    #[validate(required, max_length(255), alpha_dash, unique(Menu::slug, ignore = route("menu")))]
    pub slug: Sometimes<String>,
    pub category: Sometimes<MenuCategory>,
    #[validate(max_length(2000))]
    pub description: Sometimes<Option<String>>,
    #[validate(min_value(0))]
    pub base_price: Sometimes<i32>,
    #[validate(max_length(64))]
    pub badge: Sometimes<Option<String>>,
    #[validate(max_length(2048))]
    pub image_url: Sometimes<Option<String>>,
    pub is_available: Sometimes<bool>,
    pub is_active: Sometimes<bool>,
    pub sort_order: Sometimes<i32>,
}

pub async fn index(Query(filters): Query<MenuFilters>) -> laravel::Result<Json<MenuListResponse>> {
    let mut query = Menu::query()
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

pub async fn store(Valid(form): Valid<StoreMenu>) -> laravel::Result<Created<MenuSingleResponse>> {
    let slug = form
        .slug
        .unwrap_or_else(|| form.name.ascii().slug())
        .to_lowercase();

    if slug.is_empty() {
        invalid!(slug => "Slug menu tidak boleh kosong.");
    }

    if Menu::query().filter(Menu::slug.eq(&slug)).exists().await? {
        invalid!(slug => "Slug menu sudah digunakan.");
    }

    let menu = create!(Menu {
        name: form.name,
        slug,
        category: form.category,
        description: form.description,
        base_price: form.base_price.unwrap_or(0),
        badge: form.badge,
        image_url: form.image_url,
        is_available: form.is_available.unwrap_or(true),
        is_active: form.is_active.unwrap_or(true),
        sort_order: form.sort_order.unwrap_or(0),
    })
    .await?;

    let menu = load_menu_with_variants(menu.id).await?;

    Ok(Created(MenuSingleResponse {
        data: MenuResource::from_model(menu),
    }))
}

pub async fn update(
    mut menu: Menu,
    Valid(form): Valid<UpdateMenu>,
) -> laravel::Result<Json<MenuSingleResponse>> {
    update!(menu { ..form }).await?;

    let menu = load_menu_with_variants(menu.id).await?;

    Ok(Json(MenuSingleResponse {
        data: MenuResource::from_model(menu),
    }))
}

pub async fn destroy(menu: Menu) -> laravel::Result<NoContent> {
    menu.delete().await?;

    Ok(NoContent)
}

pub(crate) async fn load_menu_with_variants(menu_id: i64) -> laravel::Result<Menu> {
    Menu::query()
        .with(Menu::variants.query(|variants| {
            variants
                .order_by(MenuVariant::sort_order.asc())
                .order_by(MenuVariant::id.asc())
        }))
        .find_or_fail(menu_id)
        .await
}
