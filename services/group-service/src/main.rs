//! Service managing group operations.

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
        serde::{Serialize, json::Json},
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

/// A group.
#[derive(Serialize, FromRow)]
struct Group {
    /// The group name.
    name: String,
}

/// Get health status.
#[get("/health")]
const fn health() -> Json<Health> {
    Json(Health { status: "ok" })
}

/// Get some groups.
///
/// # Errors
///
/// Fails with an opaque [`InternalServerError`](Status::InternalServerError) if database access
/// fails.
#[get("/groups")]
async fn list_groups(db: &State<PgPool>) -> Result<Json<Vec<Group>>, Status> {
    // TODO: Use compile-time checked macro.
    let groups = query_as("SELECT name FROM groups LIMIT 100")
        .fetch_all(&**db)
        .await
        .map_err(|_| Status::InternalServerError)?;

    Ok(Json(groups))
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

    build()
        .manage(pool)
        .mount("/", routes![health, list_groups])
}
