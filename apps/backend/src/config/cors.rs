use laravel::config::cors::{Allowed, Cors};
use laravel::config::{self, Env};
use laravel::time::ToSpan;

const DEFAULT_ORIGINS: [&str; 4] = [
    "http://127.0.0.1:3000",
    "http://localhost:3000",
    "http://127.0.0.1:8000",
    "http://localhost:8000",
];

#[config::section]
fn cors(env: &Env) -> Cors {
    let origins: Vec<String> = env
        .get::<String>("CORS_ALLOWED_ORIGINS")
        .map(|raw| {
            raw.split(',')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .filter(|list| !list.is_empty())
        .unwrap_or_else(|| DEFAULT_ORIGINS.into_iter().map(str::to_owned).collect());

    Cors {
        paths: vec!["api/*".to_owned(), "broadcasting/auth".to_owned()],
        methods: Allowed::Any,
        origins: Allowed::only(origins),
        origin_patterns: Vec::new(),
        headers: Allowed::Any,
        exposed_headers: Vec::new(),
        max_age: Some(600.seconds().into()),
        credentials: true,
    }
}
