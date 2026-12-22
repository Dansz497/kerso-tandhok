use app::actions::orders;
use app::events::{OrderAddonAdded, OrderConfirmed, OrderMethodSwitched};
use app::models::{Menu, MenuCategory, Order, OrderAddon, OrderStatus, Setting, User};
use laravel::http::{Method, client};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::{broadcast, workflow};
use serde_json::Value;
use sha2::{Digest, Sha512};

const TEST_MIDTRANS_KEY: &str = "SB-Mid-server-kerso-test-key";

fn app_with_midtrans() -> Application {
    app::testing::configure()
        .with_envs([
            ("PAYMENT_GATEWAY", "midtrans"),
            ("MIDTRANS_SERVER_KEY", TEST_MIDTRANS_KEY),
            ("MIDTRANS_IS_PRODUCTION", "false"),
        ])
        .create()
}

fn app_with_midtrans_missing_key() -> Application {
    app::testing::configure()
        .with_envs([
            ("PAYMENT_GATEWAY", "midtrans"),
            ("MIDTRANS_SERVER_KEY", ""),
            ("MIDTRANS_IS_PRODUCTION", "false"),
        ])
        .create()
}

fn sign_midtrans_notification(order_id: &str, status_code: &str, gross_amount: &str, server_key: &str) -> String {
    let mut hasher = Sha512::new();
    hasher.update(order_id.as_bytes());
    hasher.update(status_code.as_bytes());
    hasher.update(gross_amount.as_bytes());
    hasher.update(server_key.as_bytes());
    hex::encode(hasher.finalize())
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

#[laravel::test(app = app_with_midtrans_missing_key)]
async fn store_reports_gateway_unconfigured_when_midtrans_server_key_is_missing(
    app: Application,
) -> laravel::Result<()> {
    app.get("/api/store")
        .await
        .assert_ok()
        .assert_json_matches(|json| json.equals("data.payment.gateway_configured", false).etc());

    Ok(())
}

#[laravel::test(app = app_with_midtrans)]
async fn store_reports_gateway_configured_when_midtrans_server_key_is_set(app: Application) -> laravel::Result<()> {
    app.get("/api/store")
        .await
        .assert_ok()
        .assert_json_matches(|json| json.equals("data.payment.gateway_configured", true).etc());

    Ok(())
}

#[laravel::test(app = app_with_midtrans)]
async fn midtrans_snap_checkout_and_official_sha512_webhook_lifecycle(app: Application) -> laravel::Result<()> {
    configure_store().await?;
    let broadcasts = broadcast::fake();
    let _workflows = workflow::fake();

    let http = client::fake()
        .with(
            "https://app.sandbox.midtrans.com/snap/v1/transactions",
            json!({
                "token": "snap-token-order-1",
                "redirect_url": "https://app.sandbox.midtrans.com/snap/v4/redirection/snap-token-order-1"
            }),
        )
        .prevent_stray_requests();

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

    let body = created.json();
    let public_token = body["data"]["public_token"].as_str().unwrap().to_owned();
    let total_amount = body["data"]["pricing"]["total_amount"].as_i64().unwrap();
    let payment_reference = body["data"]["payment"]["instruction"]["payment_reference"]
        .as_str()
        .unwrap()
        .to_owned();

    assert!(payment_reference.starts_with("KT-ORD-"));
    assert_eq!(body["data"]["payment"]["instruction"]["status"], "ready");
    assert_eq!(body["data"]["payment"]["instruction"]["provider"], "midtrans");
    assert_eq!(
        body["data"]["payment"]["instruction"]["checkout_url"],
        "https://app.sandbox.midtrans.com/snap/v4/redirection/snap-token-order-1"
    );

    let expected_finish = format!("http://127.0.0.1:3000/pesanan/{public_token}");
    // base64("SB-Mid-server-kerso-test-key:")
    let expected_auth = "Basic U0ItTWlkLXNlcnZlci1rZXJzby10ZXN0LWtleTo=";
    http.assert_sent(|request| {
        let data = request.data();
        request.method() == Method::POST
            && request.url() == "https://app.sandbox.midtrans.com/snap/v1/transactions"
            && request.has_header("authorization", expected_auth)
            && data["transaction_details"]["order_id"] == payment_reference
            && data["transaction_details"]["gross_amount"] == total_amount
            && data["expiry"]["unit"] == "minutes"
            && data["expiry"]["duration"] == 10
            && data["callbacks"]["finish"] == expected_finish
            && data["enabled_payments"]
                .as_array()
                .is_some_and(|list| list.iter().any(|v| v == "other_qris"))
    });

    broadcasts.assert_nothing_broadcasted();

    let gross_amount_str = format!("{total_amount}.00");

    // Wrong SHA-512 signature_key is rejected with 401.
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": payment_reference,
            "status_code": "200",
            "gross_amount": gross_amount_str,
            "signature_key": "00deadbeef",
            "transaction_status": "settlement",
            "transaction_id": "mid-tx-bad"
        }))
        .await
        .assert_unauthorized();

    // Official Midtrans `pending` notification is ignored with 200 and keeps order unpaid.
    let pending_sig = sign_midtrans_notification(&payment_reference, "201", &gross_amount_str, TEST_MIDTRANS_KEY);
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": payment_reference,
            "status_code": "201",
            "gross_amount": gross_amount_str,
            "signature_key": pending_sig,
            "transaction_status": "pending",
            "transaction_id": "mid-tx-pending"
        }))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("outcome", "ignored")
                .equals("data.status", "menunggu_pembayaran")
                .equals("data.payment.status", "unpaid")
                .etc()
        });
    broadcasts.assert_nothing_broadcasted();

    // Fractional or mismatched gross_amount is rejected with 422 even with a valid signature.
    let fractional_amount = format!("{total_amount}.50");
    let fractional_sig = sign_midtrans_notification(&payment_reference, "200", &fractional_amount, TEST_MIDTRANS_KEY);
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": payment_reference,
            "status_code": "200",
            "gross_amount": fractional_amount,
            "signature_key": fractional_sig,
            "transaction_status": "settlement",
            "transaction_id": "mid-tx-frac"
        }))
        .await
        .assert_invalid(&["paid_amount"]);

    let underpaid_amount = "1000.00";
    let underpaid_sig = sign_midtrans_notification(&payment_reference, "200", underpaid_amount, TEST_MIDTRANS_KEY);
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": payment_reference,
            "status_code": "200",
            "gross_amount": underpaid_amount,
            "signature_key": underpaid_sig,
            "transaction_status": "settlement",
            "transaction_id": "mid-tx-under"
        }))
        .await
        .assert_invalid(&["paid_amount"]);

    // Official Midtrans `settlement` confirms the order, assigns ticket #001, and broadcasts once.
    let settle_sig = sign_midtrans_notification(&payment_reference, "200", &gross_amount_str, TEST_MIDTRANS_KEY);
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": payment_reference,
            "status_code": "200",
            "gross_amount": gross_amount_str,
            "signature_key": settle_sig,
            "transaction_status": "settlement",
            "transaction_id": "mid-tx-settled"
        }))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("outcome", "confirmed")
                .equals("data.status", "pesanan_dibuat")
                .equals("data.formatted_ticket", "#001")
                .equals("data.payment.status", "paid")
                .equals("data.payment.instruction", Value::Null)
                .etc()
        });

    broadcasts.assert_broadcasted_times::<OrderConfirmed>(1);

    // Duplicate settlement notification is idempotent.
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": payment_reference,
            "status_code": "200",
            "gross_amount": gross_amount_str,
            "signature_key": settle_sig,
            "transaction_status": "settlement",
            "transaction_id": "mid-tx-settled"
        }))
        .await
        .assert_ok()
        .assert_json_matches(|json| json.equals("outcome", "already_paid").etc());

    broadcasts.assert_broadcasted_times::<OrderConfirmed>(1);

    Ok(())
}

#[laravel::test(app = app_with_midtrans)]
async fn midtrans_addon_delivery_switch_and_out_of_radius_generate_snap_and_settle(
    app: Application,
) -> laravel::Result<()> {
    configure_store().await?;
    let admin = User::factory().admin().create().await?;
    let broadcasts = broadcast::fake();
    let _workflows = workflow::fake();

    let http = client::fake()
        .with(
            "https://app.sandbox.midtrans.com/snap/v1/transactions",
            client::sequence()
                .push(json!({
                    "token": "tok-initial",
                    "redirect_url": "https://app.sandbox.midtrans.com/snap/v4/redirection/tok-initial"
                }))
                .push(json!({
                    "token": "tok-addon",
                    "redirect_url": "https://app.sandbox.midtrans.com/snap/v4/redirection/tok-addon"
                }))
                .push(json!({
                    "token": "tok-switch",
                    "redirect_url": "https://app.sandbox.midtrans.com/snap/v4/redirection/tok-switch"
                }))
                .push(json!({
                    "token": "tok-far",
                    "redirect_url": "https://app.sandbox.midtrans.com/snap/v4/redirection/tok-far"
                })),
        )
        .prevent_stray_requests();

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

    // 1. Online pickup order -> settle initial payment.
    let created = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Sari",
            "customer_whatsapp": "081234567891",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    created.assert_created();
    let order_token = created.json()["data"]["public_token"].as_str().unwrap().to_owned();
    let init_ref = created.json()["data"]["payment"]["instruction"]["payment_reference"]
        .as_str()
        .unwrap()
        .to_owned();

    let init_sig = sign_midtrans_notification(&init_ref, "200", "12000.00", TEST_MIDTRANS_KEY);
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": init_ref,
            "status_code": "200",
            "gross_amount": "12000.00",
            "signature_key": init_sig,
            "transaction_status": "settlement",
            "transaction_id": "mid-init"
        }))
        .await
        .assert_ok();

    // 2. Add-on on same ticket generates Snap URL (`KT-ADD-...`) and settles via Midtrans webhook.
    let addon_resp = app
        .post(format!("/api/orders/{order_token}/addons"))
        .json(json!({
            "payment_method": "qris",
            "items": [{ "menu_id": teh.id, "quantity": 1 }]
        }))
        .await;
    addon_resp.assert_ok();

    let addon_ref = addon_resp.json()["data"]["pending_addon"]["payment_instruction"]["payment_reference"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(addon_ref.starts_with("KT-ADD-"));
    assert_eq!(
        addon_resp.json()["data"]["pending_addon"]["payment_instruction"]["checkout_url"],
        "https://app.sandbox.midtrans.com/snap/v4/redirection/tok-addon"
    );

    // Pending webhook on addon returns 200 Ignored and resolves parent order by addon payment_reference.
    let addon_pending_sig = sign_midtrans_notification(&addon_ref, "201", "4000.00", TEST_MIDTRANS_KEY);
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": addon_ref,
            "status_code": "201",
            "gross_amount": "4000.00",
            "signature_key": addon_pending_sig,
            "transaction_status": "pending",
            "transaction_id": "mid-addon-pending"
        }))
        .await
        .assert_ok()
        .assert_json_matches(|json| json.equals("outcome", "ignored").etc());

    let addon_sig = sign_midtrans_notification(&addon_ref, "200", "4000.00", TEST_MIDTRANS_KEY);
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": addon_ref,
            "status_code": "200",
            "gross_amount": "4000.00",
            "signature_key": addon_sig,
            "transaction_status": "settlement",
            "transaction_id": "mid-addon-settled"
        }))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("outcome", "addon_confirmed")
                .equals("data.pricing.total_amount", 16000)
                .etc()
        });
    broadcasts.assert_broadcasted_times::<OrderAddonAdded>(1);

    // 3. Confirmed paid Pickup -> Delivery switch generates Snap URL (`KT-SW-...`) for delivery_fee only.
    let switch_resp = app
        .post(format!("/api/orders/{order_token}/fulfillment-switches"))
        .json(json!({
            "fulfillment_method": "delivery",
            "delivery_address": "Jl. Melati No. 5",
            "delivery_lat": -7.979410,
            "delivery_lng": 112.621391
        }))
        .await;
    switch_resp.assert_ok();

    let delivery_fee = switch_resp.json()["data"]["delivery"]["fee"].as_i64().unwrap();
    let switch_ref = switch_resp.json()["data"]["payment"]["instruction"]["payment_reference"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(switch_ref.starts_with("KT-SW-"));
    assert_eq!(
        switch_resp.json()["data"]["payment"]["instruction"]["checkout_url"],
        "https://app.sandbox.midtrans.com/snap/v4/redirection/tok-switch"
    );

    let switch_amount_str = format!("{delivery_fee}.00");
    let switch_sig = sign_midtrans_notification(&switch_ref, "200", &switch_amount_str, TEST_MIDTRANS_KEY);
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": switch_ref,
            "status_code": "200",
            "gross_amount": switch_amount_str,
            "signature_key": switch_sig,
            "transaction_status": "settlement",
            "transaction_id": "mid-switch-settled"
        }))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("outcome", "delivery_switch_confirmed")
                .equals("data.fulfillment_method", "delivery")
                .equals("data.payment.instruction", Value::Null)
                .etc()
        });
    broadcasts.assert_broadcasted_times::<OrderMethodSwitched>(1);

    // 4. Out-of-radius Delivery waits for admin fee before requesting Snap.
    let far_order = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Jauh",
            "customer_whatsapp": "081234567892",
            "fulfillment_method": "delivery",
            "payment_method": "va",
            "delivery_address": "Luar 4 km",
            "delivery_lat": -7.943400,
            "delivery_lng": 112.621391,
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    far_order.assert_created();
    assert!(far_order.json()["data"]["payment"]["instruction"].is_null());
    http.assert_sent_count(3);

    let far_token = far_order.json()["data"]["public_token"].as_str().unwrap().to_owned();
    let priced = app
        .patch(format!("/api/admin/orders/{far_token}/out-of-radius"))
        .acting_as(&admin)
        .json(json!({ "delivery_fee": 25000 }))
        .await;
    priced.assert_ok();

    let far_ref = priced.json()["data"]["payment"]["instruction"]["payment_reference"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        priced.json()["data"]["payment"]["instruction"]["checkout_url"],
        "https://app.sandbox.midtrans.com/snap/v4/redirection/tok-far"
    );
    http.assert_sent(|request| {
        let data = request.data();
        data["transaction_details"]["order_id"] == far_ref
            && data["transaction_details"]["gross_amount"] == 37000
            && data["enabled_payments"]
                .as_array()
                .is_some_and(|list| list.iter().any(|v| v == "bca_va"))
    });

    let far_sig = sign_midtrans_notification(&far_ref, "200", "37000.00", TEST_MIDTRANS_KEY);
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": far_ref,
            "status_code": "200",
            "gross_amount": "37000.00",
            "signature_key": far_sig,
            "transaction_status": "settlement",
            "transaction_id": "mid-far-settled"
        }))
        .await
        .assert_ok()
        .assert_json_matches(|json| json.equals("outcome", "confirmed").etc());

    Ok(())
}

#[laravel::test(app = app_with_midtrans)]
async fn midtrans_replaces_unpaid_bill_expires_old_and_handles_upstream_failures(
    app: Application,
) -> laravel::Result<()> {
    configure_store().await?;
    let _workflows = workflow::fake();

    let http = client::fake()
        .with(
            "https://app.sandbox.midtrans.com/snap/v1/transactions",
            client::sequence()
                .push(json!({
                    "token": "tok-v1",
                    "redirect_url": "https://app.sandbox.midtrans.com/snap/v4/redirection/tok-v1"
                }))
                .push(json!({
                    "token": "tok-v2",
                    "redirect_url": "https://app.sandbox.midtrans.com/snap/v4/redirection/tok-v2"
                }))
                .push(json!({
                    "token": "tok-addon-exp",
                    "redirect_url": "https://app.sandbox.midtrans.com/snap/v4/redirection/tok-addon-exp"
                }))
                .push(client::failed_connection())
                .push(json!({
                    "token": "tok-phish",
                    "redirect_url": "https://evil.example/phish"
                })),
        )
        .with(
            "https://api.sandbox.midtrans.com/v2/*/expire",
            json!({ "status_code": "407", "transaction_status": "expire" }),
        )
        .prevent_stray_requests();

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

    // 1. Create unpaid order -> add item while unpaid -> old Midtrans bill expired & replaced.
    let created = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Rudi",
            "customer_whatsapp": "081234567893",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    created.assert_created();
    let token = created.json()["data"]["public_token"].as_str().unwrap().to_owned();
    let ref_v1 = created.json()["data"]["payment"]["instruction"]["payment_reference"]
        .as_str()
        .unwrap()
        .to_owned();

    let updated = app
        .post(format!("/api/orders/{token}/addons"))
        .json(json!({
            "payment_method": "qris",
            "items": [{ "menu_id": teh.id, "quantity": 1 }]
        }))
        .await;
    updated.assert_ok();
    let ref_v2 = updated.json()["data"]["payment"]["instruction"]["payment_reference"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(ref_v1, ref_v2);
    assert_eq!(
        updated.json()["data"]["payment"]["instruction"]["checkout_url"],
        "https://app.sandbox.midtrans.com/snap/v4/redirection/tok-v2"
    );

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url() == format!("https://api.sandbox.midtrans.com/v2/{ref_v1}/expire")
    });

    // 2. Expiring unpaid order calls Midtrans `/v2/{order_id}/expire`.
    let order = Order::query()
        .filter(Order::payment_reference.eq(&ref_v2))
        .first()
        .await?
        .unwrap();
    assert!(orders::expire_if_unpaid(order.id).await?);

    let reloaded = Order::query().find_or_fail(order.id).await?;
    assert_eq!(reloaded.status, OrderStatus::Kedaluwarsa);

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url() == format!("https://api.sandbox.midtrans.com/v2/{ref_v2}/expire")
    });

    // 3. Expiring an unpaid add-on also calls Midtrans `/v2/{order_id}/expire`.
    let paid_order = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Rina",
            "customer_whatsapp": "081234567894",
            "fulfillment_method": "pickup",
            "payment_method": "cash_on_pickup",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    paid_order.assert_created();
    let paid_token = paid_order.json()["data"]["public_token"].as_str().unwrap().to_owned();
    let mut paid_model = Order::query()
        .filter(Order::public_token.eq(paid_token.parse::<laravel::str::Uuid>().unwrap()))
        .first()
        .await?
        .unwrap();
    update!(paid_model {
        payment_method: app::models::PaymentMethod::Qris,
        payment_status: app::models::PaymentStatus::Paid,
    })
    .await?;

    let addon_created = app
        .post(format!("/api/orders/{paid_token}/addons"))
        .json(json!({
            "payment_method": "qris",
            "items": [{ "menu_id": teh.id, "quantity": 1 }]
        }))
        .await;
    addon_created.assert_ok();
    let addon_ref = addon_created.json()["data"]["pending_addon"]["payment_instruction"]["payment_reference"]
        .as_str()
        .unwrap()
        .to_owned();
    let addon_model = OrderAddon::query()
        .filter(OrderAddon::payment_reference.eq(&addon_ref))
        .first()
        .await?
        .unwrap();
    assert!(orders::expire_addon_if_unpaid(addon_model.id).await?);

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url() == format!("https://api.sandbox.midtrans.com/v2/{addon_ref}/expire")
    });

    // 4. Connection error degrades gracefully to `gateway_unavailable`.
    let conn_err_order = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Offline",
            "customer_whatsapp": "081234567895",
            "fulfillment_method": "pickup",
            "payment_method": "ewallet",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    conn_err_order.assert_created().assert_json_matches(|json| {
        json.equals("data.payment.instruction.status", "gateway_unavailable")
            .equals("data.payment.instruction.checkout_url", Value::Null)
            .etc()
    });

    // 5. Disallowed redirect_url host is rejected and downgraded to `gateway_unavailable`.
    let phish_order = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "HostCheck",
            "customer_whatsapp": "081234567896",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    phish_order.assert_created().assert_json_matches(|json| {
        json.equals("data.payment.instruction.status", "gateway_unavailable")
            .equals("data.payment.instruction.checkout_url", Value::Null)
            .etc()
    });

    Ok(())
}

#[laravel::test(app = app_with_midtrans)]
async fn midtrans_expire_webhook_expires_unpaid_order(app: Application) -> laravel::Result<()> {
    configure_store().await?;
    let _workflows = workflow::fake();

    let _http = client::fake()
        .with(
            "https://app.sandbox.midtrans.com/snap/v1/transactions",
            json!({
                "token": "tok-expire-1",
                "redirect_url": "https://app.sandbox.midtrans.com/snap/v4/redirection/tok-expire-1"
            }),
        )
        .with(
            "https://api.sandbox.midtrans.com/v2/*/expire",
            json!({ "status_code": "407", "transaction_status": "expire" }),
        )
        .prevent_stray_requests();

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
            "customer_name": "Exp",
            "customer_whatsapp": "081234567897",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    created.assert_created();

    let payment_reference = created.json()["data"]["payment"]["instruction"]["payment_reference"]
        .as_str()
        .unwrap()
        .to_owned();
    let sig = sign_midtrans_notification(&payment_reference, "202", "12000.00", TEST_MIDTRANS_KEY);

    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": payment_reference,
            "status_code": "202",
            "gross_amount": "12000.00",
            "signature_key": sig,
            "transaction_status": "expire",
            "transaction_id": "mid-tx-expire"
        }))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("outcome", "expired")
                .equals("data.status", "kedaluwarsa")
                .equals("data.payment.status", "expired")
                .equals("data.payment.instruction", Value::Null)
                .etc()
        });

    Ok(())
}

fn app_with_midtrans_separate_signature_key() -> Application {
    app::testing::configure()
        .with_envs([
            ("PAYMENT_GATEWAY", "midtrans"),
            ("MIDTRANS_SERVER_KEY", TEST_MIDTRANS_KEY),
            ("MIDTRANS_SIGNATURE_KEY", "SB-Mid-sig-separate-secret"),
            ("MIDTRANS_IS_PRODUCTION", "false"),
        ])
        .create()
}

#[laravel::test(app = app_with_midtrans_separate_signature_key)]
async fn midtrans_webhook_prefers_dedicated_signature_secret_key(app: Application) -> laravel::Result<()> {
    configure_store().await?;
    let _workflows = workflow::fake();

    let _http = client::fake()
        .with(
            "https://app.sandbox.midtrans.com/snap/v1/transactions",
            json!({
                "token": "tok-sig-1",
                "redirect_url": "https://app.sandbox.midtrans.com/snap/v4/redirection/tok-sig-1"
            }),
        )
        .prevent_stray_requests();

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
            "customer_name": "SigKey",
            "customer_whatsapp": "081234567898",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    created.assert_created();

    let payment_reference = created.json()["data"]["payment"]["instruction"]["payment_reference"]
        .as_str()
        .unwrap()
        .to_owned();

    // Signed with Server Key must be rejected when MIDTRANS_SIGNATURE_KEY is configured.
    let server_key_sig = sign_midtrans_notification(&payment_reference, "200", "12000.00", TEST_MIDTRANS_KEY);
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": payment_reference,
            "status_code": "200",
            "gross_amount": "12000.00",
            "signature_key": server_key_sig,
            "transaction_status": "settlement",
            "transaction_id": "mid-tx-wrong-key"
        }))
        .await
        .assert_unauthorized();

    // Signed with Signature Secret Key succeeds.
    let dedicated_sig = sign_midtrans_notification(&payment_reference, "200", "12000.00", "SB-Mid-sig-separate-secret");
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": payment_reference,
            "status_code": "200",
            "gross_amount": "12000.00",
            "signature_key": dedicated_sig,
            "transaction_status": "settlement",
            "transaction_id": "mid-tx-sig-ok"
        }))
        .await
        .assert_ok()
        .assert_json_matches(|json| json.equals("outcome", "confirmed").etc());

    Ok(())
}
