use laravel::auth::Auth;
use laravel::config::Section;
use laravel::hash::Password;
use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::rate_limit::Limit;
use serde::Serialize;

use crate::config::services::ReverbClientConfig;
use crate::models::User;

#[derive(Serialize)]
pub struct AdminSessionResponse {
    pub data: AdminUserResource,
    pub reverb: AdminReverbInfo,
}

#[derive(Serialize)]
pub struct AdminUserResource {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub is_admin: bool,
}

#[derive(Serialize)]
pub struct AdminReverbInfo {
    pub channel: &'static str,
    pub auth_endpoint: &'static str,
    pub csrf_token: String,
    pub key: Option<String>,
    pub host: String,
    pub port: u16,
    pub scheme: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreAdminSession {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required)]
    pub password: Password,
    #[serde(default)]
    pub remember: bool,
}

impl From<User> for AdminUserResource {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            name: user.name,
            email: user.email,
            is_admin: user.is_admin,
        }
    }
}

fn build_session_response(
    user: User,
    session: &Session,
    reverb: &ReverbClientConfig,
) -> AdminSessionResponse {
    AdminSessionResponse {
        data: AdminUserResource::from(user),
        reverb: AdminReverbInfo {
            channel: "private-admin.orders",
            auth_endpoint: "/broadcasting/auth",
            csrf_token: session.token().to_owned(),
            key: reverb.key.clone().filter(|value| !value.is_empty()),
            host: reverb.client_host(),
            port: reverb.client_port(),
            scheme: reverb.client_scheme(),
        },
    }
}

pub async fn store(
    auth: Auth<User>,
    session: Session,
    reverb: Section<ReverbClientConfig>,
    Valid(form): Valid<StoreAdminSession>,
) -> laravel::Result<Json<AdminSessionResponse>> {
    let user = auth
        .attempt(&form.email, &form.password)
        .remember(form.remember)
        .throttle(Limit::per_minute(5))
        .await?;

    if !user.is_admin {
        auth.logout().await?;
        return Err(laravel::abort(403));
    }

    Ok(Json(build_session_response(user, &session, &reverb)))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    session: Session,
    reverb: Section<ReverbClientConfig>,
) -> Json<AdminSessionResponse> {
    Json(build_session_response(user, &session, &reverb))
}

pub async fn destroy(auth: Auth<User>) -> laravel::Result<NoContent> {
    auth.logout().await?;

    Ok(NoContent)
}
