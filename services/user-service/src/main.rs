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
mod image;
mod invites;
mod role;
mod users;

use {
    auth::validator,
    rocket::{
        build, launch, routes,
        serde::{Deserialize, uuid::Uuid},
    },
    sqlx::{postgres::PgPoolOptions, sqlx_macros::migrate, types::JsonValue},
    std::env::var as env_var,
    tokio::join,
};

const PUBLIC_BASE_URL: &str = "https://group-1-m7011e-ltu.se/";

#[derive(Debug, Deserialize)]
struct Claims {
    pub sub: Uuid,
    pub exp: f64,
    pub iat: f64,
    pub aud: JsonValue,
    pub iss: String,
}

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
            /*
            health::livez,
            health::readyz,
            users::get_user,
            users::get_user_pfp,
            users::put_user_pfp,
            groups::list_groups,
            groups::create_group,
            groups::get_group,
            groups::get_group_image,
            groups::put_group_image,
            groups::list_members,
            groups::delete_member,
            invites::accept_invite,
             */
        ],
    )
}
