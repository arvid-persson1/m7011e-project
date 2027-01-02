//! Operations on groups, roles and membership management.

use {
    crate::{
        PUBLIC_BASE_URL,
        claims::Claims,
        error::Error,
        image::{ImageResponse, ensure_group_image_size, extension},
        role::Role,
        users::ensure_user,
    },
    auth::Authenticated,
    rocket::{
        State,
        data::Capped,
        delete, get,
        http::{ContentType, Status},
        patch, post, put,
        serde::{Deserialize, Serialize, json::Json, uuid::Uuid},
    },
    rocket_okapi::{JsonSchema, openapi},
    sqlx::{PgPool, query_file, query_file_as, query_file_scalar},
};

/// Ensure that `user_id` is a member of `group_id`.
///
/// # Errors
///
/// - [`Forbidden`](Error::Forbidden) if they aren't a member.
/// - [`Internal`](Error::Internal) if database operations fail.
async fn ensure_member(pool: &PgPool, user_id: Uuid, group_id: Uuid) -> Result<(), Error> {
    query_file_scalar!("queries/membership/is_member.sql", group_id, user_id)
        .fetch_one(pool)
        .await?
        .ok_or_else(Error::forbidden)
}

/// Get the role of `user_id` in `group_id`.
///
/// # Errors
///
/// - [`NotFound`](Error::NotFound) if either doesn't exist or the user is not a member of the group.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
pub(crate) async fn get_role(pool: &PgPool, user_id: Uuid, group_id: Uuid) -> Result<Role, Error> {
    query_file_scalar!("queries/membership/get_role.sql", group_id, user_id)
        .fetch_one(pool)
        .await
        .map_err(Into::into)
}

/// Get whether `user_id` is the owner of `group_id`.
///
/// # Errors
///
/// - [`NotFound`](Error::NotFound) if the group doesn't exist.
/// - [`Internal`](Error::Internal) if database operations fail.
async fn is_owner(pool: &PgPool, user_id: Uuid, group_id: Uuid) -> Result<bool, Error> {
    query_file_scalar!("queries/membership/is_owner.sql", group_id, user_id)
        .fetch_one(pool)
        .await
        .map(Option::unwrap_or_default)
        .map_err(Into::into)
}

/// Get whether `user_id` is the owner of `group_id`, and their role in it.
///
/// Comparing these pairs gives the full hierarchy, where the owner is above all others.
///
/// # Errors
///
/// - [`NotFound`](Error::NotFound) if either doesn't exist or the user is not a member of the group.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
async fn get_rank(pool: &PgPool, user_id: Uuid, group_id: Uuid) -> Result<(bool, Role), Error> {
    Ok((
        is_owner(pool, user_id, group_id).await?,
        get_role(pool, user_id, group_id).await?,
    ))
}

/// Response type of [`get_group`].
#[derive(Serialize, JsonSchema)]
pub(crate) struct GroupResponse {
    /// The group's name.
    name: String,
    /// URL to the group's image, if any.
    image_url: Option<String>,
}

/// Get information about `group_id`.
///
/// # Errors
///
/// - [`Forbidden`](Error::Forbidden) if the user isn't a member.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[get("/api/group/<group_id>")]
pub(crate) async fn get_group(
    group_id: Uuid,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<Json<GroupResponse>, Error> {
    struct GroupRow {
        name: String,
        has_image: bool,
    }

    ensure_user(pool, &user.claims).await?;
    ensure_member(pool, user.claims.user_id(), group_id).await?;

    let row_to_res = |GroupRow { name, has_image }| GroupResponse {
        name,
        image_url: has_image.then(|| format!("{PUBLIC_BASE_URL}/api/group/{group_id}/image")),
    };

    query_file_as!(GroupRow, "queries/groups/get_overview.sql", group_id)
        .fetch_one(&**pool)
        .await
        .map(|row| Json(row_to_res(row)))
        .map_err(Into::into)
}

/// Get the image for `group_id`.
///
/// # Errors
///
/// - [`Forbidden`](Error::Forbidden) if the user isn't a member.
/// - [`NotFound`](Error::NotFound) if the group has no image.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[get("/api/group/<group_id>/image")]
pub(crate) async fn get_group_image(
    group_id: Uuid,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<ImageResponse, Error> {
    struct ImageRow {
        image: Option<Vec<u8>>,
        image_ext: Option<String>,
    }

    ensure_user(pool, &user.claims).await?;
    ensure_member(pool, user.claims.user_id(), group_id).await?;

    let row = query_file_as!(ImageRow, "queries/groups/get_image.sql", group_id)
        .fetch_one(&**pool)
        .await?;

    match row {
        ImageRow { image: Some(bytes), image_ext: Some(ext) }
            if let Some(content_type) = ContentType::from_extension(&ext) =>
        {
            ImageResponse::new(bytes, content_type)
        },
        ImageRow { image: None, image_ext: None } => Err(Error::not_found()),
        ImageRow { .. } => Err(Error::internal()),
    }
}

/// Response type of [`get_members`].
#[derive(Serialize, JsonSchema)]
pub(crate) struct MemberResponse {
    /// The ID of the user.
    user_id: Uuid,
    /// The username.
    username: String,
    /// URL to the user's profile picture, if any.
    pfp_url: Option<String>,
    /// The user's role in the group.
    role: Role,
}

/// Get the members of `group_id`.
///
/// # Errors
///
/// - [`Forbidden`](Error::Forbidden) if the user isn't a member.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[get("/api/group/<group_id>/members")]
pub(crate) async fn get_members(
    group_id: Uuid,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<Json<Vec<MemberResponse>>, Error> {
    struct MemberRow {
        id: Uuid,
        username: String,
        has_pfp: bool,
        role: Role,
    }

    ensure_user(pool, &user.claims).await?;
    ensure_member(pool, user.claims.user_id(), group_id).await?;

    let row_to_res = |MemberRow { id, username, has_pfp, role }| MemberResponse {
        user_id: id,
        username,
        pfp_url: has_pfp.then(|| format!("{PUBLIC_BASE_URL}/api/user/{id}/pfp")),
        role,
    };

    query_file_as!(MemberRow, "queries/membership/get_members.sql", group_id)
        .fetch_all(&**pool)
        .await
        .map(|rows| Json(rows.into_iter().map(row_to_res).collect()))
        .map_err(Into::into)
}

/// Response type of [`get_user_groups`].
#[derive(Serialize, JsonSchema)]
pub(crate) struct UserGroupResponse {
    /// The ID of thr group.
    id: Uuid,
    /// The name of the group.
    name: String,
    /// URL to the group's image, if any.
    image_url: Option<String>,
}

/// Get all groups the user is a member of.
///
/// # Errors
///
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[get("/api/groups")]
pub(crate) async fn get_user_groups(
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<Json<Vec<UserGroupResponse>>, Error> {
    struct GroupRow {
        id: Uuid,
        name: String,
        has_image: bool,
    }

    ensure_user(pool, &user.claims).await?;

    let row_to_res = |GroupRow { id, name, has_image }| UserGroupResponse {
        id,
        name,
        image_url: has_image.then(|| format!("{PUBLIC_BASE_URL}/api/group/{id}/image")),
    };

    query_file_as!(
        GroupRow,
        "queries/membership/get_user_groups.sql",
        user.claims.user_id()
    )
    .fetch_all(&**pool)
    .await
    .map(|rows| Json(rows.into_iter().map(row_to_res).collect()))
    .map_err(Into::into)
}

/// Maximum allowed length of a group name.
const MAX_GROUP_NAME_LENGTH: usize = 64;

/// Trim and validate the name of a group.
///
/// # Errors
///
/// - [`BadRequest`](Error::BadRequest) if the trimmed `name` is empty or longer than [`MAX_GROUP_NAME_LENGTH`].
fn validate_name(name: &str) -> Result<&str, Error> {
    let name = name.trim();
    if name.is_empty() || name.len() > MAX_GROUP_NAME_LENGTH {
        Err(Error::bad_request("invalid group name"))
    } else {
        Ok(name)
    }
}

/// Create a group named `name`.
///
/// # Errors
///
/// - [`BadRequest`](Error::BadRequest) if the trimmed `name` is empty or longer than [`MAX_GROUP_NAME_LENGTH`].
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[post("/api/group", data = "<name>")]
pub(crate) async fn create_group(
    name: String,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<Json<Uuid>, Error> {
    ensure_user(pool, &user.claims).await?;

    let name = validate_name(&name)?;

    query_file_scalar!("queries/groups/create.sql", name, user.claims.user_id())
        .fetch_one(&**pool)
        .await
        .map(Json)
        .map_err(Into::into)
}

/// Request body for [`update_group`].
#[derive(Deserialize, JsonSchema)]
pub(crate) struct GroupUpdate {
    /// The new name of the group if it is to be updated.
    name: Option<String>,
}

/// Update information for `group_id`.
///
/// # Errors
///
/// - [`NotFound`](Error::NotFound) if the group doesn't exist or the user isn't a member.
/// - [`Forbidden`](Error::Forbidden) if the user's role cannot change group information.
/// - [`BadRequest`](Error::BadRequest) if the trimmed `name` is empty or longer than [`MAX_GROUP_NAME_LENGTH`].
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[patch("/api/group/<group_id>", data = "<body>")]
pub(crate) async fn update_group(
    group_id: Uuid,
    body: Json<GroupUpdate>,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<Status, Error> {
    ensure_user(pool, &user.claims).await?;

    let role = get_role(pool, user.claims.user_id(), group_id).await?;
    if !role.can_change_group_info() {
        return Err(Error::forbidden());
    }

    let Json(GroupUpdate { name }) = body;
    let name = name.as_deref().map(validate_name).transpose()?;

    query_file!("queries/groups/update.sql", group_id, name)
        .execute(&**pool)
        .await
        .map(|_| Status::NoContent)
        .map_err(Into::into)
}

/// Set the image for `group_id`.
///
/// # Errors
///
/// - [`NotFound`](Error::NotFound) if the group doesn't exist or the user isn't a member.
/// - [`Forbidden`](Error::Forbidden) if the user's role cannot change group information.
/// - [`BadRequest`](Error::BadRequest) if the image or content type is rejected.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[put("/api/group/<group_id>/pfp", data = "<body>")]
pub(crate) async fn set_group_image(
    group_id: Uuid,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
    body: Capped<&[u8]>,
    content_type: &ContentType,
) -> Result<Status, Error> {
    ensure_user(pool, &user.claims).await?;
    ensure_group_image_size(body.len())?;

    let role = get_role(pool, user.claims.user_id(), group_id).await?;
    if !role.can_change_group_info() {
        return Err(Error::forbidden());
    }

    let extension = extension(content_type)?;

    query_file!(
        "queries/groups/set_group_image.sql",
        group_id,
        *body,
        extension,
    )
    .execute(&**pool)
    .await
    .map(|_| Status::NoContent)
    .map_err(Into::into)
}

/// Delete `group_id`.
///
/// # Errors
///
/// - [`NotFound`](Error::NotFound) if the group doesn't exist.
/// - [`Forbidden`](Error::Forbidden) if the user isn't the owner.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[delete("/api/group/<group_id>")]
pub(crate) async fn delete_group(
    group_id: Uuid,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<Status, Error> {
    ensure_user(pool, &user.claims).await?;
    if !is_owner(pool, user.claims.user_id(), group_id).await? {
        return Err(Error::forbidden());
    }

    query_file!("queries/groups/delete.sql", group_id)
        .execute(&**pool)
        .await
        .map(|_| Status::NoContent)
        .map_err(Into::into)
}

/// Request body for [`update_member`].
#[derive(Deserialize, JsonSchema)]
pub(crate) struct MemberUpdate {
    /// The new role if it is to be updated.
    role: Option<Role>,
}

/// Update a member in `group_id`.
///
/// Both the target's current role and the requested one must be lower than the user's, so only the owner can add and
/// remove admins.
///
/// # Errors
///
/// - [`NotFound`](Error::NotFound) if the group doesn't exist or either isn't a member.
/// - [`Forbidden`](Error::Forbidden) if the target's current role or the requested one is greater than or equal to the
///   user's, or if the user's role can't assign roles.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[patch("/api/group/<group_id>/members/<user_id>", data = "<body>")]
pub(crate) async fn update_member(
    group_id: Uuid,
    user_id: Uuid,
    body: Json<MemberUpdate>,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<Status, Error> {
    ensure_user(pool, &user.claims).await?;

    let Json(MemberUpdate { role }) = body;

    let rank = get_rank(pool, user.claims.user_id(), group_id).await?;
    if !rank.1.can_assign_roles()
        || rank <= get_rank(pool, user_id, group_id).await?
        || role
            .as_ref()
            .is_some_and(|role| (rank.0, &rank.1) <= (false, role))
    {
        return Err(Error::forbidden());
    }

    query_file!(
        "queries/membership/update.sql",
        group_id,
        user_id,
        role as _,
    )
    .execute(&**pool)
    .await
    .map(|_| Status::NoContent)
    .map_err(Into::into)
}

/// Remove `user_id` from `group_id`.
///
/// A user may remove themselves unless they are the owner. Removing another member requires kick permission and a
/// strictly higher role than them.
///
/// # Errors
///
/// - [`NotFound`](Error::NotFound) if the caller isn't a member, the group doesn't exist, or the target isn't a member
///   when the caller's role permits kicking.
/// - [`Forbidden`](Error::Forbidden) if the owner is removing themselves, or if removing another member and the caller
///   lacks kick permission or has a role less than or equal to the target's role.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[delete("/api/group/<group_id>/members/<user_id>")]
pub(crate) async fn remove_member(
    group_id: Uuid,
    user_id: Uuid,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<Status, Error> {
    ensure_user(pool, &user.claims).await?;

    let rank = get_rank(pool, user.claims.user_id(), group_id).await?;
    let allowed = if user_id == user.claims.user_id() {
        !rank.0
    } else {
        rank.1.can_kick() && rank > get_rank(pool, user_id, group_id).await?
    };
    if !allowed {
        return Err(Error::forbidden());
    }

    query_file!("queries/membership/remove.sql", group_id, user_id)
        .execute(&**pool)
        .await
        .map(|_| Status::NoContent)
        .map_err(Into::into)
}
