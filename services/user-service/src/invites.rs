//! Invite operations.

use {
    crate::{PUBLIC_BASE_URL, claims::Claims, error::Error, groups::get_role, users::ensure_user},
    auth::Authenticated,
    rocket::{
        State, get,
        http::Status,
        post,
        serde::{Serialize, json::Json, uuid::Uuid},
    },
    rocket_okapi::{JsonSchema, openapi},
    sqlx::{PgPool, query_file, query_file_as, query_file_scalar},
};

/// Create an invite for `group_id`.
///
/// # Errors
///
/// - [`NotFound`](Error::NotFound) if the group doesn't exist or the user isn't a member.
/// - [`Forbidden`](Error::Forbidden) if the user's role cannot invite.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[post("/api/group/<group_id>/invite")]
pub(crate) async fn create_invite(
    group_id: Uuid,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<Json<Uuid>, Error> {
    ensure_user(pool, &user.claims).await?;
    let role = get_role(pool, group_id, user.claims.user_id()).await?;
    if !role.can_invite() {
        return Err(Error::forbidden());
    }

    query_file_scalar!(
        "queries/invites/create.sql",
        group_id,
        user.claims.user_id()
    )
    .fetch_one(&**pool)
    .await
    .map(Json)
    .map_err(Into::into)
}

/// Response type of [`describe_invite`].
#[derive(Serialize, JsonSchema)]
pub(crate) enum InviteResponse {
    /// A preview of the group.
    Description {
        /// ID of the group.
        group_id: Uuid,
        /// The name of the group.
        group_name: String,
        /// URL to the group's image, if any.
        group_image_url: Option<String>,
        /// The inviter's username.
        inviter_username: String,
        /// URL to the inviter's profile picture, if any.
        inviter_pfp_url: Option<String>,
    },
    /// The user is already a member of the group. This should result in a redirect.
    AlreadyMember,
}

/// Describe `invite_id`.
///
/// # Errors
///
/// - [`NotFound`](Error::NotFound) if the invite doesn't exist.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[get("/api/invite/<invite_id>")]
pub(crate) async fn describe_invite(
    invite_id: Uuid,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<Json<InviteResponse>, Error> {
    struct InviteRow {
        group_id: Uuid,
        group_name: String,
        has_image: bool,
        inviter_id: Uuid,
        inviter_username: String,
        has_pfp: bool,
        is_member: bool,
    }

    ensure_user(pool, &user.claims).await?;

    let row_to_res = |InviteRow {
                          group_id,
                          group_name,
                          has_image,
                          inviter_id,
                          inviter_username,
                          has_pfp,
                          is_member,
                      }| {
        if is_member {
            InviteResponse::AlreadyMember
        } else {
            InviteResponse::Description {
                group_id,
                group_name,
                group_image_url: has_image
                    .then(|| format!("{PUBLIC_BASE_URL}/api/group/{group_id}/image")),
                inviter_username,
                inviter_pfp_url: has_pfp
                    .then(|| format!("{PUBLIC_BASE_URL}/api/user/{inviter_id}/pfp")),
            }
        }
    };

    query_file_as!(
        InviteRow,
        "queries/invites/describe.sql",
        invite_id,
        user.claims.user_id()
    )
    .fetch_one(&**pool)
    .await
    .map(|row| Json(row_to_res(row)))
    .map_err(Into::into)
}

/// Use `invite_id`.
///
/// # Errors
///
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[post("/api/invite/<invite_id>")]
pub(crate) async fn use_invite(
    invite_id: Uuid,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<Status, Error> {
    ensure_user(pool, &user.claims).await?;
    query_file!(
        "queries/invites/consume.sql",
        invite_id,
        user.claims.user_id()
    )
    .execute(&**pool)
    .await
    .map(|_| Status::NoContent)
    .map_err(Into::into)
}
