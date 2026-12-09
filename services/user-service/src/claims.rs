//! The central [`Claims`] type and its methods.

use {
    auth::TokenClaims,
    rocket::serde::{Deserialize, uuid::Uuid},
};

/// Claims of a logged-in user's token.
///
/// The standard claims (`exp`, `iss`, `aud`, `sub`) are required and checked by the [validator](auth::Validator).
#[derive(Debug, Deserialize)]
pub(crate) struct Claims {
    /// Subject—user identity.
    sub: Uuid,
    /// User's preferred username, used to instantiate their account if not present in the database.
    preferred_username: String,
}

impl TokenClaims for Claims {
    /// Only tokens the frontend obtained for a logged-in user.
    const CLIENTS: &'static [&'static str] = &["frontend"];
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
