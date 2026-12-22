use app::models::User;
use laravel::http::Method;
use laravel::testing::prelude::*;

fn app_with_reverb_and_cors() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "kerso-test"),
            ("REVERB_APP_KEY", "kerso-test-key"),
            ("REVERB_APP_SECRET", "kerso-test-secret"),
            ("REVERB_HOST", "127.0.0.1"),
            ("REVERB_PORT", "8080"),
            ("REVERB_SCHEME", "http"),
            ("CORS_ALLOWED_ORIGINS", "http://127.0.0.1:3000,http://localhost:3000"),
        ])
        .create()
}

fn app_with_public_reverb_and_trusted_proxies() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "kerso-prod"),
            ("REVERB_APP_KEY", "kerso-prod-key"),
            ("REVERB_APP_SECRET", "kerso-prod-secret"),
            ("REVERB_HOST", "reverb"),
            ("REVERB_PORT", "8080"),
            ("REVERB_SCHEME", "http"),
            ("REVERB_PUBLIC_HOST", "ws.kersotandhok.id"),
            ("REVERB_PUBLIC_PORT", "443"),
            ("REVERB_PUBLIC_SCHEME", "https"),
            ("TRUSTED_PROXIES", "127.0.0.1,172.16.0.0/12"),
            ("CORS_ALLOWED_ORIGINS", "https://kersotandhok.id"),
        ])
        .create()
}

#[laravel::test(app = app_with_reverb_and_cors)]
async fn admin_session_login_me_reverb_auth_and_logout_work_end_to_end(app: Application) -> laravel::Result<()> {
    app.get("/api/admin/me").await.assert_unauthorized();

    let member = User::factory().create().await?;
    let admin = User::factory().admin().create().await?;

    // Non-admin member cannot sign into admin dashboard.
    let member_attempt = app
        .post("/api/admin/login")
        .json(json!({
            "email": member.email,
            "password": "password"
        }))
        .await;
    member_attempt.assert_forbidden();

    app.get("/api/admin/me")
        .with_cookies_from(&member_attempt)
        .await
        .assert_unauthorized();

    // Wrong password returns 422 on email.
    app.post("/api/admin/login")
        .json(json!({
            "email": admin.email,
            "password": "wrong-password"
        }))
        .await
        .assert_invalid(&["email"]);

    // Valid admin login sets session cookie and returns Reverb CSRF token.
    let login = app
        .post("/api/admin/login")
        .json(json!({
            "email": admin.email,
            "password": "password"
        }))
        .await;
    login.assert_ok().assert_json_matches(|json| {
        json.scope("data", |data| {
            data.equals("id", admin.id)
                .equals("email", admin.email.as_str())
                .equals("is_admin", true)
                .etc()
        })
        .scope("reverb", |reverb| {
            reverb
                .equals("channel", "private-admin.orders")
                .equals("auth_endpoint", "/broadcasting/auth")
                .equals("key", "kerso-test-key")
                .equals("host", "127.0.0.1")
                .equals("port", 8080)
                .equals("scheme", "http")
                .satisfies("csrf_token", |token: String| !token.is_empty())
        })
    });

    let csrf_token = login.json()["reverb"]["csrf_token"].as_str().unwrap().to_owned();

    // Check session using cookies from login.
    app.get("/api/admin/me")
        .with_cookies_from(&login)
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("data.id", admin.id)
                .equals("reverb.csrf_token", csrf_token.as_str())
                .etc()
        });

    // Cross-site /broadcasting/auth without X-CSRF-TOKEN is rejected by CSRF protection.
    app.post("/broadcasting/auth")
        .with_cookies_from(&login)
        .header("sec-fetch-site", "cross-site")
        .json(json!({
            "channel_name": "private-admin.orders",
            "socket_id": "1234.5678"
        }))
        .await
        .assert_forbidden();

    // Authorize private-admin.orders Reverb channel cross-site using session cookie + X-CSRF-TOKEN.
    app.post("/broadcasting/auth")
        .with_cookies_from(&login)
        .header("sec-fetch-site", "cross-site")
        .header("x-csrf-token", &csrf_token)
        .json(json!({
            "channel_name": "private-admin.orders",
            "socket_id": "1234.5678"
        }))
        .await
        .assert_ok()
        .assert_json_matches(|json| json.has("auth").etc());

    // Logout invalidates session.
    let logout = app.post("/api/admin/logout").with_cookies_from(&login).await;
    logout.assert_no_content();

    app.get("/api/admin/me")
        .with_cookies_from(&logout)
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test(app = app_with_reverb_and_cors)]
async fn cors_allows_nextjs_origin_with_credentials_on_api_and_broadcasting(app: Application) -> laravel::Result<()> {
    for path in ["/api/admin/login", "/api/admin/me", "/broadcasting/auth"] {
        app.request(Method::OPTIONS, path)
            .header("origin", "http://127.0.0.1:3000")
            .header("access-control-request-method", "POST")
            .header("access-control-request-headers", "content-type,x-csrf-token")
            .await
            .assert_header("access-control-allow-origin", "http://127.0.0.1:3000")
            .assert_header("access-control-allow-credentials", "true");
    }

    Ok(())
}

#[laravel::test(app = app_with_reverb_and_cors)]
async fn admin_create_command_creates_and_updates_admin_user(app: Application) -> laravel::Result<()> {
    app.command_args([
        "admin:create",
        "--name",
        "Pemilik Warung",
        "--email",
        "Pemilik@KersoTandhok.id",
        "--password",
        "rahasia-kuat-123",
    ])
    .await
    .assert_successful();

    let login = app
        .post("/api/admin/login")
        .json(json!({
            "email": "pemilik@kersotandhok.id",
            "password": "rahasia-kuat-123"
        }))
        .await;
    login.assert_ok().assert_json_matches(|json| {
        json.equals("data.name", "Pemilik Warung")
            .equals("data.email", "pemilik@kersotandhok.id")
            .equals("data.is_admin", true)
            .etc()
    });

    Ok(())
}

#[laravel::test(app = app_with_public_reverb_and_trusted_proxies)]
async fn admin_session_returns_public_reverb_overrides_behind_proxy(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.get("/api/admin/me")
        .acting_as(&admin)
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-for", "203.0.113.10")
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.scope("reverb", |reverb| {
                reverb
                    .equals("channel", "private-admin.orders")
                    .equals("auth_endpoint", "/broadcasting/auth")
                    .equals("key", "kerso-prod-key")
                    .equals("host", "ws.kersotandhok.id")
                    .equals("port", 443)
                    .equals("scheme", "https")
                    .has("csrf_token")
            })
            .etc()
        });

    Ok(())
}

#[test]
fn proxy_config_strips_wildcard_in_production() {
    let prod = app::config::services::ProxyConfig {
        app_env: "production".to_owned(),
        trusted_proxies: Some("*, 127.0.0.1, 172.16.0.0/12".to_owned()),
    };
    assert_eq!(prod.parsed_proxies(), vec!["127.0.0.1", "172.16.0.0/12"]);

    let prod_wildcard_only = app::config::services::ProxyConfig {
        app_env: "production".to_owned(),
        trusted_proxies: Some("*".to_owned()),
    };
    assert!(prod_wildcard_only.parsed_proxies().is_empty());
}
