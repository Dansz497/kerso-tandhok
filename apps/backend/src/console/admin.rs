use laravel::console::{Console, command};
use laravel::model::{create, update};

use crate::models::User;

/// Create or promote a Kerso Tandhok admin account without hardcoded seed credentials.
#[command("admin:create")]
pub async fn create_admin(
    /// Display name for the admin user.
    #[arg(long)]
    name: Option<String>,
    /// Login email for the admin user.
    #[arg(long)]
    email: Option<String>,
    /// Login password (at least 8 characters).
    #[arg(long)]
    password: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let raw_name = match name {
        Some(value) => value,
        None => console
            .ask("Nama admin:")
            .placeholder("Admin Warung")
            .required(true)
            .await?,
    };

    let raw_email = match email {
        Some(value) => value,
        None => console
            .ask("Email admin:")
            .placeholder("admin@example.com")
            .required(true)
            .validate(|value: &String| {
                if value.trim().contains('@') {
                    Ok(())
                } else {
                    Err("Masukkan alamat email yang valid.")
                }
            })
            .await?,
    };

    let raw_password = match password {
        Some(value) => value,
        None => console
            .password("Password admin (minimal 8 karakter):")
            .required(true)
            .validate(|value: &String| {
                if value.len() >= 8 {
                    Ok(())
                } else {
                    Err("Gunakan minimal 8 karakter.")
                }
            })
            .await?,
    };

    let normalized_name = raw_name.trim().to_owned();
    let normalized_email = raw_email.trim().to_lowercase();

    if normalized_name.is_empty() {
        console.error("Nama admin tidak boleh kosong.");
        return Ok(1);
    }

    if !normalized_email.contains('@') {
        console.error("Format email admin tidak valid.");
        return Ok(1);
    }

    if raw_password.len() < 8 {
        console.error("Password admin harus minimal 8 karakter.");
        return Ok(1);
    }

    if let Some(mut existing) = User::first_where(User::email.eq(&normalized_email)).await? {
        update!(existing {
            name: &normalized_name,
            password: &raw_password,
            email_verified_at: existing.email_verified_at.unwrap_or_else(|| laravel::now().timestamp()),
            is_admin: true,
        })
        .await?;

        console.success(format!("Akun admin diperbarui: {normalized_email}"));
        return Ok(0);
    }

    create!(User {
        name: &normalized_name,
        email: &normalized_email,
        email_verified_at: laravel::now(),
        password: &raw_password,
        is_admin: true,
    })
    .await?;

    console.success(format!("Akun admin dibuat: {normalized_email}"));

    Ok(0)
}
