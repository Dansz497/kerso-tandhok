use laravel::auth::Auth;
use laravel::auth::social::{self, Provider};
use laravel::config::Section;
use laravel::prelude::*;

use crate::actions::member_auth;
use crate::config::services::FrontendConfig;
use crate::models::User;

fn promo_redirect(frontend: &FrontendConfig, auth_state: &str) -> Redirect {
    let base = frontend.url.trim_end_matches('/');
    Redirect::to(format!("{base}/promo?auth={auth_state}"))
}

pub async fn redirect(
    auth: Auth<User>,
    frontend: Section<FrontendConfig>,
) -> laravel::Result<Redirect> {
    if auth.check().await? {
        return Ok(promo_redirect(&frontend, "already_signed_in"));
    }

    social::redirect(Provider::GOOGLE)
}

pub async fn callback(
    auth: Auth<User>,
    frontend: Section<FrontendConfig>,
) -> laravel::Result<Redirect> {
    let profile = match social::user(Provider::GOOGLE).await {
        Ok(profile) => profile,
        Err(social::Error::Denied) => return Ok(promo_redirect(&frontend, "cancelled")),
        Err(error) => return Err(error.into()),
    };

    let Some(user) = member_auth::find_or_create_google_user(&profile).await? else {
        return Ok(promo_redirect(&frontend, "unverified_email"));
    };

    auth.login(&user).remember(true).await?;

    Ok(promo_redirect(&frontend, "success"))
}
