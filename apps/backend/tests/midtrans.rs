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

fn sign_midtrans_notification(order_id: &str, status_code: &str, gross_amount: &str, signing_key: &str) -> String {
    let mut hasher = Sha512::new();
    hasher.update(order_id.as_bytes());
    hasher.update(status_code.as_bytes());
    hasher.update(gross_amount.as_bytes());
    hasher.update(signing_key.as_bytes());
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

fn fake_qris_charge_response(qr_string: &str) -> Value {
    json!({
        "status_code": "201",
        "status_message": "Success, QRIS transaction is created",
        "payment_type": "qris",
        "transaction_status": "pending",
        "qr_string": qr_string,
        "actions": [
            {
                "name": "generate-qr-code",
                "method": "GET",
                "url": "https://api.sandbox.midtrans.com/v2/qris/test-tx/qr-code"
            }
        ]
    })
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
async fn midtrans_core_qris_checkout_and_official_sha512_webhook_lifecycle(app: Application) -> laravel::Result<()> {
    configure_store().await?;
    let broadcasts = broadcast::fake();
    let _workflows = workflow::fake();

    let qr_payload = "00020101021226620014COM.GO-JEK.WWW.KERSO.TEST";
    let http = client::fake()
        .with(
            "https://api.sandbox.midtrans.com/v2/charge",
            fake_qris_charge_response(qr_payload),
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
    let total_amount = body["data"]["pricing"]["total_amount"].as_i64().unwrap();
    let payment_reference = body["data"]["payment"]["instruction"]["payment_reference"]
        .as_str()
        .unwrap()
        .to_owned();

    assert!(payment_reference.starts_with("KT-ORD-"));
    assert_eq!(body["data"]["payment"]["instruction"]["status"], "ready");
    assert_eq!(body["data"]["payment"]["instruction"]["provider"], "midtrans");
    assert_eq!(body["data"]["payment"]["instruction"]["qris_payload"], qr_payload);
    assert!(body["data"]["payment"]["instruction"]["qris_image_url"].is_null());
    assert!(body["data"]["payment"]["instruction"]["checkout_url"].is_null());
    assert_eq!(body["data"]["actions"]["can_cancel"], true);

    // base64("SB-Mid-server-kerso-test-key:")
    let expected_auth = "Basic U0ItTWlkLXNlcnZlci1rZXJzby10ZXN0LWtleTo=";
    http.assert_sent(|request| {
        let data = request.data();
        request.method() == Method::POST
            && request.url() == "https://api.sandbox.midtrans.com/v2/charge"
            && request.has_header("authorization", expected_auth)
            && data["payment_type"] == "qris"
            && data["qris"]["acquirer"] == "gopay"
            && data["transaction_details"]["order_id"] == payment_reference
            && data["transaction_details"]["gross_amount"] == total_amount
            && data["custom_expiry"]["unit"] == "minute"
            && data["custom_expiry"]["expiry_duration"] == 10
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

    // Official Midtrans `settlement` confirms the order, assigns ticket #001, and locks self-cancel.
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
                .equals("data.actions.can_cancel", false)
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
async fn midtrans_core_va_and_ewallet_return_native_instructions(app: Application) -> laravel::Result<()> {
    configure_store().await?;
    let _workflows = workflow::fake();

    let http = client::fake()
        .with(
            "https://api.sandbox.midtrans.com/v2/charge",
            client::sequence()
                .push(json!({
                    "status_code": "201",
                    "payment_type": "bank_transfer",
                    "va_numbers": [{ "bank": "bca", "va_number": "11122233344" }]
                }))
                .push(json!({
                    "status_code": "201",
                    "payment_type": "bank_transfer",
                    "va_numbers": [{ "bank": "bri", "va_number": "99988877766" }]
                }))
                .push(json!({
                    "status_code": "201",
                    "payment_type": "bank_transfer",
                    "permata_va_number": "856200001234"
                }))
                .push(json!({
                    "status_code": "201",
                    "payment_type": "gopay",
                    "actions": [
                        {
                            "name": "generate-qr-code",
                            "method": "GET",
                            "url": "https://api.sandbox.midtrans.com/v2/gopay/tx-gp/qr-code"
                        }
                    ]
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

    // 1. Default VA bank (BCA) when `va_bank` is omitted.
    app.post("/api/orders")
        .json(json!({
            "customer_name": "VA Default",
            "customer_whatsapp": "081200000001",
            "fulfillment_method": "pickup",
            "payment_method": "va",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await
        .assert_created()
        .assert_json_matches(|json| {
            json.equals("data.payment.instruction.status", "ready")
                .equals("data.payment.instruction.va_bank", "BCA")
                .equals("data.payment.instruction.va_number", "11122233344")
                .equals("data.payment.instruction.checkout_url", Value::Null)
                .etc()
        });

    // 2. Explicit VA bank (BRI).
    app.post("/api/orders")
        .json(json!({
            "customer_name": "VA BRI",
            "customer_whatsapp": "081200000002",
            "fulfillment_method": "pickup",
            "payment_method": "va",
            "va_bank": "bri",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await
        .assert_created()
        .assert_json_matches(|json| {
            json.equals("data.payment.instruction.va_bank", "BRI")
                .equals("data.payment.instruction.va_number", "99988877766")
                .etc()
        });

    // 3. Permata VA (`permata_va_number`).
    app.post("/api/orders")
        .json(json!({
            "customer_name": "VA Permata",
            "customer_whatsapp": "081200000003",
            "fulfillment_method": "pickup",
            "payment_method": "va",
            "va_bank": "permata",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await
        .assert_created()
        .assert_json_matches(|json| {
            json.equals("data.payment.instruction.va_bank", "Permata")
                .equals("data.payment.instruction.va_number", "856200001234")
                .etc()
        });

    // 4. E-Wallet (GoPay Core API QR image URL).
    app.post("/api/orders")
        .json(json!({
            "customer_name": "GoPay User",
            "customer_whatsapp": "081200000004",
            "fulfillment_method": "pickup",
            "payment_method": "ewallet",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await
        .assert_created()
        .assert_json_matches(|json| {
            json.equals("data.payment.instruction.status", "ready")
                .equals(
                    "data.payment.instruction.qris_image_url",
                    "https://api.sandbox.midtrans.com/v2/gopay/tx-gp/qr-code",
                )
                .equals("data.payment.instruction.checkout_url", Value::Null)
                .etc()
        });

    http.assert_sent(|req| req.data()["bank_transfer"]["bank"] == "bri");
    http.assert_sent(|req| req.data()["payment_type"] == "gopay");

    Ok(())
}

#[laravel::test(app = app_with_midtrans)]
async fn midtrans_falls_back_to_snap_when_core_api_channel_unavailable(app: Application) -> laravel::Result<()> {
    configure_store().await?;
    let _workflows = workflow::fake();

    let http = client::fake()
        .with(
            "https://api.sandbox.midtrans.com/v2/charge",
            json!({
                "status_code": "402",
                "status_message": "Payment channel is not activated"
            }),
        )
        .with(
            "https://app.sandbox.midtrans.com/snap/v1/transactions",
            json!({
                "token": "tok-fallback-1",
                "redirect_url": "https://app.sandbox.midtrans.com/snap/v4/redirection/tok-fallback-1"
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
            "customer_name": "Fallback User",
            "customer_whatsapp": "081234567899",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    created.assert_created();

    let snap_ref = created.json()["data"]["payment"]["instruction"]["payment_reference"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        created.json()["data"]["payment"]["instruction"]["checkout_url"],
        "https://app.sandbox.midtrans.com/snap/v4/redirection/tok-fallback-1"
    );

    // Core API attempted first, then Snap called with a fresh, distinct order_id.
    let sent = http.sent();
    assert_eq!(sent.len(), 2);
    let core_order_id = sent[0].data()["transaction_details"]["order_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let snap_order_id = sent[1].data()["transaction_details"]["order_id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(core_order_id, snap_order_id);
    assert_eq!(snap_order_id, snap_ref);

    // Webhook referencing the fallback Snap order_id settles the order cleanly.
    let sig = sign_midtrans_notification(&snap_ref, "200", "12000.00", TEST_MIDTRANS_KEY);
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": snap_ref,
            "status_code": "200",
            "gross_amount": "12000.00",
            "signature_key": sig,
            "transaction_status": "settlement",
            "transaction_id": "mid-fallback-settled"
        }))
        .await
        .assert_ok()
        .assert_json_matches(|json| json.equals("outcome", "confirmed").etc());

    Ok(())
}

#[laravel::test(app = app_with_midtrans)]
async fn midtrans_addon_delivery_switch_and_out_of_radius_use_core_api_and_settle(
    app: Application,
) -> laravel::Result<()> {
    configure_store().await?;
    let admin = User::factory().admin().create().await?;
    let broadcasts = broadcast::fake();
    let _workflows = workflow::fake();

    let http = client::fake()
        .with(
            "https://api.sandbox.midtrans.com/v2/charge",
            client::sequence()
                .push(fake_qris_charge_response("QR-INITIAL"))
                .push(fake_qris_charge_response("QR-ADDON"))
                .push(fake_qris_charge_response("QR-SWITCH"))
                .push(json!({
                    "status_code": "201",
                    "payment_type": "bank_transfer",
                    "va_numbers": [{ "bank": "bca", "va_number": "77700011122" }]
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

    // 1. Online pickup order -> settle initial QRIS payment.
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
    assert_eq!(
        created.json()["data"]["payment"]["instruction"]["qris_payload"],
        "QR-INITIAL"
    );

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

    // 2. Add-on on same ticket generates native QRIS (`KT-ADD-...`) and settles via Midtrans webhook.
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
        addon_resp.json()["data"]["pending_addon"]["payment_instruction"]["qris_payload"],
        "QR-ADDON"
    );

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

    // 3. Confirmed paid Pickup -> Delivery switch generates native QRIS (`KT-SW-...`) for delivery_fee only.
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
        switch_resp.json()["data"]["payment"]["instruction"]["qris_payload"],
        "QR-SWITCH"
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

    // 4. Out-of-radius Delivery waits for admin fee before calling Core API VA.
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
    assert_eq!(priced.json()["data"]["payment"]["instruction"]["va_bank"], "BCA");
    assert_eq!(
        priced.json()["data"]["payment"]["instruction"]["va_number"],
        "77700011122"
    );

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
async fn customer_can_cancel_unpaid_order_and_expires_midtrans_bill(app: Application) -> laravel::Result<()> {
    configure_store().await?;
    let _workflows = workflow::fake();

    let http = client::fake()
        .with(
            "https://api.sandbox.midtrans.com/v2/charge",
            fake_qris_charge_response("QR-CANCEL-ME"),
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

    // Unpaid online order can be cancelled by the customer and expires its Midtrans bill.
    let unpaid = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Batal Sendiri",
            "customer_whatsapp": "081234567890",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    unpaid.assert_created();
    let token = unpaid.json()["data"]["public_token"].as_str().unwrap().to_owned();
    let order_ref = unpaid.json()["data"]["payment"]["instruction"]["payment_reference"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(unpaid.json()["data"]["actions"]["can_cancel"], true);

    app.post(format!("/api/orders/{token}/cancel"))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("data.status", "dibatalkan")
                .equals("data.payment.status", "expired")
                .equals("data.payment.expires_at", Value::Null)
                .equals("data.payment.instruction", Value::Null)
                .equals("data.actions.can_cancel", false)
                .etc()
        });

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url() == format!("https://api.sandbox.midtrans.com/v2/{order_ref}/expire")
    });

    // Second cancel attempt on an already-cancelled order returns 422.
    app.post(format!("/api/orders/{token}/cancel"))
        .await
        .assert_invalid(&["status"]);

    // Confirmed cash pickup order (`pesanan_dibuat`) cannot be self-cancelled.
    let confirmed = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "Sudah Masuk Dapur",
            "customer_whatsapp": "081234567891",
            "fulfillment_method": "pickup",
            "payment_method": "cash_on_pickup",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    confirmed.assert_created();
    assert_eq!(confirmed.json()["data"]["actions"]["can_cancel"], false);

    let confirmed_token = confirmed.json()["data"]["public_token"].as_str().unwrap().to_owned();
    app.post(format!("/api/orders/{confirmed_token}/cancel"))
        .await
        .assert_invalid(&["status"]);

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
            "https://api.sandbox.midtrans.com/v2/charge",
            client::sequence()
                .push(fake_qris_charge_response("QR-V1"))
                .push(fake_qris_charge_response("QR-V2"))
                .push(fake_qris_charge_response("QR-ADDON-EXP"))
                .push(client::failed_connection())
                .push(client::failed_connection()),
        )
        .with(
            "https://app.sandbox.midtrans.com/snap/v1/transactions",
            client::sequence().push(client::failed_connection()).push(json!({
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
        updated.json()["data"]["payment"]["instruction"]["qris_payload"],
        "QR-V2"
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

    // 4. Connection error on both Core API and Snap degrades gracefully to `gateway_unavailable`.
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

    // 5. Disallowed redirect_url host in Snap fallback is rejected and downgraded to `gateway_unavailable`.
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
            "https://api.sandbox.midtrans.com/v2/charge",
            fake_qris_charge_response("QR-EXPIRE-1"),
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

#[laravel::test(app = app_with_midtrans_separate_signature_key)]
async fn midtrans_webhook_prefers_dedicated_signature_secret_key(app: Application) -> laravel::Result<()> {
    configure_store().await?;
    let _workflows = workflow::fake();

    let _http = client::fake()
        .with(
            "https://api.sandbox.midtrans.com/v2/charge",
            fake_qris_charge_response("QR-SIG-1"),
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

#[laravel::test(app = app_with_midtrans)]
async fn midtrans_webhook_rejects_mismatched_and_boundary_shifted_status_codes(
    app: Application,
) -> laravel::Result<()> {
    configure_store().await?;
    let broadcasts = broadcast::fake();
    let _workflows = workflow::fake();

    let _http = client::fake()
        .with(
            "https://api.sandbox.midtrans.com/v2/charge",
            fake_qris_charge_response("QR-STATUS-BIND"),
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
            "customer_name": "StatusBind",
            "customer_whatsapp": "081234567890",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    created.assert_created();

    let token = created.json()["data"]["public_token"].as_str().unwrap().to_owned();
    let order_ref = created.json()["data"]["payment"]["instruction"]["payment_reference"]
        .as_str()
        .unwrap()
        .to_owned();

    // 1. Captured `201` (pending) signature replayed with unsigned `transaction_status: "settlement"`.
    let pending_sig = sign_midtrans_notification(&order_ref, "201", "12000.00", TEST_MIDTRANS_KEY);
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": order_ref,
            "status_code": "201",
            "gross_amount": "12000.00",
            "signature_key": pending_sig,
            "transaction_status": "settlement",
            "transaction_id": "mid-forge-201"
        }))
        .await
        .assert_unauthorized();

    // 2. Captured `202` (expire/deny) signature replayed with `transaction_status: "settlement"`.
    let deny_sig = sign_midtrans_notification(&order_ref, "202", "12000.00", TEST_MIDTRANS_KEY);
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": order_ref,
            "status_code": "202",
            "gross_amount": "12000.00",
            "signature_key": deny_sig,
            "transaction_status": "settlement",
            "transaction_id": "mid-forge-202"
        }))
        .await
        .assert_unauthorized();

    // 3. Delimiter-free concatenation shift: "20" + "112000.00" == "201" + "12000.00".
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": order_ref,
            "status_code": "20",
            "gross_amount": "112000.00",
            "signature_key": pending_sig,
            "transaction_status": "settlement",
            "transaction_id": "mid-forge-shift"
        }))
        .await
        .assert_unauthorized();

    app.get(format!("/api/orders/{token}"))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("data.status", "menunggu_pembayaran")
                .equals("data.payment.status", "unpaid")
                .etc()
        });
    broadcasts.assert_nothing_broadcasted();

    Ok(())
}

#[laravel::test(app = app_with_midtrans)]
async fn switch_fulfillment_rechecks_status_under_row_lock_against_settlement_and_cancel(
    app: Application,
) -> laravel::Result<()> {
    configure_store().await?;
    let _workflows = workflow::fake();

    let _http = client::fake()
        .with(
            "https://api.sandbox.midtrans.com/v2/charge",
            fake_qris_charge_response("QR-RACE-1"),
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

    // Case A: Stale unpaid Pickup order settled before switch_fulfillment acquires row lock.
    let created = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "RaceSettle",
            "customer_whatsapp": "081234567891",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    created.assert_created();
    let order_ref = created.json()["data"]["payment"]["instruction"]["payment_reference"]
        .as_str()
        .unwrap()
        .to_owned();
    let stale_unpaid = Order::query()
        .filter(Order::payment_reference.eq(&order_ref))
        .first()
        .await?
        .unwrap();

    // Settle the order while caller still holds the stale MenungguPembayaran struct.
    let settle_sig = sign_midtrans_notification(&order_ref, "200", "12000.00", TEST_MIDTRANS_KEY);
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": order_ref,
            "status_code": "200",
            "gross_amount": "12000.00",
            "signature_key": settle_sig,
            "transaction_status": "settlement",
            "transaction_id": "mid-race-settle"
        }))
        .await
        .assert_ok();

    let switch_res = orders::switch_fulfillment(
        stale_unpaid.clone(),
        orders::SwitchFulfillmentParams {
            fulfillment_method: app::models::FulfillmentMethod::Delivery,
            scheduled_pickup_at: None,
            delivery_address: Some("Jl. Race Bypass".to_owned()),
            delivery_lat: Some(-7.979410),
            delivery_lng: Some(112.621391),
        },
        app::models::ActorType::Guest,
    )
    .await;
    assert!(
        switch_res.is_err(),
        "stale MenungguPembayaran switch must be rejected once order is settled"
    );

    let persisted = Order::query().find_or_fail(stale_unpaid.id).await?;
    assert_eq!(persisted.fulfillment_method, app::models::FulfillmentMethod::Pickup);
    assert_eq!(persisted.delivery_fee, 0);

    // Case B: Stale unpaid Pickup order cancelled before switch_fulfillment acquires row lock.
    let created_b = app
        .post("/api/orders")
        .json(json!({
            "customer_name": "RaceCancel",
            "customer_whatsapp": "081234567892",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    created_b.assert_created();
    let token_b = created_b.json()["data"]["public_token"].as_str().unwrap().to_owned();
    let stale_b = Order::query()
        .filter(Order::public_token.eq(token_b.parse::<laravel::str::Uuid>().unwrap()))
        .first()
        .await?
        .unwrap();

    app.post(format!("/api/orders/{token_b}/cancel")).await.assert_ok();

    let switch_b = orders::switch_fulfillment(
        stale_b.clone(),
        orders::SwitchFulfillmentParams {
            fulfillment_method: app::models::FulfillmentMethod::Delivery,
            scheduled_pickup_at: None,
            delivery_address: Some("Jl. Cancelled".to_owned()),
            delivery_lat: Some(-7.979410),
            delivery_lng: Some(112.621391),
        },
        app::models::ActorType::Guest,
    )
    .await;
    assert!(switch_b.is_err(), "stale switch must fail after cancellation");

    let persisted_b = Order::query().find_or_fail(stale_b.id).await?;
    assert_eq!(persisted_b.status, OrderStatus::Dibatalkan);
    assert_eq!(persisted_b.fulfillment_method, app::models::FulfillmentMethod::Pickup);

    Ok(())
}

#[laravel::test(app = app_with_midtrans)]
async fn late_reverted_delivery_switch_webhook_flags_admin_review(app: Application) -> laravel::Result<()> {
    configure_store().await?;
    let broadcasts = broadcast::fake();
    let _workflows = workflow::fake();

    let _http = client::fake()
        .with(
            "https://api.sandbox.midtrans.com/v2/charge",
            client::sequence()
                .push(fake_qris_charge_response("QR-PAID-PICKUP"))
                .push(fake_qris_charge_response("QR-LATE-SW")),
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
            "customer_name": "LateSwitch",
            "customer_whatsapp": "081234567893",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    created.assert_created();
    let token = created.json()["data"]["public_token"].as_str().unwrap().to_owned();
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
            "transaction_id": "mid-init-late-sw"
        }))
        .await
        .assert_ok();

    let switch_resp = app
        .post(format!("/api/orders/{token}/fulfillment-switches"))
        .json(json!({
            "fulfillment_method": "delivery",
            "delivery_address": "Jl. Mawar No. 9",
            "delivery_lat": -7.979410,
            "delivery_lng": 112.621391
        }))
        .await;
    switch_resp.assert_ok();

    let delivery_fee = switch_resp.json()["data"]["delivery"]["fee"].as_i64().unwrap();
    let sw_ref = switch_resp.json()["data"]["payment"]["instruction"]["payment_reference"]
        .as_str()
        .unwrap()
        .to_owned();
    let order_model = Order::query()
        .filter(Order::payment_reference.eq(&sw_ref))
        .first()
        .await?
        .unwrap();

    // Switch expires and reverts back to Pickup before late payment settles.
    assert!(orders::revert_pending_delivery_switch(order_model.id).await?);

    let fee_str = format!("{delivery_fee}.00");
    let sw_sig = sign_midtrans_notification(&sw_ref, "200", &fee_str, TEST_MIDTRANS_KEY);
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "order_id": sw_ref,
            "status_code": "200",
            "gross_amount": fee_str,
            "signature_key": sw_sig,
            "transaction_status": "settlement",
            "transaction_id": "mid-late-sw-settled"
        }))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("outcome", "flagged_late_payment")
                .equals("data.alerts.needs_admin_review", true)
                .equals("data.fulfillment_method", "pickup")
                .etc()
        });

    broadcasts.assert_broadcasted_times::<app::events::OrderLatePaymentFlagged>(1);

    Ok(())
}
