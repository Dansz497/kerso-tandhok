use laravel::http::UploadedFile;
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;

use crate::http::handlers::admin::menus::{MenuSingleResponse, load_menu_with_variants};
use crate::http::handlers::menus::MenuResource;
use crate::models::{AdminPolicy, Menu};

#[laravel::input]
#[validate(authorize(AdminPolicy::manage))]
pub struct StoreMenuImage {
    #[validate(required, image, max_kilobytes(2048))]
    pub image: UploadedFile,
}

pub async fn store(
    mut menu: Menu,
    Valid(form): Valid<StoreMenuImage>,
) -> laravel::Result<Json<MenuSingleResponse>> {
    // Use `s3` (Cloudflare R2) when configured as default disk; otherwise serve via local `public` disk.
    let disk = if laravel::config().filesystems.default == "s3" {
        "s3"
    } else {
        "public"
    };

    let path = form.image.store("menus").disk(disk).await?;
    let image_url = storage::disk(disk)?.url(&path).await?;

    update!(menu { image_url }).await?;

    let menu = load_menu_with_variants(menu.id).await?;

    Ok(Json(MenuSingleResponse {
        data: MenuResource::from_model(menu),
    }))
}
