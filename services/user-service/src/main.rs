//! Service managing user operations.

#![cfg_attr(
    test,
    allow(
        clippy::missing_panics_doc,
        reason = "Test mode marks `rocket` as publicly reachable (thus eligible for this lint), and the macro expansion prevents allowing it for only that item."
    )
)]

mod claims;
mod error;
mod groups;
mod health;
mod image;
mod invites;
mod role;
mod users;

use {
    crate::{
        groups::*,
        health::{live, ready},
        invites::*,
        users::*,
    },
    auth::validator,
    rocket::{build, launch, routes},
    rocket_okapi::{
        openapi_get_routes,
        swagger_ui::{SwaggerUIConfig, make_swagger_ui},
    },
    sqlx::{postgres::PgPoolOptions, sqlx_macros::migrate},
    std::env::var as env_var,
    tokio::join,
};

/// The base URL of the application.
const PUBLIC_BASE_URL: &str = "https://group-1-m7011e-ltu.se/";

/// Entrypoint.
///
/// # Panics
///
/// Panics before server start if initializaiton steps fail.
#[launch]
async fn rocket() -> _ {
    let db_url = env_var("DATABASE_URL").expect("DATABASE_URL must be set");
    let issuer_url = {
        let mut url = env_var("KEYCLOAK_ISSUER_URL").expect("KEYCLOAK_ISSUER_URL must be set");
        #[expect(clippy::unwrap_used, reason = "Just validated.")]
        if url.ends_with('/') {
            _ = url.pop().unwrap();
        }
        url
    };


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
            validator(issuer_url, "user-service".into())
                .await
                .expect("OIDC discovery failed")
        },
    );

    build()
        .manage(pool)
        .manage(validator)
        .mount("/", routes![live, ready])
        .mount(
            "/",
            openapi_get_routes![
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
        .mount(
            "/swagger-ui/",
            make_swagger_ui(&SwaggerUIConfig {
                url: "../openapi.json".into(),
                ..Default::default()
            }),
        )
}
