//! The central [`Claims`] type and its methods.

use rocket::serde::{Deserialize, de::IgnoredAny, uuid::Uuid};

/// User claims from Keycloak.
#[derive(Debug, Deserialize)]
pub(crate) struct Claims {
    /// Subject—user identity.
    sub: Uuid,
    /// Expiration time.
    #[serde(rename = "exp")]
    _exp: IgnoredAny,
    // TODO: Is this needed?
    /// Issued at.
    #[serde(rename = "iat")]
    _iat: IgnoredAny,
    /// Audience.
    #[serde(rename = "aud")]
    _aud: IgnoredAny,
    /// Issuer.
    #[serde(rename = "iss")]
    _iss: IgnoredAny,
    /// User's preferred username, used to instantiate their account if not present in the database.
    preferred_username: String,
}

impl Claims {
    /// Get the authenticated user's ID.
    pub(crate) const fn user_id(&self) -> Uuid {
        self.sub
    }

    /// Get the authenticated user's preferred username.
    pub(crate) fn preferred_username(&self) -> &str {
        &self.preferred_username
    }
}
