//! The central [`Claims`] type and its methods.

use rocket::serde::{Deserialize, de::IgnoredAny, uuid::Uuid};

/// User claims from Keycloak.
#[derive(Debug, Deserialize)]
#[expect(dead_code, reason = "Must exist for deserialization.")]
pub(crate) struct Claims {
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
