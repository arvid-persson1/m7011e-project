//! Minimal Rocket authentication library for tokens from an OIDC provider such as Keycloak.
//!
//! Example usage:
//! ```ignore
//! use auth::{Authenticated, TokenClaims, validator};
//!
//! #[derive(rocket::serde::Deserialize)]
//! struct Claims {
//!     sub: uuid::Uuid,
//!     // ...
//! }
//!
//! impl TokenClaims for Claims {
//!     const CLIENTS: &'static [&'static str] = &["frontend"];
//! }
//!
//! #[rocket::get("/profile")]
//! fn profile(user: Authenticated<Claims>) -> rocket::serde::json::Json<uuid::Uuid> {
//!     // If we reach here, the token was valid and issued to the frontend.
//!     rocket::serde::json::Json(user.claims.sub)
//! }
//!
//! #[rocket::launch]
//! async fn rocket() -> _ {
//!     let validator = validator(
//!         "https://keycloak.example.com/realms/my-realm".into(),
//!         "my-client-id".into(),
//!     )
//!     .await
//!     .expect("OIDC discovery failed");
//!
//!     rocket::build()
//!         .manage(validator)
//!         .mount("/", rocket::routes![profile])
//! }
//! ```

mod validator;

use rocket::{
    State, async_trait,
    http::Status,
    request::{FromRequest, Outcome, Request},
    serde::{Deserialize, de::DeserializeOwned},
};
#[cfg(feature = "openapi")]
use rocket_okapi::{
    OpenApiError,
    r#gen::OpenApiGenerator,
    okapi::{
        map,
        openapi3::{Object, RefOr, Response, Responses, SecurityScheme, SecuritySchemeData},
    },
    request::{OpenApiFromRequest, RequestHeaderInput},
};
pub use validator::{SetupError, ValidationError, Validator, validator};

/// Claims a route expects from a token, and which clients' tokens may carry them.
pub trait TokenClaims: DeserializeOwned {
    /// Client IDs whose tokens are accepted, checked against the token's `azp` (authorized party).
    ///
    /// For example `["frontend"]` for routes called by logged-in users, or a service's client ID for routes only it
    /// may call. Tokens from other clients are rejected even if issued for this service.
    const CLIENTS: &'static [&'static str];
}

/// Rocket request guard. `C` is the claims type expected from a token.
#[derive(Debug)]
pub struct Authenticated<C> {
    /// Validated claims.
    pub claims: C,
}

/// Errors that can occur while extracting/validating a token.
#[derive(Debug)]
pub enum AuthError {
    /// No [`Validator`] is being managed by Rocket.
    ValidatorMissing,
    /// `authorization` header is missing from request.
    MissingHeader,
    /// `authorization` header is not in the expected format.
    InvalidHeaderFormat,
    /// Validation failed: the token is invalid, not an access token, or its key cannot be found.
    ValidationFailed(ValidationError),
    /// The token was issued to a client not accepted by the route (`azp`).
    WrongClient(String),
}

/// The token claims checked by [`Authenticated`] itself, alongside the route's claims.
#[derive(Deserialize)]
#[serde(crate = "rocket::serde")]
struct Envelope<C> {
    /// Authorized party: the client the token was issued to.
    azp: String,
    /// The route's claims.
    #[serde(flatten)]
    claims: C,
}

#[async_trait]
impl<'r, C: TokenClaims> FromRequest<'r> for Authenticated<C> {
    type Error = AuthError;

    #[inline]
    async fn from_request(request: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        let fail = |err| Outcome::Error((Status::Unauthorized, err));

        let Outcome::Success(validator) = request.guard::<&State<Validator>>().await else {
            return Outcome::Error((Status::InternalServerError, AuthError::ValidatorMissing));
        };

        let Some(header) = request.headers().get_one("authorization") else {
            return fail(AuthError::MissingHeader);
        };

        let Some(token) = header.strip_prefix("Bearer ") else {
            return fail(AuthError::InvalidHeaderFormat);
        };

        let envelope: Envelope<C> = match validator.validate(token).await {
            Ok(envelope) => envelope,
            Err(err) => return fail(AuthError::ValidationFailed(err)),
        };

        if !C::CLIENTS.contains(&envelope.azp.as_str()) {
            return fail(AuthError::WrongClient(envelope.azp));
        }

        Outcome::Success(Self { claims: envelope.claims })
    }
}

#[cfg(feature = "openapi")]
impl<C: TokenClaims> OpenApiFromRequest<'_> for Authenticated<C> {
    #[inline]
    fn from_request_input(
        _: &mut OpenApiGenerator,
        _: String,
        _: bool,
    ) -> Result<RequestHeaderInput, OpenApiError> {
        let security_scheme = SecurityScheme {
            description: Some("JWT Bearer token authentication via OIDC".into()),
            data: SecuritySchemeData::Http {
                scheme: "bearer".into(),
                bearer_format: Some("JWT".into()),
            },
            extensions: Object::default(),
        };

        Ok(RequestHeaderInput::Security(
            "BearerAuth".into(),
            security_scheme,
            map!("BearerAuth".into() => Vec::new()),
        ))
    }

    #[inline]
    fn get_responses(_: &mut OpenApiGenerator) -> Result<Responses, OpenApiError> {
        let object = |desc| {
            RefOr::Object(Response { description: String::from(desc), ..Default::default() })
        };

        let responses = map!(
            "401".into() => object("Authentication failed: missing, malformed, or invalid token."),
            "500".into() => object("Internal server error."),
        );

        Ok(Responses { responses, ..Default::default() })
    }
}
