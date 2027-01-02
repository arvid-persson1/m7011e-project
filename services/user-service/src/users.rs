//! Operations on user accounts.

use {
    crate::{
        PUBLIC_BASE_URL,
        claims::Claims,
        error::Error,
        image::{ImageResponse, ensure_pfp_size, extension},
    },
    auth::Authenticated,
    rocket::{
        State,
        data::Capped,
        get,
        http::{ContentType, Status},
        put,
        serde::{Serialize, json::Json, uuid::Uuid},
    },
    rocket_okapi::{JsonSchema, openapi},
    sqlx::{PgPool, query_file, query_file_as, query_file_scalar},
};

/// Ensure the user has an entry associated with the registered Keycloak account.
///
/// # Errors
///
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
pub(crate) async fn ensure_user(pool: &PgPool, claims: &Claims) -> Result<(), Error> {
    query_file!(
        "queries/users/instantiate.sql",
        claims.user_id(),
        claims.preferred_username(),
    )
    .execute(pool)
    .await
    .map(|_| ())
    .map_err(Into::into)
}

/// Ensure `viewer` can see `target`.
///
/// Users can of course see themselves, or else any user they share a group with.
///
/// # Errors
///
/// - [`Forbidden`](Error::Forbidden) if they are different and do not share a group.
/// - [`Internal`](Error::Internal) if the shared-group check fails.
async fn ensure_can_see(pool: &PgPool, viewer: Uuid, target: Uuid) -> Result<(), Error> {
    if viewer == target {
        Ok(())
    } else {
        query_file_scalar!("queries/membership/shares_group.sql", viewer, target)
            .fetch_one(pool)
            .await?
            .ok_or_else(Error::forbidden)
    }
}

/// Ensure `user` and `target` are the same.
///
/// # Errors
///
/// - [`Forbidden`](Error::Forbidden) if they differ.
fn ensure_self(user: Uuid, target: Uuid) -> Result<(), Error> {
    (user == target).ok_or_else(Error::forbidden)
}

/// Response type of [`get_user`].
#[derive(Serialize, JsonSchema)]
pub(crate) struct UserResponse {
    /// The username.
    username: String,
    /// URL to the user's profile picture, if any.
    pfp_url: Option<String>,
}

/// Get information about `user_id`.
///
/// # Errors
///
/// - [`Forbidden`](Error::Forbidden) if the user cannot see `user_id`.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[get("/api/user/<user_id>")]
pub(crate) async fn get_user(
    user_id: Uuid,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<Json<UserResponse>, Error> {
    struct UserRow {
        username: String,
        has_pfp: bool,
    }

    ensure_user(pool, &user.claims).await?;
    ensure_can_see(pool, user.claims.user_id(), user_id).await?;

    let row_to_res = |UserRow { username, has_pfp }| UserResponse {
        username,
        pfp_url: has_pfp.then(|| format!("{PUBLIC_BASE_URL}/api/user/{user_id}/pfp")),
    };

    query_file_as!(UserRow, "queries/users/get_overview.sql", user_id)
        .fetch_one(&**pool)
        .await
        .map(|row| Json(row_to_res(row)))
        .map_err(Into::into)
}

/// Get the profile picture for `user_id`.
///
/// # Errors
///
/// - [`Forbidden`](Error::Forbidden) if the user cannot see `user_id`.
/// - [`NotFound`](Error::NotFound) if the user has no profile picture.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[get("/api/user/<user_id>/pfp")]
pub(crate) async fn get_user_pfp(
    user_id: Uuid,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<ImageResponse, Error> {
    struct PfpRow {
        pfp: Option<Vec<u8>>,
        pfp_ext: Option<String>,
    }

    ensure_user(pool, &user.claims).await?;
    ensure_can_see(pool, user.claims.user_id(), user_id).await?;

    let row = query_file_as!(PfpRow, "queries/users/get_pfp.sql", user_id)
        .fetch_one(&**pool)
        .await?;

    match row {
        PfpRow { pfp: Some(bytes), pfp_ext: Some(ext) }
            if let Some(content_type) = ContentType::from_extension(&ext) =>
        {
            ImageResponse::new(bytes, content_type)
        },
        PfpRow { pfp: None, pfp_ext: None } => Err(Error::not_found()),
        PfpRow { .. } => Err(Error::internal()),
    }
}

/// Set the profile picture for `user_id`.
///
/// # Errors
///
/// - [`Forbidden`](Error::Forbidden) if `user_id` is not the user.
/// - [`BadRequest`](Error::BadRequest) if the image or content type is rejected.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[put("/api/user/<user_id>/pfp", data = "<body>")]
pub(crate) async fn set_user_pfp(
    user_id: Uuid,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
    body: Capped<&[u8]>,
    content_type: &ContentType,
) -> Result<Status, Error> {
    ensure_user(pool, &user.claims).await?;
    ensure_self(user.claims.user_id(), user_id)?;
    ensure_pfp_size(body.len())?;

    let extension = extension(content_type)?;

    query_file!("queries/users/set_pfp.sql", user_id, *body, extension)
        .execute(&**pool)
        .await
        .map(|_| Status::NoContent)
        .map_err(Into::into)
}
