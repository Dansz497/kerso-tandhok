use app::events::WhatsAppOtpIssued;
use app::models::{Menu, MenuCategory, Order, OrderAddon, PaymentInstruction, PaymentInstructionStatus, User};
use laravel::auth::social::{self, Provider};
use laravel::db;
use laravel::event;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::Value;

fn app_with_whatsapp_otp() -> Application {
    app::testing::configure()
        .with_envs([("WHATSAPP_OTP_ENABLED", "true")])
        .create()
}

#[laravel::test]
async fn member_whatsapp_otp_endpoints_return_not_found_when_disabled(app: Application) -> laravel::Result<()> {
    app.get("/api/store")
        .await
        .assert_ok()
        .assert_json_matches(|json| json.equals("data.auth.whatsapp_otp", false).etc());

    let events = event::fake().only::<WhatsAppOtpIssued>();

    app.post("/api/auth/whatsapp/otp")
        .json(json!({ "whatsapp": "0812-3456-7890" }))
        .await
        .assert_not_found();

    app.post("/api/auth/whatsapp/otp")
        .json(json!({}))
        .await
        .assert_not_found();

    app.post("/api/auth/whatsapp/verify")
        .json(json!({ "whatsapp": "081234567890", "code": "123456" }))
        .await
        .assert_not_found();

    assert!(events.dispatched::<WhatsAppOtpIssued>().is_empty());

    Ok(())
}

#[laravel::test(app = app_with_whatsapp_otp)]
async fn member_whatsapp_otp_login_orders_history_and_logout_work_end_to_end(app: Application) -> laravel::Result<()> {
    app.get("/api/store")
        .await
        .assert_ok()
        .assert_json_matches(|json| json.equals("data.auth.whatsapp_otp", true).etc());

    // Guest cannot access /api/me or /api/me/orders.
    app.get("/api/me").await.assert_unauthorized();
    app.get("/api/me/orders").await.assert_unauthorized();

    // Invalid phone number rejected.
    app.post("/api/auth/whatsapp/otp")
        .json(json!({ "whatsapp": "12345" }))
        .await
        .assert_invalid(&["whatsapp"]);

    let events = event::fake().only::<WhatsAppOtpIssued>();

    // Request OTP normalizes 08... -> 628... and does not leak OTP in HTTP response.
    let otp_res = app
        .post("/api/auth/whatsapp/otp")
        .json(json!({ "whatsapp": "0812-3456-7890" }))
        .await;
    otp_res.assert_ok().assert_json_matches(|json| {
        json.scope("data", |data| {
            data.equals("whatsapp", "6281234567890")
                .equals("expires_in_seconds", 300)
                .equals("delivery_channel", "log")
                .has("message")
        })
    });
    assert!(otp_res.json()["data"].get("code").is_none());

    let issued = events.dispatched::<WhatsAppOtpIssued>();
    assert_eq!(issued.len(), 1);
    let otp_code = issued[0].code.clone();
    assert_eq!(otp_code.len(), 6);

    // Wrong OTP fails validation without logging in.
    app.post("/api/auth/whatsapp/verify")
        .json(json!({
            "whatsapp": "081234567890",
            "code": "000000"
        }))
        .await
        .assert_invalid(&["code"]);

    // Valid OTP creates/signs in member and returns session cookie.
    let verified = app
        .post("/api/auth/whatsapp/verify")
        .json(json!({
            "whatsapp": "+62 812-3456-7890",
            "code": otp_code,
            "name": "Siti Member"
        }))
        .await;
    verified.assert_ok().assert_json_matches(|json| {
        json.scope("data", |data| {
            data.equals("name", "Siti Member")
                .equals("whatsapp", "6281234567890")
                .equals("is_admin", false)
                .equals("has_promo_access", true)
                .etc()
        })
    });

    // OTP cannot be reused after verification.
    app.post("/api/auth/whatsapp/verify")
        .json(json!({
            "whatsapp": "6281234567890",
            "code": otp_code
        }))
        .await
        .assert_invalid(&["code"]);

    // Session works on /api/me.
    app.get("/api/me")
        .with_cookies_from(&verified)
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("data.name", "Siti Member")
                .equals("data.whatsapp", "6281234567890")
                .etc()
        });

    // Create a menu, one guest order, and one logged-in member order.
    let soto = create!(Menu {
        name: "Soto",
        slug: "soto",
        category: MenuCategory::Makanan,
        base_price: 12000,
    })
    .await?;

    // Guest order should not appear in member's /api/me/orders.
    app.post("/api/orders")
        .json(json!({
            "customer_name": "Guest Lain",
            "customer_whatsapp": "089999999999",
            "fulfillment_method": "pickup",
            "payment_method": "cash_on_pickup",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await
        .assert_created();

    let member_order = app
        .post("/api/orders")
        .with_cookies_from(&verified)
        .json(json!({
            "customer_name": "Siti Member",
            "customer_whatsapp": "6281234567890",
            "fulfillment_method": "pickup",
            "payment_method": "cash_on_pickup",
            "items": [{ "menu_id": soto.id, "quantity": 2 }]
        }))
        .await;
    member_order.assert_created();
    let member_token = member_order.json()["data"]["public_token"].as_str().unwrap().to_owned();

    // Cash on pickup order has instruction: null.
    assert_eq!(member_order.json()["data"]["payment"]["instruction"], Value::Null);

    app.get("/api/me/orders")
        .with_cookies_from(&verified)
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.has_count("data", 1)
                .equals("data.0.public_token", member_token.as_str())
                .equals("meta.total", 1)
                .etc()
        });

    // Member logout clears session.
    let logout = app.post("/api/auth/logout").with_cookies_from(&verified).await;
    logout.assert_no_content();

    app.get("/api/me")
        .with_cookies_from(&logout)
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn member_google_oauth_handles_success_cancel_and_unverified_email(app: Application) -> laravel::Result<()> {
    let social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-member-1")
            .name("Budi Google")
            .verified_email("budi@example.com"),
    );

    app.get("/auth/google/redirect").await.assert_redirect();
    social.assert_redirected(Provider::GOOGLE);

    let callback = app.get("/auth/google/callback").await;
    callback.assert_redirect_to("http://127.0.0.1:3000/promo?auth=success");

    app.get("/api/me")
        .with_cookies_from(&callback)
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("data.name", "Budi Google")
                .equals("data.email", "budi@example.com")
                .equals("data.provider", "google")
                .equals("data.is_admin", false)
                .equals("data.has_promo_access", true)
                .etc()
        });

    drop(social);

    // Denied consent redirects cleanly back to frontend /promo?auth=cancelled.
    let _denied = social::fake().denied(Provider::GOOGLE);
    app.get("/auth/google/callback")
        .await
        .assert_redirect_to("http://127.0.0.1:3000/promo?auth=cancelled");
    drop(_denied);

    // Unverified email does not link/create account.
    let _unverified = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-unverified-2").unverified_email("unverified@example.com"),
    );
    app.get("/auth/google/callback")
        .await
        .assert_redirect_to("http://127.0.0.1:3000/promo?auth=unverified_email");

    assert!(
        User::first_where(User::email.eq("unverified@example.com"))
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn ready_payment_instructions_serialize_for_order_and_pending_addon(app: Application) -> laravel::Result<()> {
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
            "customer_name": "Rina",
            "customer_whatsapp": "081234567891",
            "fulfillment_method": "pickup",
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    created.assert_created();
    let token = created.json()["data"]["public_token"].as_str().unwrap().to_owned();

    // Without gateway configured, unpaid online order returns gateway_unavailable.
    created.assert_json_matches(|json| {
        json.equals("data.payment.instruction.status", "gateway_unavailable")
            .etc()
    });

    // When a gateway adapter persists a ready PaymentInstruction, API returns it verbatim.
    let mut order = Order::query()
        .filter(Order::public_token.eq(token.parse::<laravel::str::Uuid>().unwrap()))
        .first()
        .await?
        .unwrap();

    update!(order {
        payment_provider: "midtrans",
        payment_reference: "INV-QRIS-001",
        payment_instruction: db::Json(PaymentInstruction {
            status: PaymentInstructionStatus::Ready,
            provider: Some("midtrans".to_owned()),
            payment_reference: Some("INV-QRIS-001".to_owned()),
            checkout_url: Some("https://pay.example.test/qris/INV-QRIS-001".to_owned()),
            qris_payload: Some("000201010212...".to_owned()),
            qris_image_url: None,
            va_bank: None,
            va_number: None,
            message: None,
        }),
    })
    .await?;

    app.get(format!("/api/orders/{token}"))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.scope("data.payment.instruction", |instruction| {
                instruction
                    .equals("status", "ready")
                    .equals("provider", "midtrans")
                    .equals("payment_reference", "INV-QRIS-001")
                    .equals("checkout_url", "https://pay.example.test/qris/INV-QRIS-001")
                    .equals("qris_payload", "000201010212...")
                    .equals("message", Value::Null)
                    .etc()
            })
            .etc()
        });

    // Mark order paid and create a pending add-on -> pending_addon has gateway_unavailable until adapter fills it.
    update!(order {
        status: app::models::OrderStatus::PesananDibuat,
        payment_status: app::models::PaymentStatus::Paid,
        payment_expires_at: None::<laravel::time::Timestamp>,
        ticket_number: 1,
    })
    .await?;

    let addon_res = app
        .post(format!("/api/orders/{token}/addons"))
        .json(json!({
            "payment_method": "qris",
            "items": [{ "menu_id": soto.id, "quantity": 1 }]
        }))
        .await;
    addon_res.assert_ok().assert_json_matches(|json| {
        json.equals("data.payment.instruction", Value::Null)
            .equals("data.pending_addon.payment_instruction.status", "gateway_unavailable")
            .etc()
    });

    let addon_token = addon_res.json()["data"]["pending_addon"]["public_token"]
        .as_str()
        .unwrap()
        .parse::<laravel::str::Uuid>()
        .unwrap();

    let mut addon = OrderAddon::query()
        .filter(OrderAddon::public_token.eq(addon_token))
        .first()
        .await?
        .unwrap();
    update!(addon {
        payment_instruction: db::Json(PaymentInstruction {
            status: PaymentInstructionStatus::Ready,
            provider: Some("midtrans".to_owned()),
            payment_reference: Some("INV-ADDON-001".to_owned()),
            checkout_url: Some("https://pay.example.test/qris/INV-ADDON-001".to_owned()),
            qris_payload: Some("000201010212-ADDON".to_owned()),
            qris_image_url: None,
            va_bank: None,
            va_number: None,
            message: None,
        }),
    })
    .await?;

    app.get(format!("/api/orders/{token}"))
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("data.pending_addon.payment_instruction.status", "ready")
                .equals(
                    "data.pending_addon.payment_instruction.checkout_url",
                    "https://pay.example.test/qris/INV-ADDON-001",
                )
                .etc()
        });

    Ok(())
}

#[test]
fn otp_signing_key_fails_closed_in_production_without_app_key() {
    let prod_missing = app::config::services::AppSecretConfig {
        app_env: "production".to_owned(),
        app_key: None,
    };
    assert!(prod_missing.otp_signing_key().is_err());

    let prod_blank = app::config::services::AppSecretConfig {
        app_env: "production".to_owned(),
        app_key: Some("   ".to_owned()),
    };
    assert!(prod_blank.otp_signing_key().is_err());

    let prod_set = app::config::services::AppSecretConfig {
        app_env: "production".to_owned(),
        app_key: Some("base64:real-production-secret".to_owned()),
    };
    assert_eq!(prod_set.otp_signing_key().unwrap(), "base64:real-production-secret");

    let local_fallback = app::config::services::AppSecretConfig {
        app_env: "local".to_owned(),
        app_key: None,
    };
    assert!(local_fallback.otp_signing_key().is_ok());
}
