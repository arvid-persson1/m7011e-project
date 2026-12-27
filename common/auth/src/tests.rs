//! Tests of the [`Authenticated`] guard against a mock OIDC provider.
//!
//! These check that token validation is set up correctly.
//!
//! `test-key.der` was generated for these tests and is used nowhere else.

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
    jsonwebtoken::{Algorithm, EncodingKey, Header, encode},
    rocket::{
        Config, async_test, custom, get,
        http::{Header as HttpHeader, Status},
        local::asynchronous::Client,
        log::LogLevel,
        routes,
        serde::{Deserialize, json::json},
    },
    std::{
        io::{Read as _, Write as _},
        net::TcpListener,
        thread::{sleep, spawn},
        time::{Duration, SystemTime, UNIX_EPOCH},
    },
};

/// The provider's signing key.
const KEY: &[u8] = include_bytes!("../test-key.der");

/// The public modulus of [`KEY`].
const MODULUS: &str = "pvveUSkOgGSgbAHoiU5loaAoopJ2KGezes7kCLknskZiPVxj8EzKwEtfxlonGEc12vJfS9Xu8EqwUOONyF-S0gNLKFq-_7B3mtCF2ugLV3j-MCJ2aSx1aOHpRFxIaqzuEE2T9hDqtkdMnwqCkYH9ObRpFWgDfR65rGMyUapHHEXG7lV2aDkXDPQzLniqqbHU2KIZ4zeh8x4crWSCUrsOTCJF2mDamT7ZocUIt7cnKr2iPkZ3W4cTjcohiHGakvAp9KxUTcteucesAyWUsT1qG8XIxaJ0OOP6Hs1vB16YyYv2bxpchrQ9NO7x5IEfuDEK0SOWPzjt5ZiKvVZtEWS8VQ";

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

/// Start a mock OIDC provider on a local port, returning its issuer URL.
///
/// It waits for `key_delay` before responding with its keys.
fn start_provider(key_delay: Duration) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("failed to bind");
    let address = listener.local_addr().expect("no local address");
    let issuer = format!("http://{address}/realms/test");

    let keys = json!({ "keys": [{ "kid": "key", "kty": "RSA", "alg": "RS256", "use": "sig", "n": MODULUS, "e": "AQAB" }] }).to_string();
    let discovery = json!({ "issuer": issuer, "jwks_uri": format!("{issuer}/certs") }).to_string();

    let _server = spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.expect("failed to accept");
            let mut request = [0; 4096];
            let read = stream.read(&mut request).expect("failed to read");
            let discover = String::from_utf8_lossy(&request[..read]).contains("/.well-known/");
            let body = if discover {
                &discovery
            } else {
                sleep(key_delay);
                &keys
            };
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{body}",
                body.len(),
            )
            .expect("failed to respond");
        }
    });

    issuer
}

/// A token from the provider at `issuer`, issued to `client` for `audience`.
fn token(issuer: &str, client: &str, audience: &[&str]) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock before epoch")
        .as_secs();
    let claims = json!({
        "iss": issuer,
        "aud": audience,
        "sub": "123",
        "exp": now + 300,
        "azp": client,
    });
    let header = Header { kid: Some("key".into()), ..Header::new(Algorithm::RS256) };
    encode(&header, &claims, &EncodingKey::from_rsa_der(KEY)).expect("failed to sign")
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
    let issuer = start_provider(Duration::ZERO);
    let bearer = format!("Bearer {}", token(&issuer, client, audience));
    request_with_header(&issuer, path, Some(bearer)).await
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
    let issuer = start_provider(Duration::ZERO);
    let valid = token(&issuer, "frontend", &["user-service"]);

    for authorization in [
        None,
        Some(valid.clone()),
        Some(format!("Basic {valid}")),
        Some("Bearer not.a.token".into()),
    ] {
        let status = request_with_header(&issuer, "/user", authorization.clone()).await;
        assert_eq!(status, Status::Unauthorized, "{authorization:?}");
    }
}

#[async_test]
async fn gives_up_when_provider_hangs() {
    let issuer = start_provider(Duration::from_secs(30));
    let bearer = format!("Bearer {}", token(&issuer, "frontend", &["user-service"]));

    let status = request_with_header(&issuer, "/user", Some(bearer)).await;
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
