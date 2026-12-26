//! Helper for creating cors config for this projects services.

use {
    rocket::http::Method,
    rocket_cors::{AllowedOrigins, Cors, CorsOptions},
};

/// Creates cors options.
///
/// # Panics
///
/// Panics if building of Cors object fails.
#[inline]
pub fn make_cors() -> Cors {
    let allowed_origins = AllowedOrigins::some_exact(&[
        "http://localhost:5173", // For dev purposes
        "http://127.0.0.1:5173",
        "https://group-1-m7011e-ltu.se/", // Same origin, may not be needed to explicitly include it
    ]);

    CorsOptions {
        allowed_origins,
        allowed_methods: vec![
            Method::Get,
            Method::Post,
            Method::Delete,
            Method::Put,
            Method::Patch,
        ]
        .into_iter()
        .map(From::from)
        .collect(),
        allow_credentials: true,
        ..Default::default()
    }
    .to_cors()
    .expect("error while building CORS")
}
