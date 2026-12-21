use hmac::{Hmac, KeyInit, Mac};
use laravel::auth::social;
use laravel::cache;
use laravel::hash::PasswordHash;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::events::WhatsAppOtpIssued;
use crate::models::User;

type HmacSha256 = Hmac<Sha256>;

pub const OTP_TTL_SECONDS: i64 = 300;
const OTP_MAX_ATTEMPTS: u8 = 5;

#[derive(Serialize, Deserialize)]
struct CachedOtp {
    code_hash: String,
    attempts: u8,
    expires_at: Timestamp,
}

#[derive(Serialize)]
pub struct OtpRequestResult {
    pub whatsapp: String,
    pub expires_in_seconds: i64,
    pub delivery_channel: &'static str,
    pub message: &'static str,
}

pub fn normalize_whatsapp(raw: &str) -> laravel::Result<String> {
    let digits = raw.trim().digits();

    let normalized = if let Some(rest) = digits.strip_prefix('0') {
        format!("62{rest}")
    } else {
        digits
    };

    if normalized.len() < 10 || normalized.len() > 15 || !normalized.starts_with("62") {
        invalid!(
            whatsapp => "Nomor WhatsApp harus nomor Indonesia yang valid (contoh: 081234567890)."
        );
    }

    Ok(normalized)
}

pub async fn request_whatsapp_otp(
    raw_whatsapp: &str,
    secret: &str,
) -> laravel::Result<OtpRequestResult> {
    let whatsapp = normalize_whatsapp(raw_whatsapp)?;
    let code = generate_otp_code();
    let code_hash = hash_otp(secret, &whatsapp, &code)?;
    let expires_at = laravel::now().plus(OTP_TTL_SECONDS.seconds()).timestamp();

    let entry = CachedOtp {
        code_hash,
        attempts: 0,
        expires_at,
    };

    cache::put(&otp_cache_key(&whatsapp), &entry, OTP_TTL_SECONDS.seconds()).await?;

    WhatsAppOtpIssued {
        whatsapp: whatsapp.clone(),
        code,
        expires_in_seconds: OTP_TTL_SECONDS,
    }
    .dispatch()
    .await?;

    Ok(OtpRequestResult {
        whatsapp,
        expires_in_seconds: OTP_TTL_SECONDS,
        delivery_channel: "log",
        message: "Kode OTP 6 digit telah dibuat dan berlaku selama 5 menit.",
    })
}

pub async fn verify_whatsapp_otp(
    raw_whatsapp: &str,
    code: &str,
    name: Option<&str>,
    secret: &str,
) -> laravel::Result<User> {
    let whatsapp = normalize_whatsapp(raw_whatsapp)?;
    let trimmed_code = code.trim();

    if trimmed_code.len() != 6 || !trimmed_code.bytes().all(|byte| byte.is_ascii_digit()) {
        invalid!(code => "Kode OTP harus terdiri dari 6 angka.");
    }

    let key = otp_cache_key(&whatsapp);
    let Some(mut entry) = cache::get::<CachedOtp>(&key).await? else {
        invalid!(code => "Kode OTP tidak ditemukan atau sudah kedaluwarsa. Minta kode baru.");
    };

    let now = laravel::now().timestamp();
    if entry.expires_at <= now {
        cache::forget(&key).await?;
        invalid!(code => "Kode OTP sudah kedaluwarsa. Silakan minta kode baru.");
    }

    if !verify_otp_hash(secret, &whatsapp, trimmed_code, &entry.code_hash)? {
        entry.attempts = entry.attempts.saturating_add(1);

        if entry.attempts >= OTP_MAX_ATTEMPTS {
            cache::forget(&key).await?;
            invalid!(code => "Terlalu banyak percobaan OTP salah. Silakan minta kode baru.");
        }

        let remaining = (entry.expires_at.as_second() - now.as_second()).max(1);
        cache::put(&key, &entry, remaining.seconds()).await?;
        invalid!(code => "Kode OTP tidak sesuai.");
    }

    cache::forget(&key).await?;

    let cleaned_name = name
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);

    if let Some(mut existing) = User::first_where(User::whatsapp.eq(&whatsapp)).await? {
        if let Some(next_name) = cleaned_name
            && existing.name.starts_with("Pelanggan ")
        {
            update!(existing { name: next_name }).await?;
        }

        return Ok(existing);
    }

    let suffix = &whatsapp[whatsapp.len().saturating_sub(4)..];
    let display_name = cleaned_name.unwrap_or_else(|| format!("Pelanggan {suffix}"));
    let internal_email = format!("wa-{whatsapp}@member.kersotandhok.local");

    let user = create!(User {
        name: display_name,
        email: internal_email,
        whatsapp: &whatsapp,
        is_admin: false,
    })
    .await?;

    Ok(user)
}

pub async fn find_or_create_google_user(
    profile: &social::User,
) -> laravel::Result<Option<User>> {
    if let Some(linked) = User::first_where(
        User::provider.eq(&profile.provider) & User::provider_id.eq(&profile.id),
    )
    .await?
    {
        return Ok(Some(linked));
    }

    let Some(email) = profile.verified_email().map(str::to_lowercase) else {
        return Ok(None);
    };

    if let Some(mut user) = User::first_where(User::email.eq(&email)).await? {
        if user.email_verified_at.is_none() {
            update!(user {
                password: None::<PasswordHash>,
                email_verified_at: laravel::now(),
            })
            .await?;
        }

        if user.provider.is_none() {
            update!(user {
                provider: &profile.provider,
                provider_id: &profile.id,
            })
            .await?;
        }

        return Ok(Some(user));
    }

    let display_name = profile
        .name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(&email);

    let user = create!(User {
        name: display_name,
        email: &email,
        email_verified_at: laravel::now(),
        provider: &profile.provider,
        provider_id: &profile.id,
        is_admin: false,
    })
    .await?;

    Ok(Some(user))
}

fn otp_cache_key(whatsapp: &str) -> String {
    format!("member_otp:wa:{whatsapp}")
}

fn generate_otp_code() -> String {
    // Rejection sampling from OS CSPRNG UUIDv4 bytes to avoid modulo bias.
    const UPPER_BOUND: u32 = 4_294_000_000;

    loop {
        let bytes = str::uuid().into_bytes();
        let value = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);

        if value < UPPER_BOUND {
            return format!("{:06}", value % 1_000_000);
        }
    }
}

fn hash_otp(secret: &str, whatsapp: &str, code: &str) -> laravel::Result<String> {
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).map_err(|_| laravel::abort(500))?;
    mac.update(whatsapp.as_bytes());
    mac.update(b":");
    mac.update(code.as_bytes());

    Ok(hex::encode(mac.finalize().into_bytes()))
}

fn verify_otp_hash(
    secret: &str,
    whatsapp: &str,
    code: &str,
    expected_hex: &str,
) -> laravel::Result<bool> {
    let Ok(expected) = hex::decode(expected_hex) else {
        return Ok(false);
    };

    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).map_err(|_| laravel::abort(500))?;
    mac.update(whatsapp.as_bytes());
    mac.update(b":");
    mac.update(code.as_bytes());

    Ok(mac.verify_slice(&expected).is_ok())
}
