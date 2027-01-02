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
#[cfg(test)]
mod tests;
mod users;

use {
    crate::{
        groups::*,
        health::{live, ready},
        image::MAX_GROUP_IMAGE_BYTES,
        invites::*,
        users::*,
    },
    auth::validator,
    cors::make_cors,
    rocket::{
        Build, Config, Rocket, custom,
        data::{Limits, ToByteUnit as _},
        launch, routes,
    },
    rocket_okapi::{
        openapi_get_routes,
        settings::{OpenApiSettings, UrlObject},
        swagger_ui::{SwaggerUIConfig, make_swagger_ui},
    },
    sqlx::{PgPool, postgres::PgPoolOptions, sqlx_macros::migrate},
    std::env::var as env_var,
    tokio::join,
};

/// Prefix for URLs returned to clients, without a trailing `/`.
///
/// Empty, so URLs are relative (`/api/...`): the API is served on the same origin as the frontend.
const PUBLIC_BASE_URL: &str = "";

/// Base path of the API documentation: Swagger UI, with the spec at `openapi.json` under it.
const DOCS_PATH: &str = "/docs/user-service";

/// Entrypoint.
///
/// # Panics
///
/// Panics before server start if initializaiton steps fail.
#[launch]
async fn rocket() -> _ {
    let db_url = env_var("DATABASE_URL").expect("DATABASE_URL must be set");
    let issuer_url = env_var("KEYCLOAK_ISSUER_URL").expect("KEYCLOAK_ISSUER_URL must be set");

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

    service(pool).manage(validator)
}

/// Build the service, except for the state that depends on other services.
fn service(pool: PgPool) -> Rocket<Build> {
    let spec_url = format!("{DOCS_PATH}/openapi.json");
    let openapi_settings =
        OpenApiSettings { json_path: spec_url.clone(), ..OpenApiSettings::default() };

    // One byte more than allowed, so that handlers can tell when an image is too large.
    let limits = Limits::default().limit("bytes", (MAX_GROUP_IMAGE_BYTES + 1).bytes());

    custom(Config::figment().merge(("limits", limits)))
        .manage(pool)
        .mount("/", routes![live, ready])
        .mount(
            "/",
            openapi_get_routes![
                openapi_settings:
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
            DOCS_PATH,
            make_swagger_ui(&SwaggerUIConfig {
                // Also list the other service's spec, so both APIs can be browsed from either page.
                urls: vec![
                    UrlObject::new("user-service", &spec_url),
                    UrlObject::new("activity-service", "/docs/activity-service/openapi.json"),
                ],
                ..Default::default()
            }),
        )
        .attach(make_cors())
}
