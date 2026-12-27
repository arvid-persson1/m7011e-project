//! Activity tracking and timelines.

use {
    crate::{
        claims::Claims,
        error::Error,
        tasks::{TaskResponse, get_task_group},
        users::UserService,
    },
    auth::Authenticated,
    rocket::{
        State, get,
        http::Status,
        post,
        serde::{Serialize, json::Json, uuid::Uuid},
    },
    rocket_okapi::{JsonSchema, openapi},
    sqlx::{PgPool, query_file, query_file_as, query_file_scalar},
    std::{
        collections::BTreeMap,
        time::{SystemTime, UNIX_EPOCH},
    },
};

/// Maximum number of activities returned by [`latest`].
const LATEST_ACTIVITIES_LIMIT: i64 = 100;

/// Number of seconds in 24 hours.
const SECONDS_PER_DAY: i64 = 86_400;

/// Get the current Unix timestamp in seconds.
///
/// # Errors
///
/// - [`Internal`](Error::Internal) if the system clock precedes the Unix epoch or overflows [`i64`].
fn now() -> Result<i64, Error> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_secs()).ok())
        .ok_or_else(Error::internal)
}

/// Resolve optional `[start, end]` query bounds, defaulting to the last 24 hours.
///
/// # Errors
///
/// - [`BadRequest`](Error::BadRequest) if `start > end`.
/// - [`Internal`](Error::Internal) if reading the system clock fails.
fn resolve_window(start: Option<i64>, end: Option<i64>) -> Result<(i64, i64), Error> {
    let now = now()?;
    let start = start.unwrap_or(now - SECONDS_PER_DAY);
    let end = end.unwrap_or(now);
    if start > end {
        return Err(Error::bad_request("start is after end"));
    }
    Ok((start, end))
}

/// Response type of [`latest`].
#[derive(Serialize, JsonSchema)]
pub(crate) struct LatestActivityResponse {
    /// The user ID.
    user_id: Uuid,
    /// The task being tracked.
    task: TaskResponse,
    /// Activity start timestamp (Unix epoch seconds).
    start: i64,
    /// Activity end timestamp (Unix epoch seconds), if finished.
    end: Option<i64>,
}

/// Get the most recent activities across all groups the user is a member of.
///
/// # Errors
///
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[get("/api/latest")]
pub(crate) async fn latest(
    _user: Authenticated<Claims>,
    users: UserService<'_>,
    pool: &State<PgPool>,
) -> Result<Json<Vec<LatestActivityResponse>>, Error> {
    struct ActivityRow {
        user_id: Uuid,
        id: Uuid,
        name: String,
        color: String,
        emoji: String,
        group_id: Uuid,
        start_time: i64,
        end_time: Option<i64>,
    }

    let group_ids = users.groups().await?;

    let row_to_res = |row: ActivityRow| {
        Ok(LatestActivityResponse {
            user_id: row.user_id,
            task: TaskResponse::new(row.id, row.name, row.color, &row.emoji, row.group_id)?,
            start: row.start_time,
            end: row.end_time,
        })
    };

    query_file_as!(
        ActivityRow,
        "queries/activities/latest.sql",
        &group_ids,
        LATEST_ACTIVITIES_LIMIT,
    )
    .fetch_all(&**pool)
    .await?
    .into_iter()
    .map(row_to_res)
    .collect::<Result<_, _>>()
    .map(Json)
}

/// Activity item returned by timeline endpoints.
#[derive(Serialize, JsonSchema)]
pub(crate) struct TimelineActivityResponse {
    /// The task being tracked.
    task: TaskResponse,
    /// Activity start timestamp (Unix epoch seconds).
    start: i64,
    /// Activity end timestamp (Unix epoch seconds), if finished.
    end: Option<i64>,
}

/// Get the activities of every member of `group_id` overlapping `[start, end]`, grouped by user.
///
/// The window defaults to the last 24 hours.
///
/// # Errors
///
/// - [`BadRequest`](Error::BadRequest) if `start > end`.
/// - [`Forbidden`](Error::Forbidden) if the user isn't a member of the group.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[get("/api/timeline/<group_id>?<start>&<end>")]
pub(crate) async fn group_timeline(
    group_id: Uuid,
    start: Option<i64>,
    end: Option<i64>,
    _user: Authenticated<Claims>,
    users: UserService<'_>,
    pool: &State<PgPool>,
) -> Result<Json<BTreeMap<Uuid, Vec<TimelineActivityResponse>>>, Error> {
    struct ActivityRow {
        user_id: Uuid,
        id: Uuid,
        name: String,
        color: String,
        emoji: String,
        group_id: Uuid,
        start_time: i64,
        end_time: Option<i64>,
    }

    let (start, end) = resolve_window(start, end)?;
    users.ensure_member(group_id).await?;

    let rows = query_file_as!(
        ActivityRow,
        "queries/activities/group_timeline.sql",
        group_id,
        end,
        start,
    )
    .fetch_all(&**pool)
    .await?;

    let mut timelines = BTreeMap::<_, Vec<_>>::new();
    for row in rows {
        timelines
            .entry(row.user_id)
            .or_default()
            .push(TimelineActivityResponse {
                task: TaskResponse::new(row.id, row.name, row.color, &row.emoji, row.group_id)?,
                start: row.start_time,
                end: row.end_time,
            });
    }

    Ok(Json(timelines))
}

/// Get the activities of `user_id` (defaulting to the caller) overlapping `[start, end]`.
///
/// The window defaults to the last 24 hours. When viewing another user, only activities in groups shared with them are
/// included.
///
/// # Errors
///
/// - [`BadRequest`](Error::BadRequest) if `start > end`.
/// - [`Forbidden`](Error::Forbidden) if the caller cannot see `user_id`.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[get("/api/timeline?<user_id>&<start>&<end>")]
pub(crate) async fn user_timeline(
    user_id: Option<Uuid>,
    start: Option<i64>,
    end: Option<i64>,
    caller: Authenticated<Claims>,
    users: UserService<'_>,
    pool: &State<PgPool>,
) -> Result<Json<Vec<TimelineActivityResponse>>, Error> {
    struct ActivityRow {
        id: Uuid,
        name: String,
        color: String,
        emoji: String,
        group_id: Uuid,
        start_time: i64,
        end_time: Option<i64>,
    }

    let (start, end) = resolve_window(start, end)?;

    let caller = caller.claims.user_id();
    let target = user_id.unwrap_or(caller);
    let visible_groups = if target == caller {
        None
    } else {
        users.ensure_can_see(caller, target).await?;
        Some(users.groups().await?)
    };

    let row_to_res = |row: ActivityRow| {
        Ok(TimelineActivityResponse {
            task: TaskResponse::new(row.id, row.name, row.color, &row.emoji, row.group_id)?,
            start: row.start_time,
            end: row.end_time,
        })
    };

    query_file_as!(
        ActivityRow,
        "queries/activities/user_timeline.sql",
        target,
        end,
        start,
        visible_groups.as_deref(),
    )
    .fetch_all(&**pool)
    .await?
    .into_iter()
    .map(row_to_res)
    .collect::<Result<_, _>>()
    .map(Json)
}

/// Response type of [`current`].
#[derive(Serialize, JsonSchema)]
pub(crate) struct CurrentActivityResponse {
    /// The task being tracked.
    task: TaskResponse,
    /// Activity start timestamp (Unix epoch seconds).
    start: i64,
}

/// Get the user's current activity, or `null` if they have none.
///
/// # Errors
///
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[get("/api/current")]
pub(crate) async fn current(
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<Json<Option<CurrentActivityResponse>>, Error> {
    struct ActivityRow {
        id: Uuid,
        name: String,
        color: String,
        emoji: String,
        group_id: Uuid,
        start_time: i64,
    }

    let row_to_res = |row: ActivityRow| {
        Ok(CurrentActivityResponse {
            task: TaskResponse::new(row.id, row.name, row.color, &row.emoji, row.group_id)?,
            start: row.start_time,
        })
    };

    query_file_as!(
        ActivityRow,
        "queries/activities/current.sql",
        user.claims.user_id(),
    )
    .fetch_optional(&**pool)
    .await?
    .map(row_to_res)
    .transpose()
    .map(Json)
}

/// Start tracking `task_id` for the user, stopping their current activity if any.
///
/// # Errors
///
/// - [`NotFound`](Error::NotFound) if the task doesn't exist.
/// - [`Forbidden`](Error::Forbidden) if the user isn't a member of the task's group.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[post("/api/start/<task_id>")]
pub(crate) async fn start_activity(
    task_id: Uuid,
    user: Authenticated<Claims>,
    users: UserService<'_>,
    pool: &State<PgPool>,
) -> Result<Status, Error> {
    let group_id = get_task_group(pool, task_id).await?;
    users.ensure_member(group_id).await?;

    let now = now()?;
    let mut tx = pool.begin().await?;

    let _stopped = query_file!(
        "queries/activities/stop_all.sql",
        user.claims.user_id(),
        now
    )
    .execute(&mut *tx)
    .await?;
    let _started = query_file!(
        "queries/activities/start.sql",
        user.claims.user_id(),
        task_id,
        now
    )
    .execute(&mut *tx)
    .await?;

    tx.commit()
        .await
        .map(|()| Status::NoContent)
        .map_err(Into::into)
}

/// Stop the user's current activity as of `since` (defaulting to now), if any.
///
/// # Errors
///
/// - [`BadRequest`](Error::BadRequest) if `since` is in the future or before the current activity started.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[post("/api/stop?<since>")]
pub(crate) async fn stop_activity(
    since: Option<i64>,
    user: Authenticated<Claims>,
    pool: &State<PgPool>,
) -> Result<Status, Error> {
    struct ActiveRow {
        id: Uuid,
        start_time: i64,
    }

    let now = now()?;
    let end = since.unwrap_or(now);
    if end > now {
        return Err(Error::bad_request("cannot stop in the future"));
    }

    let mut tx = pool.begin().await?;

    let active = query_file_as!(
        ActiveRow,
        "queries/activities/get_active.sql",
        user.claims.user_id()
    )
    .fetch_optional(&mut *tx)
    .await?;

    if let Some(ActiveRow { id, start_time }) = active {
        if end < start_time {
            return Err(Error::bad_request("cannot stop before start"));
        }
        let _stopped = query_file!("queries/activities/stop.sql", id, end)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
    }

    Ok(Status::NoContent)
}

/// Get the number of currently running activities in `group_id`.
///
/// # Errors
///
/// - [`Forbidden`](Error::Forbidden) if the user isn't a member of the group.
/// - [`Internal`](Error::Internal) for possible unspecified reasons.
#[openapi]
#[get("/api/active/<group_id>")]
pub(crate) async fn group_active(
    group_id: Uuid,
    _user: Authenticated<Claims>,
    users: UserService<'_>,
    pool: &State<PgPool>,
) -> Result<Json<i64>, Error> {
    users.ensure_member(group_id).await?;

    query_file_scalar!("queries/activities/count_active.sql", group_id)
        .fetch_one(&**pool)
        .await
        .map(Json)
        .map_err(Into::into)
}
