use app::models::{Menu, MenuCategory, MenuVariant, Setting, User};
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;

#[laravel::test]
async fn public_store_reports_open_and_closed_states(app: Application) -> laravel::Result<()> {
    app.get("/api/store")
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.scope("data", |data| {
                data.equals("store_name", "Kerso Tandhok")
                    .equals("is_open", true)
                    .equals("open_hours_text", Value::Null)
                    .equals("admin_whatsapp", Value::Null)
                    .equals("currency", "IDR")
                    .scope("delivery", |delivery| {
                        delivery
                            .equals("rate_per_km", 4000)
                            .equals("max_radius_meters", 4000)
                            .equals("has_store_coordinates", false)
                    })
                    .scope("payment", |payment| {
                        payment
                            .equals("countdown_seconds", 600)
                            .equals("grace_seconds", 120)
                            .equals("gateway_configured", false)
                    })
                    .scope("ordering", |ordering| {
                        ordering
                            .equals("max_add_on_count", 1)
                            .equals("daily_ticket_reset", true)
                    })
                    .scope("auth", |auth| {
                        auth.equals("whatsapp_otp", false)
                            .equals("google_configured", false)
                            .equals("google_redirect_path", "/auth/google/redirect")
                    })
            })
        });

    let mut setting = Setting::current().await?;
    update!(setting {
        is_open: false,
        open_hours_text: "07.00 - 20.00 WIB",
        admin_whatsapp: "6281234567890",
        store_lat: -7.983908,
        store_lng: 112.621391,
    })
    .await?;

    app.get("/api/store")
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.scope("data", |data| {
                data.equals("is_open", false)
                    .equals("open_hours_text", "07.00 - 20.00 WIB")
                    .equals("admin_whatsapp", "6281234567890")
                    .scope("delivery", |delivery| {
                        delivery.equals("has_store_coordinates", true).etc()
                    })
                    .etc()
            })
        });

    Ok(())
}

#[laravel::test]
async fn public_menus_handles_empty_catalog_variants_and_filters(
    app: Application,
) -> laravel::Result<()> {
    app.get("/api/menus")
        .await
        .assert_ok()
        .assert_json(json!({
            "data": [],
            "meta": {
                "category": null,
                "total": 0
            }
        }));

    let soto = create!(Menu {
        name: "Soto",
        slug: "soto",
        category: MenuCategory::Makanan,
        description: "Soto kuah hangat khas Kerso Tandhok.",
        base_price: 0,
        badge: "Best Seller",
        sort_order: 1,
    })
    .await?;

    create!(MenuVariant {
        menu: &soto,
        name: "Porsi Jumbo",
        group_name: "Porsi",
        price_delta: 3000,
        is_default: false,
        sort_order: 2,
    })
    .await?;

    create!(MenuVariant {
        menu: &soto,
        name: "Porsi Biasa",
        group_name: "Porsi",
        price_delta: 0,
        is_default: true,
        sort_order: 1,
    })
    .await?;

    create!(Menu {
        name: "Teh",
        slug: "teh",
        category: MenuCategory::Minuman,
        base_price: 0,
        badge: "Segar",
        is_available: false,
        sort_order: 2,
    })
    .await?;

    create!(Menu {
        name: "Menu Nonaktif",
        slug: "menu-nonaktif",
        category: MenuCategory::Makanan,
        base_price: 0,
        is_active: false,
        sort_order: 3,
    })
    .await?;

    app.get("/api/menus")
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.has_count("data", 2)
                .first("data", |menu| {
                    menu.equals("id", soto.id)
                        .equals("name", "Soto")
                        .equals("slug", "soto")
                        .equals("category", "makanan")
                        .equals("is_available", true)
                        .equals("is_active", true)
                        .has_count("variants", 2)
                        .first("variants", |variant| {
                            variant
                                .equals("name", "Porsi Biasa")
                                .equals("price_delta", 0)
                                .equals("effective_price", 0)
                                .equals("is_default", true)
                                .etc()
                        })
                        .equals("variants.1.name", "Porsi Jumbo")
                        .equals("variants.1.effective_price", 3000)
                        .etc()
                })
                .equals("data.1.name", "Teh")
                .equals("data.1.is_available", false)
                .has_count("data.1.variants", 0)
                .scope("meta", |meta| {
                    meta.equals("category", Value::Null).equals("total", 2)
                })
        });

    app.get("/api/menus?category=minuman")
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.has_count("data", 1)
                .equals("data.0.slug", "teh")
                .equals("meta.category", "minuman")
                .equals("meta.total", 1)
        });

    app.get("/api/menus?category=tidak-valid")
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.has_count("data", 2)
                .equals("meta.category", Value::Null)
                .equals("meta.total", 2)
        });

    Ok(())
}

#[laravel::test]
async fn admin_endpoints_reject_guests_and_non_admin_members(
    app: Application,
) -> laravel::Result<()> {
    app.get("/api/admin/settings")
        .await
        .assert_unauthorized();

    app.patch("/api/admin/settings")
        .json(json!({ "is_open": false }))
        .await
        .assert_unauthorized();

    app.post("/api/admin/menus")
        .json(json!({ "name": "Soto", "category": "makanan" }))
        .await
        .assert_unauthorized();

    let member = User::factory().create().await?;

    app.get("/api/admin/settings")
        .acting_as(&member)
        .await
        .assert_forbidden();

    app.patch("/api/admin/settings")
        .acting_as(&member)
        .json(json!({ "is_open": false }))
        .await
        .assert_forbidden();

    app.post("/api/admin/menus")
        .acting_as(&member)
        .json(json!({ "name": "Soto", "category": "makanan" }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn admin_can_update_settings_and_validates_bounds(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.patch("/api/admin/settings")
        .acting_as(&admin)
        .json(json!({
            "delivery_rate_per_km": -500,
            "max_delivery_radius_meters": 0
        }))
        .await
        .assert_invalid(&["delivery_rate_per_km", "max_delivery_radius_meters"]);

    app.patch("/api/admin/settings")
        .acting_as(&admin)
        .json(json!({
            "is_open": false,
            "open_hours_text": "08.00 - 21.00 WIB",
            "store_lat": -7.983908,
            "store_lng": 112.621391
        }))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.scope("data", |data| {
                data.equals("is_open", false)
                    .equals("open_hours_text", "08.00 - 21.00 WIB")
                    .equals("delivery_rate_per_km", 4000)
                    .etc()
            })
        });

    app.get("/api/admin/settings")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("data.is_open", false)
                .equals("data.store_lat", -7.983908)
                .etc()
        });

    Ok(())
}

#[laravel::test]
async fn admin_can_crud_dynamic_menus_variants_and_images(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let _disk = storage::fake("public")?;

    let created = app
        .post("/api/admin/menus")
        .acting_as(&admin)
        .json(json!({
            "name": "Es Jeruk",
            "category": "minuman",
            "badge": "Segar",
            "sort_order": 4
        }))
        .await;
    created.assert_created();

    let menu_id: i64 = created.json()["data"]["id"].as_i64().unwrap();

    app.post("/api/admin/menus")
        .acting_as(&admin)
        .json(json!({
            "name": "Es Jeruk",
            "category": "minuman"
        }))
        .await
        .assert_invalid(&["slug"]);

    app.patch(format!("/api/admin/menus/{menu_id}"))
        .acting_as(&admin)
        .json(json!({
            "slug": "es-jeruk",
            "is_available": false,
            "is_active": false
        }))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("data.slug", "es-jeruk")
                .equals("data.is_available", false)
                .equals("data.is_active", false)
                .etc()
        });

    // Inactive menus remain visible in admin listing but hidden from public catalog.
    app.get("/api/admin/menus")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_matches(|json| json.has_count("data", 1).etc());

    app.get("/api/menus")
        .await
        .assert_ok()
        .assert_json_matches(|json| json.has_count("data", 0).etc());

    let variant_res = app
        .post(format!("/api/admin/menus/{menu_id}/variants"))
        .acting_as(&admin)
        .json(json!({
            "name": "Es",
            "group_name": "Suhu",
            "price_delta": 0,
            "is_default": true
        }))
        .await;
    variant_res.assert_created();

    let variant_id: i64 = variant_res.json()["data"]["id"].as_i64().unwrap();

    let other_menu = create!(Menu {
        name: "Kopi",
        slug: "kopi",
        category: MenuCategory::Minuman,
    })
    .await?;

    // Cross-menu variant access must return 404.
    app.patch(format!(
        "/api/admin/menus/{}/variants/{variant_id}",
        other_menu.id
    ))
    .acting_as(&admin)
    .json(json!({ "name": "Panas" }))
    .await
    .assert_not_found();

    app.patch(format!("/api/admin/menus/{menu_id}/variants/{variant_id}"))
        .acting_as(&admin)
        .json(json!({ "name": "Es Sedikit Gula", "is_available": false }))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("data.name", "Es Sedikit Gula")
                .equals("data.is_available", false)
                .etc()
        });

    app.post(format!("/api/admin/menus/{menu_id}/image"))
        .acting_as(&admin)
        .attach("image", Attachment::fake_image("es-jeruk.png", 64, 64))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.satisfies("data.image_url", |url: String| {
                url.contains("/storage/menus/")
            })
            .etc()
        });

    app.delete(format!("/api/admin/menus/{menu_id}/variants/{variant_id}"))
        .acting_as(&admin)
        .await
        .assert_no_content();

    app.delete(format!("/api/admin/menus/{menu_id}"))
        .acting_as(&admin)
        .await
        .assert_no_content();

    assert!(
        !Menu::query()
            .filter(Menu::id.eq(menu_id))
            .exists()
            .await?
    );

    Ok(())
}
