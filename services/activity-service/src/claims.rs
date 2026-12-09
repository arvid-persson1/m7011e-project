//! The central [`Claims`] type and its methods.

use rocket::serde::{Deserialize, de::IgnoredAny, uuid::Uuid};

/// User claims from Keycloak.
///
/// The ignored claims are still required, so tokens lacking them are rejected: the validator checks `iss` and `aud`
/// only when present.
#[derive(Debug, Deserialize)]
pub(crate) struct Claims {
    /// Subject—user identity.
    sub: Uuid,
    /// Expiration time.
    #[serde(rename = "exp")]
    _exp: IgnoredAny,
    /// Issued at.
    #[serde(rename = "iat")]
    _iat: IgnoredAny,
    /// Audience.
    #[serde(rename = "aud")]
    _aud: IgnoredAny,
    /// Issuer.
    #[serde(rename = "iss")]
    _iss: IgnoredAny,
}

impl Claims {
    /// Get the authenticated user's ID.
    pub(crate) const fn user_id(&self) -> Uuid {
        self.sub
    }
}
