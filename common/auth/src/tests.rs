//! Tests of the [`Authenticated`] guard against a mock OIDC provider.
//!
//! These check that token validation is set up correctly.

#![expect(
    clippy::missing_panics_doc,
    reason = "Tests and their helpers panic on failure."
)]

#[cfg(feature = "openapi")]
use rocket_okapi::{
    r#gen::OpenApiGenerator,
    request::{OpenApiFromRequest as _, RequestHeaderInput},
    settings::OpenApiSettings,
};
use {
    crate::{Authenticated, validator},
    rocket::{
        Config, async_test, custom, get,
        http::{Header as HttpHeader, Status},
        local::asynchronous::Client,
        log::LogLevel,
        routes,
        serde::{
            Deserialize,
            json::{Value, json},
        },
    },
    std::time::Duration,
    test_utils::MockServer,
};

/// Claims expected by a route for logged-in users.
#[derive(Deserialize)]
#[serde(crate = "rocket::serde")]
struct UserClaims {
    /// Subject.
    sub: String,
}

/// The only client accepted by a route for another service.
#[derive(Deserialize)]
#[serde(crate = "rocket::serde", rename_all = "kebab-case")]
enum ServiceClient {
    /// The user service.
    UserService,
}

/// Claims expected by a route for another service.
#[derive(Deserialize)]
#[serde(crate = "rocket::serde")]
struct ServiceClaims {
    /// The client the token was issued to.
    azp: ServiceClient,
}

/// Route for logged-in users.
#[get("/user")]
fn user_route(user: Authenticated<UserClaims>) -> String {
    user.claims.sub
}

/// Route for another service.
#[get("/service")]
fn service_route(service: Authenticated<ServiceClaims>) -> &'static str {
    let ServiceClaims { azp } = service.claims;
    match azp {
        ServiceClient::UserService => "user-service",
    }
}

/// Start a mock OIDC provider, which waits for `key_delay` before responding with its keys.
///
/// Returns its issuer URL and an `authorization` header with a token issued to `client` for `audience`.
fn start_provider(key_delay: Duration, client: &str, audience: &[&str]) -> (String, String) {
    let server = MockServer::new();
    let issuer = server.issuer.clone();
    let authorization =
        server.authorization(json!({ "aud": audience, "sub": "123", "azp": client }));
    server.serve(key_delay, |_, _| (404, Value::Null));
    (issuer, authorization)
}

/// Request `path` from a service with ID `user-service`, with `authorization` as the header, if any.
async fn request_with_header(issuer: &str, path: &str, authorization: Option<String>) -> Status {
    // A trailing slash should make no difference.
    let validator = validator(format!("{issuer}/"), "user-service".into())
        .await
        .expect("setup failed");
    let config = Config { log_level: LogLevel::Off, ..Config::debug_default() };
    let rocket = custom(config)
        .manage(validator)
        .mount("/", routes![user_route, service_route]);
    let client = Client::untracked(rocket).await.expect("invalid rocket");

    let mut request = client.get(path);
    if let Some(value) = authorization {
        request.add_header(HttpHeader::new("authorization", value));
    }
    request.dispatch().await.status()
}

/// Request `path` from a service with ID `user-service`, with a token issued to `client` for `audience`.
async fn request(path: &str, client: &str, audience: &[&str]) -> Status {
    let (issuer, authorization) = start_provider(Duration::ZERO, client, audience);
    request_with_header(&issuer, path, Some(authorization)).await
}

#[async_test]
async fn accepts_token_for_this_service() {
    let audience = ["user-service", "activity-service"];
    assert_eq!(request("/user", "frontend", &audience).await, Status::Ok);
}

#[async_test]
async fn rejects_token_for_other_service() {
    let audience = ["activity-service"];
    assert_eq!(
        request("/user", "frontend", &audience).await,
        Status::Unauthorized
    );
}

/// Users' tokens are issued for every service, so only the client keeps them out of routes for services.
#[async_test]
async fn claims_can_restrict_client() {
    let audience = ["user-service"];
    assert_eq!(
        request("/service", "user-service", &audience).await,
        Status::Ok
    );
    assert_eq!(
        request("/service", "frontend", &audience).await,
        Status::Unauthorized
    );
}

#[async_test]
async fn rejects_request_without_bearer_token() {
    let (issuer, bearer) = start_provider(Duration::ZERO, "frontend", &["user-service"]);
    let valid = bearer.strip_prefix("Bearer ").expect("not a bearer token");

    for authorization in [
        None,
        Some(valid.into()),
        Some(format!("Basic {valid}")),
        Some("Bearer not.a.token".into()),
    ] {
        let status = request_with_header(&issuer, "/user", authorization.clone()).await;
        assert_eq!(status, Status::Unauthorized, "{authorization:?}");
    }
}

#[async_test]
async fn gives_up_when_provider_hangs() {
    let (issuer, authorization) =
        start_provider(Duration::from_secs(30), "frontend", &["user-service"]);

    let status = request_with_header(&issuer, "/user", Some(authorization)).await;
    assert_eq!(status, Status::ServiceUnavailable);
}

#[async_test]
async fn requires_managed_validator() {
    let config = Config { log_level: LogLevel::Off, ..Config::debug_default() };
    let rocket = custom(config).mount("/", routes![user_route]);
    let client = Client::untracked(rocket).await.expect("invalid rocket");

    let status = client.get("/user").dispatch().await.status();
    assert_eq!(status, Status::InternalServerError);
}

/// Without this, Swagger UI would not send tokens, and clients would not know that routes need them.
#[cfg(feature = "openapi")]
#[test]
fn documents_authentication() {
    let mut generator = OpenApiGenerator::new(&OpenApiSettings::default());

    let input =
        Authenticated::<UserClaims>::from_request_input(&mut generator, "user".into(), true)
            .expect("failed to describe input");
    let RequestHeaderInput::Security(name, _, requirement) = input else {
        panic!("not described as a security scheme");
    };
    assert!(requirement.contains_key(&name), "scheme is not required");

    let responses = Authenticated::<UserClaims>::get_responses(&mut generator)
        .expect("failed to describe responses")
        .responses;
    assert!(responses.contains_key("401"), "401 is not described");
}
