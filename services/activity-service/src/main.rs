//! Service managing activity tracking, tasks, and timelines.

#![cfg_attr(
    test,
    allow(
        clippy::missing_panics_doc,
        reason = "Test mode marks `rocket` as publicly reachable (thus eligible for this lint), and the macro expansion prevents allowing it for only that item."
    )
)]

mod activities;
mod error;
mod health;
mod tasks;
mod users;

use {
    crate::{
        activities::{
            group_active, group_timeline, latest, start_activity, stop_activity, user_timeline,
        },
        health::{live, ready},
        tasks::{create_task, delete_task, list_tasks},
        users::UserServiceClient,
    },
    auth::validator,
    rocket::{
        build, launch, routes,
        serde::{Deserialize, de::IgnoredAny, uuid::Uuid},
    },
    sqlx::{postgres::PgPoolOptions, sqlx_macros::migrate},
    std::env::var as env_var,
    tokio::join,
};

/// User claims from Keycloak.
#[derive(Debug, Deserialize)]
#[expect(dead_code, reason = "Must exist for deserialization.")]
struct Claims {
    /// Subject—user identity.
    pub sub: Uuid,
    /// Expiration time.
    pub exp: IgnoredAny,
    /// Issued at.
    pub iat: IgnoredAny,
    /// Audience.
    pub aud: IgnoredAny,
    /// Issuer.
    pub iss: IgnoredAny,
}

/// Entrypoint.
///
/// # Panics
///
/// Panics before server start if initializaiton steps fail.
#[launch]
async fn rocket() -> _ {
    let db_url = env_var("DATABASE_URL").expect("DATABASE_URL must be set");
    // FIXME: Assumes they don't end with `/`.
    let issuer_url = env_var("KEYCLOAK_ISSUER_URL").expect("KEYCLOAK_ISSUER_URL must be set");
    let client_id = env_var("KEYCLOAK_CLIENT_ID").expect("KEYCLOAK_CLIENT_ID must be set");
    let user_service_url = env_var("USER_SERVICE_URL").expect("USER_SERVICE_URL must be set");

    let (pool, validator) = join!(
        async {
            let pool = PgPoolOptions::new()
                .max_connections(10)
                .connect(&db_url)
                .await
                .expect("failed to connect to database");

            migrate!()
                .run(&pool)
                .await
                .expect("failed to run database migrations");

            pool
        },
        async {
            validator(issuer_url, client_id)
                .await
                .expect("OIDC discovery failed")
        },
    );

    build()
        .manage(pool)
        .manage(validator)
        .manage(UserServiceClient::new(user_service_url))
        .mount(
            "/",
            routes![
                live,
                ready,
                list_tasks,
                create_task,
                delete_task,
                latest,
                group_timeline,
                user_timeline,
                start_activity,
                stop_activity,
                group_active,
            ],
        )
}
