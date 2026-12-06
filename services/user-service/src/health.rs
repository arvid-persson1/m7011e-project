//! Kubernetes health checks.

use {
    rocket::{State, get, http::Status},
    sqlx::{PgPool, query},
};

/// `livez` check.
#[get("/livez")]
pub(crate) const fn live() -> &'static str {
    "ok"
}

/// `readyz` check.
#[get("/readyz")]
pub(crate) async fn ready(pool: &State<PgPool>) -> Status {
    match query!("SELECT 1 AS ok").fetch_one(&**pool).await {
        Ok(_) => Status::Ok,
        Err(_) => Status::ServiceUnavailable,
    }
}
