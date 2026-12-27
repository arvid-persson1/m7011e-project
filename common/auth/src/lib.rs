//! Minimal Rocket authentication library backed by OIDC discovery.
//!
//! Example usage:
//! ```ignore
//! use auth::{validator, AuthUser};
//!
//! #[derive(serde::Deserialize)]
//! struct Claims {
//!     sub: uuid::Uuid,
//!     // ...
//! }
//!
//! #[rocket::get("/profile")]
//! fn profile(user: Authenticated<Claims>) -> rocket::serde::json::Json<Uuid> {
//!     // If we reach here, the token was valid.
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

#[cfg(test)]
mod tests;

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
use {
    async_oidc_jwt_validator::{OidcConfig, OidcValidator},
    jsonwebtoken::errors::Error as JwtError,
    rocket::{
        State, async_trait,
        http::Status,
        request::{FromRequest, Outcome, Request},
        serde::Deserialize,
        tokio::time::timeout,
    },
    std::time::Duration,
};

/// How long validating a token may take, since it can involve fetching keys from the provider.
const VALIDATION_TIMEOUT: Duration = Duration::from_secs(5);

/// Construct a validator, fetching the initial key set.
///
/// `issuer_url` is the Keycloak realm issuer, e.g. `https://keycloak.example.com/realms/my-realm`.
/// Trailing `/` are removed, since the token's `iss` claim must match it exactly.
/// `client_id` is the audience your tokens are issued for.
///
/// # Errors
///
/// Fails if OIDC discovery fails (network, malformed response, etc.).
#[inline]
pub async fn validator(
    mut issuer_url: String,
    client_id: String,
) -> Result<OidcValidator, JwtError> {
    issuer_url.truncate(issuer_url.trim_end_matches('/').len());
    OidcConfig::new_with_discovery(issuer_url, client_id)
        .await
        .map(OidcValidator::new)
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
    /// No validator is being managed by Rocket.
    ValidatorMissing,
    /// `authorization` header is missing from request.
    MissingHeader,
    /// `authorization` header is not in the expected format.
    InvalidHeaderFormat,
    /// Validation failed because of an issue with the JWT.
    ValidationFailed(JwtError),
    /// The provider's keys were needed, but it did not respond in time.
    ProviderTimeout,
}

#[async_trait]
impl<'r, C> FromRequest<'r> for Authenticated<C>
where
    C: for<'de> Deserialize<'de>,
{
    type Error = AuthError;

    #[inline]
    async fn from_request(request: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        let Outcome::Success(validator) = request.guard::<&State<OidcValidator>>().await else {
            return Outcome::Error((Status::InternalServerError, AuthError::ValidatorMissing));
        };

        let Some(header) = request.headers().get_one("authorization") else {
            return Outcome::Error((Status::Unauthorized, AuthError::MissingHeader));
        };

        let Some(token) = header.strip_prefix("Bearer ") else {
            return Outcome::Error((Status::Unauthorized, AuthError::InvalidHeaderFormat));
        };

        match timeout(VALIDATION_TIMEOUT, validator.validate(token)).await {
            Ok(Ok(claims)) => Outcome::Success(Self { claims }),
            Ok(Err(err)) => {
                Outcome::Error((Status::Unauthorized, AuthError::ValidationFailed(err)))
            },
            Err(_) => Outcome::Error((Status::ServiceUnavailable, AuthError::ProviderTimeout)),
        }
    }
}

#[cfg(feature = "openapi")]
impl<C> OpenApiFromRequest<'_> for Authenticated<C>
where
    C: for<'de> Deserialize<'de>,
{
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
            "503".into() => object("The OIDC provider did not respond in time."),
        );

        Ok(Responses { responses, ..Default::default() })
    }
}
