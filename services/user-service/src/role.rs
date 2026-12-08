//! [`Role`] and its methods.

use {
    rocket::serde::{Deserialize, Serialize},
    rocket_okapi::JsonSchema,
    sqlx::Type as SqlxType,
};

/// A user's role in a group.
///
/// This type does not encode their possible status as the group's owner.
#[derive(PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, SqlxType, JsonSchema)]
#[sqlx(type_name = "group_role", rename_all = "snake_case")]
pub(crate) enum Role {
    /// A regular member—the lowest role.
    Member,
    /// An administrator—the highest role.
    Admin,
}

impl Role {
    /// Get whether the role can modify group information such as its name.
    ///
    /// Permission to delete a group is separate, reserved only for the owner.
    pub(crate) fn can_change_group_info(&self) -> bool {
        self >= &Self::Admin
    }

    /// Get whether the role can kick members from the group.
    ///
    /// It is implied that users can only kick those of roles lower than their own.
    pub(crate) fn can_kick(&self) -> bool {
        self >= &Self::Admin
    }

    /// Get whether the role can create invite links.
    pub(crate) fn can_invite(&self) -> bool {
        self >= &Self::Admin
    }

    /// Get whether the role can assign and remove roles from other members.
    ///
    /// It is implied that users can only affect roles lower than their own.
    pub(crate) fn can_assign_roles(&self) -> bool {
        self >= &Self::Admin
    }
}
