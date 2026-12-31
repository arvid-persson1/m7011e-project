//! Operations on tasks.

use {
    crate::{claims::Claims, error::Error, users::UserService},
    auth::Authenticated,
    rocket::{
        State, delete, get,
        http::Status,
        post,
        serde::{Deserialize, Serialize, json::Json, uuid::Uuid},
    },
    rocket_okapi::{JsonSchema, openapi},
    sqlx::{PgPool, query_file, query_file_as, query_file_scalar},
};

/// Maximum allowed length of a task name.
const MAX_TASK_NAME_LENGTH: usize = 64;

/// Length of a hex color string.
const HEX_COLOR_LENGTH: usize = 6;

/// Extract a single `char` emoji from a database text column.
///
/// # Errors
///
/// - [`Internal`](Error::Internal) if `raw` does not contain exactly one character.
fn parse_emoji(raw: &str) -> Result<char, Error> {
    let mut chars = raw.chars();
    match (chars.next(), chars.next()) {
        (Some(emoji), None) => Ok(emoji),
        _ => Err(Error::internal()),
    }
}

/// Get the group owning `task_id`.
///
/// # Errors
///
/// - [`NotFound`](Error::NotFound) if the task doesn't exist.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
pub(crate) async fn get_task_group(pool: &PgPool, task_id: Uuid) -> Result<Uuid, Error> {
    query_file_scalar!("queries/tasks/get_group.sql", task_id)
        .fetch_one(pool)
        .await
        .map_err(Into::into)
}

/// Response type of task endpoints.
#[derive(Serialize, JsonSchema)]
pub(crate) struct TaskResponse {
    /// The task ID.
    id: Uuid,
    /// The task name.
    name: String,
    /// The 6-character hex color of the task.
    color: String,
    /// The single-character emoji of the task.
    emoji: char,
    /// The group ID owning the task.
    group_id: Uuid,
}

impl TaskResponse {
    /// Construct a response from a task's database columns.
    ///
    /// # Errors
    ///
    /// - [`Internal`](Error::Internal) if `emoji` does not contain exactly one character.
    pub(crate) fn new(
        id: Uuid,
        name: String,
        color: String,
        emoji: &str,
        group_id: Uuid,
    ) -> Result<Self, Error> {
        parse_emoji(emoji).map(|emoji| Self { id, name, color, emoji, group_id })
    }
}

/// Get all tasks in all groups the user is a member of.
///
/// # Errors
///
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[get("/api/tasks")]
pub(crate) async fn list_tasks(
    _user: Authenticated<Claims>,
    users: UserService<'_>,
    pool: &State<PgPool>,
) -> Result<Json<Vec<TaskResponse>>, Error> {
    struct TaskRow {
        id: Uuid,
        name: String,
        color: String,
        emoji: String,
        group_id: Uuid,
    }

    let group_ids = users.groups().await?;

    let row_to_res = |TaskRow { id, name, color, emoji, group_id }| {
        TaskResponse::new(id, name, color, &emoji, group_id)
    };

    query_file_as!(TaskRow, "queries/tasks/list.sql", &group_ids)
        .fetch_all(&**pool)
        .await?
        .into_iter()
        .map(row_to_res)
        .collect::<Result<_, _>>()
        .map(Json)
}

/// Request body for [`create_task`].
#[derive(Deserialize, JsonSchema)]
pub(crate) struct TaskCreate {
    /// The task name.
    name: String,
    /// The 6-character hex color.
    color: String,
    /// The single-character emoji of the task.
    emoji: char,
    /// The group ID owning the task.
    group_id: Uuid,
}

/// Create a task in a group.
///
/// # Errors
///
/// - [`BadRequest`](Error::BadRequest) if the trimmed `name` is empty or longer than [`MAX_TASK_NAME_LENGTH`], or if
///   `color` is not 6 hex digits.
/// - [`Forbidden`](Error::Forbidden) if the user isn't an admin of the group.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[post("/api/task", data = "<body>")]
pub(crate) async fn create_task(
    body: Json<TaskCreate>,
    user: Authenticated<Claims>,
    users: UserService<'_>,
    pool: &State<PgPool>,
) -> Result<Json<TaskResponse>, Error> {
    let Json(TaskCreate { name, color, emoji, group_id }) = body;

    let name = name.trim();
    if name.is_empty() || name.len() > MAX_TASK_NAME_LENGTH {
        return Err(Error::bad_request("invalid task name"));
    }

    if color.len() != HEX_COLOR_LENGTH || !color.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Error::bad_request("invalid task color"));
    }
    let color = color.to_ascii_lowercase();

    users.ensure_admin(user.claims.user_id(), group_id).await?;

    let id = query_file_scalar!(
        "queries/tasks/create.sql",
        group_id,
        name,
        color,
        emoji.to_string(),
    )
    .fetch_one(&**pool)
    .await?;

    Ok(Json(TaskResponse {
        id,
        name: name.to_owned(),
        color,
        emoji,
        group_id,
    }))
}

/// Delete `task_id` along with all its activities.
///
/// # Errors
///
/// - [`NotFound`](Error::NotFound) if the task doesn't exist.
/// - [`Forbidden`](Error::Forbidden) if the user isn't an admin of the task's group.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[delete("/api/task/<task_id>")]
pub(crate) async fn delete_task(
    task_id: Uuid,
    user: Authenticated<Claims>,
    users: UserService<'_>,
    pool: &State<PgPool>,
) -> Result<Status, Error> {
    let group_id = get_task_group(pool, task_id).await?;
    users.ensure_admin(user.claims.user_id(), group_id).await?;

    query_file!("queries/tasks/delete.sql", task_id)
        .execute(&**pool)
        .await
        .map(|_| Status::NoContent)
        .map_err(Into::into)
}
