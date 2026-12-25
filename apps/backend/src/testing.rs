use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("APP_URL", "http://127.0.0.1:8000"),
            ("FRONTEND_URL", "http://127.0.0.1:3000"),
            ("TRUSTED_PROXIES", ""),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("REVERB_PUBLIC_HOST", ""),
            ("REVERB_PUBLIC_PORT", ""),
            ("REVERB_PUBLIC_SCHEME", ""),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("FILESYSTEM_DISK", "local"),
            ("GOOGLE_CLIENT_ID", ""),
            ("GOOGLE_CLIENT_SECRET", ""),
            ("WHATSAPP_OTP_ENABLED", "false"),
            ("PAYMENT_GATEWAY", ""),
            ("PAYMENT_WEBHOOK_SECRET", ""),
            ("MIDTRANS_SERVER_KEY", ""),
            ("MIDTRANS_SIGNATURE_KEY", ""),
            ("MIDTRANS_IS_PRODUCTION", "false"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}
