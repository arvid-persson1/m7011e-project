//! Service managing activity tracking, tasks, and timelines.

#![cfg_attr(
    test,
    allow(
        clippy::missing_panics_doc,
        reason = "Test mode marks `rocket` as publicly reachable (thus eligible for this lint), and the macro expansion prevents allowing it for only that item."
    )
)]

mod activities;
mod claims;
mod error;
mod health;
mod tasks;
#[cfg(test)]
mod tests;
mod users;

use {
    crate::{
        activities::*,
        health::{live, ready},
        tasks::*,
        users::UserServiceClient,
    },
    auth::validator,
    cors::make_cors,
    rocket::{Build, Rocket, build, launch, routes},
    rocket_okapi::{
        openapi_get_routes,
        settings::{OpenApiSettings, UrlObject},
        swagger_ui::{SwaggerUIConfig, make_swagger_ui},
    },
    sqlx::{PgPool, postgres::PgPoolOptions, sqlx_macros::migrate},
    std::env::var as env_var,
    tokio::join,
};

/// Base path of the API documentation: Swagger UI, with the spec at `openapi.json` under it.
const DOCS_PATH: &str = "/docs/activity-service";

/// Entrypoint.
///
/// # Panics
///
/// Panics before server start if initializaiton steps fail.
#[launch]
async fn rocket() -> _ {
    let db_url = env_var("DATABASE_URL").expect("DATABASE_URL must be set");
    let issuer_url = env_var("KEYCLOAK_ISSUER_URL").expect("KEYCLOAK_ISSUER_URL must be set");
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
            validator(issuer_url, "activity-service".into())
                .await
                .expect("OIDC discovery failed")
        },
    );

    service(pool)
        .manage(validator)
        .manage(UserServiceClient::new(user_service_url))
}

/// Build the service, except for the state that depends on other services.
fn service(pool: PgPool) -> Rocket<Build> {
    let spec_url = format!("{DOCS_PATH}/openapi.json");
    let openapi_settings =
        OpenApiSettings { json_path: spec_url.clone(), ..OpenApiSettings::default() };

    build()
        .manage(pool)
        .mount("/", routes![live, ready])
        .mount(
            "/",
            openapi_get_routes![
                openapi_settings:
                list_tasks,
                create_task,
                delete_task,
                latest,
                group_timeline,
                user_timeline,
                current,
                start_activity,
                stop_activity,
                group_active,
            ],
        )
        .mount(
            DOCS_PATH,
            make_swagger_ui(&SwaggerUIConfig {
                // Also list the other service's spec, so both APIs can be browsed from either page.
                urls: vec![
                    UrlObject::new("activity-service", &spec_url),
                    UrlObject::new("user-service", "/docs/user-service/openapi.json"),
                ],
                ..Default::default()
            }),
        )
        .attach(make_cors())
}
