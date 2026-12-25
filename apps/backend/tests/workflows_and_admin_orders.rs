use app::events::{OrderAddonAdded, OrderConfirmed, OrderLatePaymentFlagged, OrderMethodSwitched, OrderStatusChanged};
use app::models::{AddonStatus, Menu, MenuCategory, Order, OrderAddon, OrderStatus, PaymentStatus, Setting, User};
use app::workflows::{AwaitAddonPayment, AwaitDeliverySwitchPayment, AwaitOrderPayment};
use hmac::{Hmac, KeyInit, Mac};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::{broadcast, workflow};
use serde_json::Value;
use sha2::Sha256;

const WEBHOOK_SECRET: &str = "kerso-test-webhook-secret";

fn app_with_webhook_secret() -> Application {
    app::testing::configure()
        .with_env("PAYMENT_WEBHOOK_SECRET", WEBHOOK_SECRET)
        .create()
}

fn sign_body(body: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(WEBHOOK_SECRET.as_bytes()).unwrap();
    mac.update(body.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

async fn configure_store() -> laravel::Result<Setting> {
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

#[laravel::test(app = app_with_webhook_secret)]
async fn online_checkout_does_not_broadcast_and_webhook_confirms_idempotently(app: Application) -> laravel::Result<()> {
    configure_store().await?;
    let broadcasts = broadcast::fake();
    let workflows = workflow::fake();

    let soto = create!(Menu {
        name: "Soto",
        slug: "soto",
        category: MenuCategory::Makanan,
        base_price: 12000,
    })
    .await?;

    let created = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Budi",
            "customer_whatsapp": "081234567890",
            "fulfillment_method": "delivery",
            "payment_method": "qris",
            "delivery_address": "Jl. Mawar No. 12",
            "delivery_lat": -7.979410,
            "delivery_lng": 112.621391,
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    created.assert_created();

    // Anti-spam guardrail: unpaid orders never broadcast to Admin WebSocket.
    broadcasts.assert_nothing_broadcasted();
    workflows.assert_started_where::<AwaitOrderPayment>(|run| run.wait_seconds == 720);

    let token = created.json()["data"]["public_token"].as_str().unwrap().to_owned();
    let total_amount = created.json()["data"]["pricing"]["total_amount"].as_i64().unwrap();

    let body = json!({
        "order_public_token": token,
        "payment_reference": "INV-001",
        "status": "paid",
        "paid_amount": total_amount,
        "event_id": "evt-1"
    })
    .to_string();

    // Missing or invalid HMAC signature must fail with 401.
    app.post("/api/webhooks/payments/midtrans")
        .header("content-type", "application/json")
        .body(body.clone())
        .await
        .assert_unauthorized();

    app.post("/api/webhooks/payments/midtrans")
        .header("content-type", "application/json")
        .header("x-payment-signature", "deadbeef")
        .body(body.clone())
        .await
        .assert_unauthorized();

    let signature = sign_body(&body);
    app.post("/api/webhooks/payments/midtrans")
        .header("content-type", "application/json")
        .header("x-payment-signature", &signature)
        .body(body.clone())
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("outcome", "confirmed")
                .equals("data.status", "pesanan_dibuat")
                .equals("data.formatted_ticket", "#001")
                .equals("data.payment.status", "paid")
                .equals("data.payment.expires_at", Value::Null)
                .etc()
        });

    broadcasts.assert_broadcasted_times::<OrderConfirmed>(1);
    broadcasts.assert_broadcasted_where::<OrderConfirmed>(|event| {
        event.channels == ["private-admin.orders"] && event.payload["formatted_ticket"] == "#001"
    });

    // Duplicate webhook delivery must be idempotent.
    app.post("/api/webhooks/payments/midtrans")
        .header("content-type", "application/json")
        .header("x-payment-signature", &signature)
        .body(body)
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("outcome", "already_paid")
                .equals("data.formatted_ticket", "#001")
                .etc()
        });

    broadcasts.assert_broadcasted_times::<OrderConfirmed>(1);

    Ok(())
}

#[laravel::test(app = app_with_webhook_secret)]
async fn await_order_payment_expires_after_grace_and_late_webhook_flags_admin(app: Application) -> laravel::Result<()> {
    configure_store().await?;
    let broadcasts = broadcast::fake();
    let workflows = workflow::fake();

    let soto = create!(Menu {
        name: "Soto",
        slug: "soto",
        category: MenuCategory::Makanan,
        base_price: 12000,
    })
    .await?;

    let created = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Siti",
            "customer_whatsapp": "081200001111",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    created.assert_created();

    let token = created.json()["data"]["public_token"].as_str().unwrap().to_owned();
    let order = Order::query()
        .filter(Order::customer_name.eq("Siti"))
        .first_or_fail()
        .await?;

    drop(workflows);

    let run = app
        .workflow(AwaitOrderPayment {
            order_id: order.id,
            wait_seconds: 720,
        })
        .await;
    run.assert_sleeping();

    // At 11 minutes (inside 10m + 2m grace), order is still awaiting payment.
    app.travel(11.minutes());
    run.advance().await;
    run.assert_sleeping();
    assert_eq!(
        Order::query().find_or_fail(order.id).await?.status,
        OrderStatus::MenungguPembayaran
    );

    // At 13 minutes (past 12m), workflow marks order expired.
    app.travel(2.minutes());
    run.advance().await;
    run.assert_completed();

    let expired_order = Order::query().find_or_fail(order.id).await?;
    assert_eq!(expired_order.status, OrderStatus::Kedaluwarsa);
    assert_eq!(expired_order.payment_status, PaymentStatus::Expired);

    // Late webhook arrives after expiry -> flag Perlu Cek Admin and notify Admin WS.
    let body = json!({
        "order_public_token": token,
        "payment_reference": "INV-LATE",
        "status": "paid",
        "paid_amount": 12000
    })
    .to_string();
    let signature = sign_body(&body);

    app.post("/api/webhooks/payments/midtrans")
        .header("content-type", "application/json")
        .header("x-payment-signature", &signature)
        .body(body)
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("outcome", "flagged_late_payment")
                .equals("data.status", "kedaluwarsa")
                .equals("data.payment.status", "needs_admin_review")
                .equals("data.alerts.needs_admin_review", true)
                .etc()
        });

    broadcasts.assert_broadcasted_where::<OrderLatePaymentFlagged>(|event| {
        event.channels == ["private-admin.orders"] && event.payload["payment_reference"] == "INV-LATE"
    });

    Ok(())
}

#[laravel::test(app = app_with_webhook_secret)]
async fn addon_items_keep_same_ticket_for_same_online_method_and_enforce_rules(
    app: Application,
) -> laravel::Result<()> {
    configure_store().await?;
    let broadcasts = broadcast::fake();
    let _workflows = workflow::fake();

    let soto = create!(Menu {
        name: "Soto",
        slug: "soto",
        category: MenuCategory::Makanan,
        base_price: 12000,
    })
    .await?;
    let teh = create!(Menu {
        name: "Teh",
        slug: "teh",
        category: MenuCategory::Minuman,
        base_price: 4000,
    })
    .await?;

    let created = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Agus",
            "customer_whatsapp": "081233334444",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    created.assert_created();
    let token = created.json()["data"]["public_token"].as_str().unwrap().to_owned();

    // Confirm payment via webhook to enter Pesanan Dibuat (#001).
    let body = json!({
        "order_public_token": token,
        "payment_reference": "INV-AGUS",
        "status": "paid",
        "paid_amount": 12000
    })
    .to_string();
    app.post("/api/webhooks/payments/xendit")
        .header("content-type", "application/json")
        .header("x-payment-signature", sign_body(&body))
        .body(body)
        .await
        .assert_ok();

    // Different payment method (cash on QRIS order) must require a new order.
    app.post(format!("/api/orders/{token}/addons"))
        .json(json!({
            "payment_method": "cash_on_pickup",
            "items": [{ "menu_id": teh.id, "quantity": 1 }]
        }))
        .await
        .assert_invalid(&["payment_method"]);

    // Same online method holds items in pending_addon until webhook settles ([BUG-001]).
    let addon_res = app
        .post(format!("/api/orders/{token}/addons"))
        .json(json!({
            "payment_method": "qris",
            "items": [{ "menu_id": teh.id, "quantity": 2 }]
        }))
        .await;
    addon_res.assert_ok().assert_json_matches(|json| {
        json.equals("data.formatted_ticket", "#001")
            .equals("data.pricing.subtotal", 12000)
            .equals("data.pricing.total_amount", 12000)
            .equals("data.alerts.has_addon_alert", false)
            .equals("data.alerts.addon_count", 0)
            .equals("data.actions.can_add_items_same_ticket", false)
            .has_count("data.items", 1)
            .scope("data.pending_addon", |pending| {
                pending
                    .equals("status", "pending_payment")
                    .equals("payment_method", "qris")
                    .equals("total_amount", 8000)
                    .has("expires_at")
                    .has_count("items", 1)
                    .etc()
            })
            .etc()
    });

    broadcasts.assert_not_broadcasted::<OrderAddonAdded>();

    // Cannot create a second pending add-on while one is awaiting payment.
    app.post(format!("/api/orders/{token}/addons"))
        .json(json!({
            "payment_method": "qris",
            "items": [{ "menu_id": teh.id, "quantity": 1 }]
        }))
        .await
        .assert_invalid(&["pending_addon"]);

    let addon_token = addon_res.json()["data"]["pending_addon"]["public_token"]
        .as_str()
        .unwrap()
        .to_owned();

    // Settling the add-on via signed webhook promotes items and broadcasts to Admin WS.
    let addon_pay_body = json!({
        "addon_public_token": addon_token,
        "payment_reference": "INV-AGUS-ADDON-1",
        "status": "paid",
        "paid_amount": 8000
    })
    .to_string();
    let addon_sig = sign_body(&addon_pay_body);

    app.post("/api/webhooks/payments/xendit")
        .header("content-type", "application/json")
        .header("x-payment-signature", &addon_sig)
        .body(addon_pay_body.clone())
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("outcome", "addon_confirmed")
                .equals("data.formatted_ticket", "#001")
                .equals("data.pricing.subtotal", 20000)
                .equals("data.pricing.total_amount", 20000)
                .equals("data.alerts.has_addon_alert", true)
                .equals("data.alerts.addon_count", 1)
                .equals("data.pending_addon", Value::Null)
                .has_count("data.items", 2)
                .equals("data.items.1.addon_batch", 1)
                .etc()
        });

    broadcasts.assert_broadcasted_times::<OrderAddonAdded>(1);
    broadcasts.assert_broadcasted_where::<OrderAddonAdded>(|event| {
        event.channels == ["private-admin.orders"]
            && event.payload["formatted_ticket"] == "#001"
            && event.payload["addon_batch"] == 1
    });

    // Duplicate add-on webhook is idempotent.
    app.post("/api/webhooks/payments/xendit")
        .header("content-type", "application/json")
        .header("x-payment-signature", &addon_sig)
        .body(addon_pay_body)
        .await
        .assert_ok()
        .assert_json_matches(|json| json.equals("outcome", "already_paid").etc());
    broadcasts.assert_broadcasted_times::<OrderAddonAdded>(1);

    // Second add-on hits default max_add_on_count = 1.
    app.post(format!("/api/orders/{token}/addons"))
        .json(json!({
            "payment_method": "qris",
            "items": [{ "menu_id": teh.id, "quantity": 1 }]
        }))
        .await
        .assert_invalid(&["addon_limit"]);

    Ok(())
}

#[laravel::test(app = app_with_webhook_secret)]
async fn await_addon_payment_expires_and_late_addon_webhook_flags_admin(app: Application) -> laravel::Result<()> {
    configure_store().await?;
    let broadcasts = broadcast::fake();
    let workflows = workflow::fake();

    let soto = create!(Menu {
        name: "Soto",
        slug: "soto",
        category: MenuCategory::Makanan,
        base_price: 12000,
    })
    .await?;
    let teh = create!(Menu {
        name: "Teh",
        slug: "teh",
        category: MenuCategory::Minuman,
        base_price: 4000,
    })
    .await?;

    let created = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Nia",
            "customer_whatsapp": "081244445555",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    created.assert_created();
    let token = created.json()["data"]["public_token"].as_str().unwrap().to_owned();

    let pay_body = json!({
        "order_public_token": token,
        "payment_reference": "INV-NIA",
        "status": "paid",
        "paid_amount": 12000
    })
    .to_string();
    app.post("/api/webhooks/payments/midtrans")
        .header("content-type", "application/json")
        .header("x-payment-signature", sign_body(&pay_body))
        .body(pay_body)
        .await
        .assert_ok();

    let addon_res = app
        .post(format!("/api/orders/{token}/addons"))
        .json(json!({
            "payment_method": "qris",
            "items": [{ "menu_id": teh.id, "quantity": 1 }]
        }))
        .await;
    addon_res.assert_ok();
    let addon_token = addon_res.json()["data"]["pending_addon"]["public_token"]
        .as_str()
        .unwrap()
        .to_owned();

    workflows.assert_started_where::<AwaitAddonPayment>(|run| run.wait_seconds == 720);
    drop(workflows);

    let addon = OrderAddon::query().first_or_fail().await?;
    let run = app
        .workflow(AwaitAddonPayment {
            addon_id: addon.id,
            wait_seconds: 720,
        })
        .await;
    run.assert_sleeping();

    app.travel(13.minutes());
    run.advance().await;
    run.assert_completed();

    let expired_addon = OrderAddon::query().find_or_fail(addon.id).await?;
    assert_eq!(expired_addon.status, AddonStatus::Expired);

    // Late add-on payment after expiry flags Perlu Cek Admin without mutating kitchen items.
    let late_body = json!({
        "addon_public_token": addon_token,
        "payment_reference": "INV-NIA-ADDON-LATE",
        "status": "paid",
        "paid_amount": 4000
    })
    .to_string();
    app.post("/api/webhooks/payments/midtrans")
        .header("content-type", "application/json")
        .header("x-payment-signature", sign_body(&late_body))
        .body(late_body)
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("outcome", "flagged_late_payment")
                .equals("data.pricing.subtotal", 12000)
                .equals("data.alerts.needs_admin_review", true)
                .equals("data.addons.0.status", "needs_admin_review")
                .has_count("data.items", 1)
                .etc()
        });

    broadcasts.assert_broadcasted_times::<OrderLatePaymentFlagged>(1);

    Ok(())
}

#[laravel::test(app = app_with_webhook_secret)]
async fn fulfillment_switches_enforce_hard_lock_refund_flag_and_auto_revert(app: Application) -> laravel::Result<()> {
    configure_store().await?;
    let admin = User::factory().admin().create().await?;
    let broadcasts = broadcast::fake();
    let workflows = workflow::fake();

    let soto = create!(Menu {
        name: "Soto",
        slug: "soto",
        category: MenuCategory::Makanan,
        base_price: 12000,
    })
    .await?;

    // 1. Paid delivery order -> switch to pickup sets delivery_fee_refund_pending = true.
    let deliv = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Dewi",
            "customer_whatsapp": "081255556666",
            "fulfillment_method": "delivery",
            "payment_method": "qris",
            "delivery_address": "Jl. Melati 1",
            "delivery_lat": -7.979410,
            "delivery_lng": 112.621391,
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    deliv.assert_created();
    let deliv_token = deliv.json()["data"]["public_token"].as_str().unwrap().to_owned();
    let deliv_total = deliv.json()["data"]["pricing"]["total_amount"].as_i64().unwrap();

    let pay_body = json!({
        "order_public_token": deliv_token,
        "payment_reference": "INV-DEWI",
        "status": "paid",
        "paid_amount": deliv_total
    })
    .to_string();
    app.post("/api/webhooks/payments/midtrans")
        .header("content-type", "application/json")
        .header("x-payment-signature", sign_body(&pay_body))
        .body(pay_body)
        .await
        .assert_ok();

    app.post(format!("/api/orders/{deliv_token}/fulfillment-switches"))
        .json(json!({ "fulfillment_method": "pickup" }))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("data.fulfillment_method", "pickup")
                .equals("data.delivery.fee_refund_pending", true)
                .etc()
        });

    broadcasts.assert_broadcasted_where::<OrderMethodSwitched>(|event| {
        event.channels == ["private-admin.orders"] && event.payload["delivery_fee_refund_pending"] == true
    });

    // 2. Confirmed pickup order in Memasak -> switch to delivery starts 10m pending workflow, then reverts on timeout.
    let pickup = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Rudi",
            "customer_whatsapp": "081277778888",
            "fulfillment_method": "pickup",
            "payment_method": "cash_on_pickup",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    pickup.assert_created();
    let pickup_token = pickup.json()["data"]["public_token"].as_str().unwrap().to_owned();

    // Advance to Memasak: switching is still allowed.
    app.patch(format!("/api/admin/orders/{pickup_token}/status"))
        .acting_as(&admin)
        .json(json!({ "status": "memasak" }))
        .await
        .assert_ok();

    app.post(format!("/api/orders/{pickup_token}/fulfillment-switches"))
        .json(json!({
            "fulfillment_method": "delivery",
            "delivery_address": "Jl. Anggrek 9",
            "delivery_lat": -7.979410,
            "delivery_lng": 112.621391
        }))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("data.fulfillment_method", "pickup")
                .has("data.delivery.pending_switch_expires_at")
                .etc()
        });

    workflows.assert_started_where::<AwaitDeliverySwitchPayment>(|run| run.wait_seconds == 600);
    drop(workflows);

    let rudi_order = Order::query()
        .filter(Order::customer_name.eq("Rudi"))
        .first_or_fail()
        .await?;

    let switch_run = app
        .workflow(AwaitDeliverySwitchPayment {
            order_id: rudi_order.id,
            wait_seconds: 600,
        })
        .await;
    switch_run.assert_sleeping();

    app.travel(10.minutes());
    switch_run.advance().await;
    switch_run.assert_completed();

    let reverted = Order::query().find_or_fail(rudi_order.id).await?;
    assert!(reverted.pending_delivery_switch_expires_at.is_none());
    assert_eq!(reverted.delivery_fee, 0);

    // 3. Once Proses Pengantaran, method switching is hard-locked.
    app.patch(format!("/api/admin/orders/{pickup_token}/status"))
        .acting_as(&admin)
        .json(json!({ "status": "proses_pengantaran" }))
        .await
        .assert_ok();

    app.post(format!("/api/orders/{pickup_token}/fulfillment-switches"))
        .json(json!({
            "fulfillment_method": "delivery",
            "delivery_address": "Jl. Anggrek 9",
            "delivery_lat": -7.979410,
            "delivery_lng": 112.621391
        }))
        .await
        .assert_invalid(&["status"]);

    Ok(())
}

#[laravel::test(app = app_with_webhook_secret)]
async fn admin_order_board_handles_queues_out_of_radius_and_status_transitions(
    app: Application,
) -> laravel::Result<()> {
    configure_store().await?;
    let admin = User::factory().admin().create().await?;
    let broadcasts = broadcast::fake();
    let workflows = workflow::fake();

    let soto = create!(Menu {
        name: "Soto",
        slug: "soto",
        category: MenuCategory::Makanan,
        base_price: 12000,
    })
    .await?;

    // Standard unpaid online order (must stay off kitchen queue_now).
    app.post("/api/orders")
        .json(json!({
            "customer_name": "Belum Bayar",
            "customer_whatsapp": "081100000001",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await
        .assert_created();

    // Confirmed Now queue order.
    let now_order = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Antrean Sekarang",
            "customer_whatsapp": "081100000002",
            "fulfillment_method": "pickup",
            "payment_method": "cash_on_pickup",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    now_order.assert_created();
    let now_token = now_order.json()["data"]["public_token"].as_str().unwrap().to_owned();

    // Scheduled pickup order.
    let future = laravel::now().plus(3.hours()).timestamp().to_string();
    app.post("/api/orders")
        .json(json!({
            "customer_name": "Pickup Nanti",
            "customer_whatsapp": "081100000003",
            "fulfillment_method": "pickup",
            "payment_method": "cash_on_pickup",
            "scheduled_pickup_at": future,
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await
        .assert_created();

    // Out-of-radius order awaiting admin courier fee.
    let far_order = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Jauh Banget",
            "customer_whatsapp": "081100000004",
            "fulfillment_method": "delivery",
            "payment_method": "qris",
            "delivery_address": "Luar 4 km",
            "delivery_lat": -7.943400,
            "delivery_lng": 112.621391,
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    far_order.assert_created();
    let far_token = far_order.json()["data"]["public_token"].as_str().unwrap().to_owned();

    app.get("/api/admin/orders")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("meta.queue_now_count", 1)
                .equals("meta.scheduled_pickups_count", 1)
                .has_count("data.queue_now", 1)
                .has_count("data.scheduled_pickups", 1)
                .has_count("data.alerts.out_of_radius", 1)
                .etc()
        });

    // Admin sets third-party courier fee for out-of-radius order -> starts countdown & workflow.
    app.patch(format!("/api/admin/orders/{far_token}/out-of-radius"))
        .acting_as(&admin)
        .json(json!({ "delivery_fee": 25000 }))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("data.delivery.fee", 25000)
                .equals("data.pricing.total_amount", 37000)
                .has("data.payment.expires_at")
                .etc()
        });

    workflows.assert_started_times::<AwaitOrderPayment>(2);

    // Invalid transition (unpaid -> pesanan_dibuat directly via admin) is rejected.
    app.patch(format!("/api/admin/orders/{far_token}/status"))
        .acting_as(&admin)
        .json(json!({ "status": "pesanan_dibuat" }))
        .await
        .assert_invalid(&["status"]);

    // Full valid lifecycle: pesanan_dibuat -> memasak -> proses_pengantaran -> selesai.
    for next_status in ["memasak", "proses_pengantaran", "selesai"] {
        app.patch(format!("/api/admin/orders/{now_token}/status"))
            .acting_as(&admin)
            .json(json!({ "status": next_status }))
            .await
            .assert_ok()
            .assert_json_matches(|json| json.equals("data.status", next_status).etc());
    }

    broadcasts.assert_broadcasted_times::<OrderStatusChanged>(3);

    Ok(())
}

#[laravel::test(app = app_with_webhook_secret)]
async fn webhook_rejects_missing_or_underpaid_amounts_for_orders_and_addons(app: Application) -> laravel::Result<()> {
    configure_store().await?;
    let broadcasts = broadcast::fake();
    let _workflows = workflow::fake();

    let soto = create!(Menu {
        name: "Soto",
        slug: "soto",
        category: MenuCategory::Makanan,
        base_price: 12000,
    })
    .await?;
    let teh = create!(Menu {
        name: "Teh",
        slug: "teh",
        category: MenuCategory::Minuman,
        base_price: 4000,
    })
    .await?;

    let created = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Bayu",
            "customer_whatsapp": "081211112222",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    created.assert_created();
    let token = created.json()["data"]["public_token"].as_str().unwrap().to_owned();

    // Missing, zero, and underpaid paid_amount must all be rejected (422).
    for bad_body in [
        json!({ "order_public_token": token, "status": "paid" }).to_string(),
        json!({ "order_public_token": token, "status": "paid", "paid_amount": 0 }).to_string(),
        json!({ "order_public_token": token, "status": "paid", "paid_amount": 11999 }).to_string(),
    ] {
        app.post("/api/webhooks/payments/midtrans")
            .header("content-type", "application/json")
            .header("x-payment-signature", sign_body(&bad_body))
            .body(bad_body)
            .await
            .assert_invalid(&["paid_amount"]);
    }
    broadcasts.assert_nothing_broadcasted();

    // Exact paid_amount confirms the order.
    let ok_body = json!({
        "order_public_token": token,
        "payment_reference": "INV-BAYU",
        "status": "paid",
        "paid_amount": 12000
    })
    .to_string();
    app.post("/api/webhooks/payments/midtrans")
        .header("content-type", "application/json")
        .header("x-payment-signature", sign_body(&ok_body))
        .body(ok_body)
        .await
        .assert_ok();

    let addon_res = app
        .post(format!("/api/orders/{token}/addons"))
        .json(json!({
            "payment_method": "qris",
            "items": [{ "menu_id": teh.id, "quantity": 2 }]
        }))
        .await;
    addon_res.assert_ok();
    let addon_token = addon_res.json()["data"]["pending_addon"]["public_token"]
        .as_str()
        .unwrap()
        .to_owned();

    // Underpaid or missing paid_amount on add-on webhook must fail (422) without promoting items.
    for bad_addon in [
        json!({ "addon_public_token": addon_token, "status": "paid" }).to_string(),
        json!({ "addon_public_token": addon_token, "status": "paid", "paid_amount": 4000 }).to_string(),
    ] {
        app.post("/api/webhooks/payments/midtrans")
            .header("content-type", "application/json")
            .header("x-payment-signature", sign_body(&bad_addon))
            .body(bad_addon)
            .await
            .assert_invalid(&["paid_amount"]);
    }
    broadcasts.assert_not_broadcasted::<OrderAddonAdded>();

    Ok(())
}

#[laravel::test(app = app_with_webhook_secret)]
async fn delivery_switch_webhook_validates_order_state_and_amount(app: Application) -> laravel::Result<()> {
    configure_store().await?;
    let _broadcasts = broadcast::fake();
    let _workflows = workflow::fake();

    let soto = create!(Menu {
        name: "Soto",
        slug: "soto",
        category: MenuCategory::Makanan,
        base_price: 12000,
    })
    .await?;

    // 1. Confirmed cash_on_pickup order switching to delivery requires exact full total_amount.
    let pickup = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Hadi",
            "customer_whatsapp": "081266667777",
            "fulfillment_method": "pickup",
            "payment_method": "cash_on_pickup",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    pickup.assert_created();
    let pickup_token = pickup.json()["data"]["public_token"].as_str().unwrap().to_owned();

    let switched = app
        .post(format!("/api/orders/{pickup_token}/fulfillment-switches"))
        .json(json!({
            "fulfillment_method": "delivery",
            "delivery_address": "Jl. Mawar 8",
            "delivery_lat": -7.979410,
            "delivery_lng": 112.621391
        }))
        .await;
    switched.assert_ok();
    let switch_total = switched.json()["data"]["pricing"]["total_amount"].as_i64().unwrap();

    // Underpaid switch webhook must fail 422.
    let underpaid = json!({
        "order_public_token": pickup_token,
        "status": "paid",
        "paid_amount": switch_total - 1
    })
    .to_string();
    app.post("/api/webhooks/payments/midtrans")
        .header("content-type", "application/json")
        .header("x-payment-signature", sign_body(&underpaid))
        .body(underpaid)
        .await
        .assert_invalid(&["paid_amount"]);

    // Exact switch total confirms delivery switch.
    let exact = json!({
        "order_public_token": pickup_token,
        "payment_reference": "INV-SWITCH-1",
        "status": "paid",
        "paid_amount": switch_total
    })
    .to_string();
    app.post("/api/webhooks/payments/midtrans")
        .header("content-type", "application/json")
        .header("x-payment-signature", sign_body(&exact))
        .body(exact)
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("outcome", "delivery_switch_confirmed")
                .equals("data.fulfillment_method", "delivery")
                .equals("data.payment.status", "paid")
                .etc()
        });

    // 2. An unpaid MenungguPembayaran order with a stale pending_delivery_switch_expires_at
    // must NOT take the delivery-switch shortcut; it must go through normal confirmation & ticketing.
    let unpaid = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Eko",
            "customer_whatsapp": "081288889999",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    unpaid.assert_created();
    let unpaid_token = unpaid.json()["data"]["public_token"].as_str().unwrap().to_owned();

    let mut unpaid_order = Order::query()
        .filter(Order::customer_name.eq("Eko"))
        .first_or_fail()
        .await?;
    let future_ts = laravel::now().plus(10.minutes()).timestamp();
    update!(unpaid_order {
        pending_delivery_switch_expires_at: future_ts,
    })
    .await?;

    let normal_pay = json!({
        "order_public_token": unpaid_token,
        "payment_reference": "INV-EKO",
        "status": "paid",
        "paid_amount": 12000
    })
    .to_string();
    app.post("/api/webhooks/payments/midtrans")
        .header("content-type", "application/json")
        .header("x-payment-signature", sign_body(&normal_pay))
        .body(normal_pay)
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("outcome", "confirmed")
                .equals("data.status", "pesanan_dibuat")
                .equals("data.fulfillment_method", "pickup")
                .has("data.ticket_number")
                .etc()
        });

    Ok(())
}

#[laravel::test(app = app_with_webhook_secret)]
async fn concurrent_addons_are_serialized_and_webhook_rechecks_addon_limit(app: Application) -> laravel::Result<()> {
    configure_store().await?;
    let _broadcasts = broadcast::fake();
    let _workflows = workflow::fake();

    let soto = create!(Menu {
        name: "Soto",
        slug: "soto",
        category: MenuCategory::Makanan,
        base_price: 12000,
    })
    .await?;
    let teh = create!(Menu {
        name: "Teh",
        slug: "teh",
        category: MenuCategory::Minuman,
        base_price: 4000,
    })
    .await?;

    let created = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Lia",
            "customer_whatsapp": "081299990000",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    created.assert_created();
    let token = created.json()["data"]["public_token"].as_str().unwrap().to_owned();

    let pay_body = json!({
        "order_public_token": token,
        "payment_reference": "INV-LIA",
        "status": "paid",
        "paid_amount": 12000
    })
    .to_string();
    app.post("/api/webhooks/payments/midtrans")
        .header("content-type", "application/json")
        .header("x-payment-signature", sign_body(&pay_body))
        .body(pay_body)
        .await
        .assert_ok();

    let order = Order::query()
        .filter(Order::customer_name.eq("Lia"))
        .first_or_fail()
        .await?;

    // Fire two concurrent add_items calls against the same order; row lock must serialize them.
    let item = app::actions::orders::OrderItemInput {
        menu_id: teh.id,
        menu_variant_id: None,
        quantity: 1,
        notes: None,
    };
    let (res_a, res_b) = tokio::join!(
        app::actions::orders::add_items(
            order.clone(),
            app::models::PaymentMethod::Qris,
            None,
            vec![item.clone()],
            app::models::ActorType::Guest,
        ),
        app::actions::orders::add_items(
            order.clone(),
            app::models::PaymentMethod::Qris,
            None,
            vec![item],
            app::models::ActorType::Guest,
        ),
    );

    let ok_count = usize::from(res_a.is_ok()) + usize::from(res_b.is_ok());
    assert_eq!(ok_count, 1, "only one concurrent add-on may succeed");
    assert_eq!(
        OrderAddon::query()
            .filter(OrderAddon::order_id.eq(order.id))
            .count()
            .await?,
        1
    );

    // Even if addon_count already reached max_add_on_count before webhook settlement,
    // the webhook must flag admin review rather than exceeding the configured limit.
    let addon = OrderAddon::query()
        .filter(OrderAddon::order_id.eq(order.id))
        .first_or_fail()
        .await?;
    let mut order_mut = Order::query().find_or_fail(order.id).await?;
    update!(order_mut { addon_count: 1 }).await?;

    let addon_pay = json!({
        "addon_public_token": addon.public_token,
        "payment_reference": "INV-LIA-EXCESS",
        "status": "paid",
        "paid_amount": 4000
    })
    .to_string();
    app.post("/api/webhooks/payments/midtrans")
        .header("content-type", "application/json")
        .header("x-payment-signature", sign_body(&addon_pay))
        .body(addon_pay)
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("outcome", "flagged_late_payment")
                .equals("data.alerts.needs_admin_review", true)
                .equals("data.alerts.addon_count", 1)
                .etc()
        });

    Ok(())
}
