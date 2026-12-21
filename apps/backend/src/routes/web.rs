use laravel::prelude::*;

use crate::http::handlers::{social_auth, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.get("/auth/google/redirect", social_auth::redirect);
    route.get("/auth/google/callback", social_auth::callback);

    route.fallback(async || laravel::abort(404));
}
