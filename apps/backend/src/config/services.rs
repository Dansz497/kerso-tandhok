use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct PaymentGateway {
    #[env("PAYMENT_GATEWAY")]
    pub provider: Option<String>,
    #[env("PAYMENT_WEBHOOK_SECRET")]
    pub webhook_secret: Option<String>,
    #[env("MIDTRANS_SERVER_KEY")]
    pub midtrans_server_key: Option<String>,
    #[env("MIDTRANS_SIGNATURE_KEY")]
    pub midtrans_signature_key: Option<String>,
    #[env("MIDTRANS_IS_PRODUCTION", default = false)]
    pub midtrans_is_production: bool,
}

impl PaymentGateway {
    pub fn normalized_provider(&self) -> Option<String> {
        self.provider
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_ascii_lowercase)
    }

    pub fn midtrans_server_key(&self) -> Option<&str> {
        self.midtrans_server_key
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
    }

    pub fn midtrans_webhook_signing_key(&self) -> Option<&str> {
        self.midtrans_signature_key
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .or_else(|| self.midtrans_server_key())
    }

    pub fn is_midtrans_configured(&self) -> bool {
        self.normalized_provider().as_deref() == Some("midtrans") && self.midtrans_server_key().is_some()
    }

    pub fn is_configured(&self) -> bool {
        match self.normalized_provider().as_deref() {
            Some("midtrans") => self.midtrans_server_key().is_some(),
            Some(_) => true,
            None => false,
        }
    }

    pub fn midtrans_snap_base_url(&self) -> &'static str {
        if self.midtrans_is_production {
            "https://app.midtrans.com"
        } else {
            "https://app.sandbox.midtrans.com"
        }
    }

    pub fn midtrans_core_base_url(&self) -> &'static str {
        if self.midtrans_is_production {
            "https://api.midtrans.com"
        } else {
            "https://api.sandbox.midtrans.com"
        }
    }
}

#[derive(Debug, Clone, Section)]
pub struct FrontendConfig {
    #[env("FRONTEND_URL", default = "http://127.0.0.1:3000")]
    pub url: String,
}

#[derive(Debug, Clone, Section)]
pub struct ReverbClientConfig {
    #[env("REVERB_APP_KEY")]
    pub key: Option<String>,
    #[env("REVERB_HOST", default = "127.0.0.1")]
    pub host: String,
    #[env("REVERB_PORT", default = 8080)]
    pub port: u16,
    #[env("REVERB_SCHEME", default = "http")]
    pub scheme: String,
    #[env("REVERB_PUBLIC_HOST")]
    pub public_host: Option<String>,
    #[env("REVERB_PUBLIC_PORT")]
    pub public_port: Option<u16>,
    #[env("REVERB_PUBLIC_SCHEME")]
    pub public_scheme: Option<String>,
}

impl ReverbClientConfig {
    pub fn client_host(&self) -> String {
        self.public_host
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(&self.host)
            .to_owned()
    }

    pub fn client_port(&self) -> u16 {
        self.public_port.unwrap_or(self.port)
    }

    pub fn client_scheme(&self) -> String {
        self.public_scheme
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(&self.scheme)
            .to_owned()
    }
}

#[derive(Debug, Clone, Section)]
pub struct ProxyConfig {
    #[env("APP_ENV", default = "local")]
    pub app_env: String,
    #[env("TRUSTED_PROXIES")]
    pub trusted_proxies: Option<String>,
}

impl ProxyConfig {
    pub fn parsed_proxies(&self) -> Vec<String> {
        let allow_wildcard = matches!(self.app_env.as_str(), "local" | "testing");

        self.trusted_proxies
            .as_deref()
            .map(|raw| {
                raw.split(',')
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .filter(|value| allow_wildcard || *value != "*")
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Section)]
pub struct SocialAuthConfig {
    #[env("GOOGLE_CLIENT_ID")]
    pub google_client_id: Option<String>,
    #[env("GOOGLE_CLIENT_SECRET")]
    pub google_client_secret: Option<String>,
    #[env("WHATSAPP_OTP_ENABLED", default = false)]
    pub whatsapp_otp_enabled: bool,
}

impl SocialAuthConfig {
    pub fn is_google_configured(&self) -> bool {
        self.google_client_id
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty())
            && self
                .google_client_secret
                .as_deref()
                .is_some_and(|value| !value.trim().is_empty())
    }

    pub fn is_whatsapp_otp_enabled(&self) -> bool {
        self.whatsapp_otp_enabled
    }
}

const LOCAL_DEV_OTP_FALLBACK_KEY: &str = "kerso-tandhok-local-otp-key";

#[derive(Debug, Clone, Section)]
pub struct AppSecretConfig {
    #[env("APP_ENV", default = "local")]
    pub app_env: String,
    #[env("APP_KEY")]
    pub app_key: Option<String>,
}

impl AppSecretConfig {
    pub fn otp_signing_key(&self) -> laravel::Result<&str> {
        if let Some(key) = self.app_key.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
            return Ok(key);
        }

        if matches!(self.app_env.as_str(), "local" | "testing") {
            return Ok(LOCAL_DEV_OTP_FALLBACK_KEY);
        }

        Err(laravel::abort(500))
    }
}
