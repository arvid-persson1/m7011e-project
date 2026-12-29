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
    sqlx::{Error as SqlxError, PgPool, query_file, query_file_as, query_file_scalar},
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
    let role = get_role(pool, user.claims.user_id(), group_id).await?;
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
pub(crate) struct InviteResponse {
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
    /// Whether the user is already a member of the group.
    is_member: bool,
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
        InviteResponse {
            group_id,
            group_name,
            group_image_url: has_image
                .then(|| format!("{PUBLIC_BASE_URL}/api/group/{group_id}/image")),
            inviter_username,
            inviter_pfp_url: has_pfp
                .then(|| format!("{PUBLIC_BASE_URL}/api/user/{inviter_id}/pfp")),
            is_member,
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

/// Error code for Postgres `unique_violation`.
const UNIQUE_VIOLATION_ERROR_CODE: &str = "23505";

/// Use `invite_id` to join the group as the active user.
///
/// # Errors
///
/// - [`NotFound`](Error::NotFound) if the invite doesn't exist or has already been used.
/// - [`Conflict`](Error::Conflict) if the user is already a member of the group.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[post("/api/invite/<invite_id>")]
pub(crate) async fn use_invite(
    invite_id: Uuid,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<Status, Error> {
    ensure_user(pool, &user.claims).await?;

    let response = query_file!(
        "queries/invites/consume.sql",
        invite_id,
        user.claims.user_id()
    )
    .execute(&**pool)
    .await;

    match response {
        // User was added to group.
        Ok(res) if res.rows_affected() == 1 => Ok(Status::NoContent),
        // Invite doesn't exist or was already consumed.
        #[expect(clippy::used_underscore_binding, reason = "Debug only.")]
        Ok(_res) => {
            debug_assert_eq!(_res.rows_affected(), 0);
            Err(Error::not_found())
        },
        // User is already a member.
        Err(SqlxError::Database(err))
            if err.code().as_deref() == Some(UNIQUE_VIOLATION_ERROR_CODE) =>
        {
            Err(Error::conflict())
        },
        Err(err) => Err(err.into()),
    }
}
