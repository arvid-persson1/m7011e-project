//! Service managing user operations.

#![cfg_attr(
    test,
    allow(
        clippy::missing_panics_doc,
        reason = "Test mode marks `rocket` as publicly reachable (thus eligible for this lint), and the macro expansion prevents allowing it for only that item."
    )
)]

mod error;
mod groups;
mod health;
mod image;
mod invites;
mod role;
mod users;

use {
    crate::{
        groups::{
            create_group, delete_group, get_group, get_group_image, get_members, get_user_groups,
            remove_member, set_group_image, update_group, update_member,
        },
        health::{live, ready},
        invites::{create_invite, describe_invite, use_invite},
        users::{get_user, get_user_pfp, set_user_pfp},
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

/// The base URL of the application.
const PUBLIC_BASE_URL: &str = "https://group-1-m7011e-ltu.se/";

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
    /// User's preferred username, used to instantiate their account if not present in the database.
    pub preferred_username: String,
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
    let client_id = env_var("KEYCLOAK_CLEINT_ID").expect("KEYCLOAK_CLEINT_ID must be set");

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

    build().manage(pool).manage(validator).mount(
        "/",
        routes![
            live,
            ready,
            get_user,
            get_user_pfp,
            set_user_pfp,
            get_group,
            get_group_image,
            get_members,
            get_user_groups,
            create_group,
            update_group,
            set_group_image,
            delete_group,
            update_member,
            remove_member,
            create_invite,
            describe_invite,
            use_invite
        ],
    )
}
