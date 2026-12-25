use app::actions::delivery::haversine_meters;
use app::models::{Menu, MenuCategory, MenuVariant, OrderEvent, Setting};
use laravel::model::{create, update};
use laravel::str;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn configure_store_coordinates() -> laravel::Result<Setting> {
    let mut setting = Setting::current().await?;
    update!(setting {
        is_open: true,
        store_lat: -7.983908,
        store_lng: 112.621391,
        admin_whatsapp: "6281234567890",
    })
    .await?;

    Ok(setting)
}

#[laravel::test]
async fn delivery_quotes_require_store_coords_and_calculate_fee_and_radius(
    app: Application,
) -> laravel::Result<()> {
    app.post("/api/delivery-quotes")
        .json(json!({ "lat": -7.979410, "lng": 112.621391 }))
        .await
        .assert_invalid(&["store_coordinates"]);

    let setting = configure_store_coordinates().await?;

    // ~500m north of store coordinates.
    let near_lat = -7.979410;
    let near_lng = 112.621391;
    let expected_distance = haversine_meters(-7.983908, 112.621391, near_lat, near_lng);
    let expected_fee = setting.delivery_fee_for_meters(expected_distance);

    app.post("/api/delivery-quotes")
        .json(json!({ "lat": near_lat, "lng": near_lng }))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.scope("data", |data| {
                data.equals("distance_meters", expected_distance)
                    .equals("rate_per_km", 4000)
                    .equals("max_radius_meters", 4000)
                    .equals("is_out_of_radius", false)
                    .equals("delivery_fee", expected_fee)
                    .equals("currency", "IDR")
                    .equals("requires_admin_whatsapp", false)
                    .equals("admin_whatsapp", "6281234567890")
            })
        });

    // ~4.5 km north of store coordinates (> 4 km radius).
    let far_lat = -7.943400;
    let far_lng = 112.621391;

    app.post("/api/delivery-quotes")
        .json(json!({ "lat": far_lat, "lng": far_lng }))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.scope("data", |data| {
                data.equals("is_out_of_radius", true)
                    .equals("delivery_fee", Value::Null)
                    .equals("requires_admin_whatsapp", true)
                    .etc()
            })
        });

    Ok(())
}

#[laravel::test]
async fn guest_delivery_online_checkout_creates_unpaid_order_with_countdown(
    app: Application,
) -> laravel::Result<()> {
    let setting = configure_store_coordinates().await?;

    let soto = create!(Menu {
        name: "Soto",
        slug: "soto",
        category: MenuCategory::Makanan,
        base_price: 12000,
    })
    .await?;

    let jumbo = create!(MenuVariant {
        menu: &soto,
        name: "Porsi Jumbo",
        group_name: "Porsi",
        price_delta: 3000,
        is_default: false,
    })
    .await?;

    let near_lat = -7.979410;
    let near_lng = 112.621391;
    let distance = haversine_meters(-7.983908, 112.621391, near_lat, near_lng);
    let delivery_fee = setting.delivery_fee_for_meters(distance);

    let created = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Budi",
            "customer_whatsapp": "081234567890",
            "fulfillment_method": "delivery",
            "payment_method": "qris",
            "delivery_address": "Jl. Mawar No. 12",
            "delivery_lat": near_lat,
            "delivery_lng": near_lng,
            "notes": "Sambal pisah",
            "items": [
                {
                    "menu_id": soto.id,
                    "menu_variant_id": jumbo.id,
                    "quantity": 2,
                    "notes": "Tanpa seledri"
                }
            ]
        }))
        .await;
    created.assert_created();

    let payload = created.json();
    let token = payload["data"]["public_token"].as_str().unwrap();

    created.assert_json_matches(|json| {
        json.scope("data", |data| {
            data.equals("status", "menunggu_pembayaran")
                .equals("ticket_number", Value::Null)
                .equals("formatted_ticket", Value::Null)
                .equals("waiting_count", Value::Null)
                .equals("fulfillment_method", "delivery")
                .equals("queue_kind", "now")
                .scope("pricing", |pricing| {
                    pricing
                        .equals("currency", "IDR")
                        .equals("subtotal", 30000)
                        .equals("delivery_fee", delivery_fee)
                        .equals("total_amount", 30000 + delivery_fee)
                        .etc()
                })
                .scope("payment", |payment| {
                    payment
                        .equals("method", "qris")
                        .equals("status", "unpaid")
                        .has("expires_at")
                        .scope("instruction", |instruction| {
                            instruction
                                .equals("status", "gateway_unavailable")
                                .equals("provider", Value::Null)
                                .equals("checkout_url", Value::Null)
                                .equals("qris_payload", Value::Null)
                                .equals("va_number", Value::Null)
                                .has("message")
                                .etc()
                        })
                        .etc()
                })
                .scope("actions", |actions| {
                    actions
                        .equals("is_in_kitchen_queue", false)
                        .equals("can_add_items_same_ticket", true)
                        .equals("can_switch_fulfillment_method", true)
                        .equals("can_cancel", true)
                        .equals("requires_admin_whatsapp_for_radius", false)
                })
                .has_count("items", 1)
                .equals("items.0.unit_price", 15000)
                .equals("items.0.line_total", 30000)
                .etc()
        })
    });

    assert!(payload["data"]["payment"]["expires_at"].is_string());

    app.get(format!("/api/orders/{token}"))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("data.public_token", token)
                .equals("data.status", "menunggu_pembayaran")
                .etc()
        });

    app.get(format!("/api/orders/{}", str::uuid7()))
        .await
        .assert_not_found();

    assert_eq!(OrderEvent::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn out_of_radius_delivery_pauses_countdown_for_admin_whatsapp(
    app: Application,
) -> laravel::Result<()> {
    configure_store_coordinates().await?;

    let soto = create!(Menu {
        name: "Soto",
        slug: "soto",
        category: MenuCategory::Makanan,
        base_price: 12000,
    })
    .await?;

    app.post("/api/orders")
        .json(json!({
            "customer_name": "Siti",
            "customer_whatsapp": "081299998888",
            "fulfillment_method": "delivery",
            "payment_method": "qris",
            "delivery_address": "Luar radius 4.5 km",
            "delivery_lat": -7.943400,
            "delivery_lng": 112.621391,
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await
        .assert_created()
        .assert_json_matches(|json| {
            json.scope("data", |data| {
                data.equals("status", "menunggu_pembayaran")
                    .equals("delivery.is_out_of_radius", true)
                    .equals("delivery.fee", 0)
                    .equals("payment.expires_at", Value::Null)
                    .equals("actions.requires_admin_whatsapp_for_radius", true)
                    .etc()
            })
        });

    Ok(())
}

#[laravel::test]
async fn cash_pickup_issues_sequential_tickets_and_excludes_scheduled_pickup_from_waiting_count(
    app: Application,
) -> laravel::Result<()> {
    let soto = create!(Menu {
        name: "Soto",
        slug: "soto",
        category: MenuCategory::Makanan,
        base_price: 12000,
    })
    .await?;

    // Order 1: Antrean Sekarang (#001)
    let first = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Antrean Satu",
            "customer_whatsapp": "081111111111",
            "fulfillment_method": "pickup",
            "payment_method": "cash_on_pickup",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    first.assert_created().assert_json_matches(|json| {
        json.scope("data", |data| {
            data.equals("status", "pesanan_dibuat")
                .equals("ticket_number", 1)
                .equals("formatted_ticket", "#001")
                .equals("queue_kind", "now")
                .equals("waiting_count", 0)
                .equals("payment.status", "cash_on_pickup")
                .equals("actions.is_in_kitchen_queue", true)
                .equals("actions.can_add_items_same_ticket", false)
                .equals("actions.can_switch_fulfillment_method", true)
                .etc()
        })
    });

    // Order 2: Pickup Terjadwal (#002) — must NOT inflate waiting_count for Antrean Sekarang.
    let scheduled_at = laravel::now().plus(2.hours()).timestamp().to_string();
    let second = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Pickup Terjadwal",
            "customer_whatsapp": "082222222222",
            "fulfillment_method": "pickup",
            "payment_method": "cash_on_pickup",
            "scheduled_pickup_at": scheduled_at,
            "items": [{ "menu_id": soto.id, "quantity": 2 }]
        }))
        .await;
    second.assert_created().assert_json_matches(|json| {
        json.scope("data", |data| {
            data.equals("ticket_number", 2)
                .equals("formatted_ticket", "#002")
                .equals("queue_kind", "scheduled_pickup")
                .equals("waiting_count", Value::Null)
                .etc()
        })
    });

    // Order 3: Antrean Sekarang (#003) — only Order 1 is ahead in Antrean Sekarang.
    let third = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Antrean Dua",
            "customer_whatsapp": "083333333333",
            "fulfillment_method": "pickup",
            "payment_method": "cash_on_pickup",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    third.assert_created().assert_json_matches(|json| {
        json.scope("data", |data| {
            data.equals("ticket_number", 3)
                .equals("formatted_ticket", "#003")
                .equals("queue_kind", "now")
                .equals("waiting_count", 1)
                .etc()
        })
    });

    let third_token = third.json()["data"]["public_token"]
        .as_str()
        .unwrap()
        .to_owned();
    app.get(format!("/api/orders/{third_token}"))
        .await
        .assert_ok()
        .assert_json_matches(|json| json.equals("data.waiting_count", 1).etc());

    Ok(())
}

#[laravel::test]
async fn checkout_enforces_store_open_payment_method_stock_and_pickup_rules(
    app: Application,
) -> laravel::Result<()> {
    let mut setting = configure_store_coordinates().await?;

    let sold_out = create!(Menu {
        name: "Kopi",
        slug: "kopi",
        category: MenuCategory::Minuman,
        base_price: 5000,
        is_available: false,
    })
    .await?;

    let soto = create!(Menu {
        name: "Soto",
        slug: "soto",
        category: MenuCategory::Makanan,
        base_price: 12000,
    })
    .await?;

    // Delivery + CashOnPickup rejected.
    app.post("/api/orders")
        .json(json!({
            "customer_name": "Budi",
            "customer_whatsapp": "081234567890",
            "fulfillment_method": "delivery",
            "payment_method": "cash_on_pickup",
            "delivery_address": "Jl. Mawar",
            "delivery_lat": -7.979410,
            "delivery_lng": 112.621391,
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await
        .assert_invalid(&["payment_method"]);

    // Sold out menu rejected.
    app.post("/api/orders")
        .json(json!({
            "customer_name": "Budi",
            "customer_whatsapp": "081234567890",
            "fulfillment_method": "pickup",
            "payment_method": "cash_on_pickup",
            "items": [{ "menu_id": sold_out.id, "quantity": 1 }]
        }))
        .await
        .assert_invalid(&["items.0.menu_id"]);

    // Past scheduled pickup rejected.
    let past_time = laravel::now().minus(10.minutes()).timestamp().to_string();
    app.post("/api/orders")
        .json(json!({
            "customer_name": "Budi",
            "customer_whatsapp": "081234567890",
            "fulfillment_method": "pickup",
            "payment_method": "cash_on_pickup",
            "scheduled_pickup_at": past_time,
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await
        .assert_invalid(&["scheduled_pickup_at"]);

    // Missing delivery fields rejected.
    app.post("/api/orders")
        .json(json!({
            "customer_name": "Budi",
            "customer_whatsapp": "081234567890",
            "fulfillment_method": "delivery",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await
        .assert_invalid(&["delivery_address", "delivery_lat", "delivery_lng"]);

    // Closed store rejects new orders.
    update!(setting { is_open: false }).await?;
    app.post("/api/orders")
        .json(json!({
            "customer_name": "Budi",
            "customer_whatsapp": "081234567890",
            "fulfillment_method": "pickup",
            "payment_method": "cash_on_pickup",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await
        .assert_invalid(&["store"]);

    Ok(())
}
