//! Service managing user operations.

#![cfg_attr(
    test,
    allow(
        clippy::missing_panics_doc,
        reason = "Test mode marks `rocket` as publicly reachable (thus eligible for this lint), and the macro expansion prevents allowing it for only that item."
    )
)]

use {
    rocket::{
        State, build, get,
        http::Status,
        launch, routes,
        serde::{Serialize, json::Json, uuid::Uuid},
    },
    sqlx::{FromRow, PgPool, query_as},
    std::env::var as env_var,
};

/// Health check.
#[derive(Serialize)]
struct Health {
    /// The status.
    status: &'static str,
}

/// A summary of a user.
#[derive(Serialize, FromRow)]
struct UserSummary {
    /// The user ID.
    id: Uuid,
    /// The user's Email address.
    email: String,
}

/// Get health status.
#[get("/health")]
const fn health() -> Json<Health> {
    Json(Health { status: "ok" })
}

/// Get some users.
///
/// # Errors
///
/// Fails with an opaque [`InternalServerError`](Status::InternalServerError) if database access
/// fails.
#[get("/users")]
async fn list_users(db: &State<PgPool>) -> Result<Json<Vec<UserSummary>>, Status> {
    // TODO: Use compile-time checked macro.
    let users = query_as("SELECT id, email FROM users ORDER BY created_at LIMIT 100")
        .fetch_all(&**db)
        .await
        .map_err(|_| Status::InternalServerError)?;

    Ok(Json(users))
}

/// Entrypoint.
///
/// # Panics
///
/// - If `DATABASE_URL` is unset.
/// - If it fails to connect to the database.
#[launch]
async fn rocket() -> _ {
    // NOTE: Does not exist at compile time; `env` macro can't be used.
    let database_url = env_var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool = PgPool::connect(&database_url)
        .await
        .expect("failed to connect to database");

    build().manage(pool).mount("/", routes![health, list_users])
}
