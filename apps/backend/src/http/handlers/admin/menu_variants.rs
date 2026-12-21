use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde::Serialize;

use crate::http::handlers::menus::VariantResource;
use crate::models::{AdminPolicy, Menu, MenuVariant};

#[derive(Serialize)]
pub struct VariantSingleResponse {
    pub data: VariantResource,
}

#[laravel::input]
#[validate(authorize(AdminPolicy::manage))]
pub struct StoreMenuVariant {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(100))]
    pub group_name: Option<String>,
    pub price_delta: Option<i32>,
    pub is_default: Option<bool>,
    pub is_available: Option<bool>,
    pub sort_order: Option<i32>,
}

#[laravel::input(fills = MenuVariant)]
#[validate(authorize(AdminPolicy::manage))]
pub struct UpdateMenuVariant {
    #[validate(required, max_length(255))]
    pub name: Sometimes<String>,
    #[validate(max_length(100))]
    pub group_name: Sometimes<Option<String>>,
    pub price_delta: Sometimes<i32>,
    pub is_default: Sometimes<bool>,
    pub is_available: Sometimes<bool>,
    pub sort_order: Sometimes<i32>,
}

pub async fn store(
    menu: Menu,
    Valid(form): Valid<StoreMenuVariant>,
) -> laravel::Result<Created<VariantSingleResponse>> {
    let variant = create!(MenuVariant {
        menu: &menu,
        name: form.name,
        group_name: form.group_name,
        price_delta: form.price_delta.unwrap_or(0),
        is_default: form.is_default.unwrap_or(false),
        is_available: form.is_available.unwrap_or(true),
        sort_order: form.sort_order.unwrap_or(0),
    })
    .await?;

    Ok(Created(VariantSingleResponse {
        data: VariantResource::from_model(&variant, menu.base_price),
    }))
}

pub async fn update(
    menu: Menu,
    mut menu_variant: MenuVariant,
    Valid(form): Valid<UpdateMenuVariant>,
) -> laravel::Result<Json<VariantSingleResponse>> {
    laravel::abort_unless(menu_variant.menu_id == menu.id, 404)?;

    update!(menu_variant { ..form }).await?;

    Ok(Json(VariantSingleResponse {
        data: VariantResource::from_model(&menu_variant, menu.base_price),
    }))
}

pub async fn destroy(menu: Menu, menu_variant: MenuVariant) -> laravel::Result<NoContent> {
    laravel::abort_unless(menu_variant.menu_id == menu.id, 404)?;

    menu_variant.delete().await?;

    Ok(NoContent)
}
