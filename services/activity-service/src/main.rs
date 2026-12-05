//! Service managing activity tracking, tasks, and timelines.

#![cfg_attr(
    test,
    allow(
        clippy::missing_panics_doc,
        reason = "Test mode marks `rocket` as publicly reachable (thus eligible for this lint), and the macro expansion prevents allowing it for only that item."
    )
)]

use {
    rocket::{
        Request, State, async_trait, build, delete, get,
        http::Status,
        launch, post,
        request::{FromRequest, Outcome},
        routes,
        serde::{Deserialize, Serialize, json::Json, uuid::Uuid},
    },
    sqlx::{FromRow, PgPool, query, query_as, query_scalar},
    std::{
        collections::BTreeMap,
        env::var as env_var,
        time::{SystemTime, UNIX_EPOCH},
    },
};

/// Server-side limit for `GET /api/latest`.
const LATEST_ACTIVITIES_LIMIT: i64 = 100;

/// Number of seconds in 24 hours.
const SECONDS_PER_DAY: i64 = 86_400;

/// Expected length of a hex color string without `#`.
const HEX_COLOR_LEN: usize = 6;

/// Request header carrying the caller's UUID until authentication is wired up.
const USER_ID_HEADER: &str = "X-User-Id";

/// Caller identity extracted from the request header.
#[derive(Clone, Copy)]
struct CallerUser {
    /// The caller's user ID.
    id: Uuid,
}

#[async_trait]
impl<'r> FromRequest<'r> for CallerUser {
    type Error = ();

    async fn from_request(request: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        // TODO: Replace header lookup with verified Keycloak identity.
        let Some(raw_id) = request.headers().get_one(USER_ID_HEADER) else {
            return Outcome::Error((Status::Unauthorized, ()));
        };
        let Ok(id) = raw_id.trim().parse::<Uuid>() else {
            return Outcome::Error((Status::BadRequest, ()));
        };

        Outcome::Success(Self { id })
    }
}

/// Health check.
#[derive(Serialize)]
struct Health {
    /// The status.
    status: &'static str,
}

/// Database row returned when querying tasks.
#[derive(FromRow)]
struct TaskRow {
    /// The task ID.
    id: Uuid,
    /// The task name.
    name: String,
    /// The 6-character hex color of the task.
    color: String,
    /// The single-character emoji of the task.
    emoji: String,
    /// The group ID owning the task.
    group_id: Uuid,
}

/// Task representation returned by task endpoints.
#[derive(Serialize)]
struct Task {
    /// The task ID.
    id: Uuid,
    /// The task name.
    name: String,
    /// The 6-character hex color of the task.
    color: String,
    /// The single-character emoji of the task.
    emoji: char,
    /// The group ID owning the task.
    group: Uuid,
}

/// Request payload for `POST /api/task`.
#[derive(Deserialize)]
struct CreateTask {
    /// The task name.
    name: String,
    /// The 6-character hex color (optional `#` prefix accepted).
    color: String,
    /// The single-character emoji of the task.
    emoji: char,
    /// The group ID owning the task.
    group: Uuid,
}

/// Database row returned when querying latest activities.
#[derive(FromRow)]
#[allow(
    clippy::struct_field_names,
    reason = "Matches column names for API specification."
)]
struct LatestActivityRow {
    /// The user ID.
    user_id: Uuid,
    /// The group ID owning the task.
    task_group: Uuid,
    /// The task name.
    task_name: String,
    /// The 6-character hex color of the task.
    task_color: String,
    /// The single-character emoji of the task.
    task_emoji: String,
    /// Activity start timestamp (Unix epoch seconds).
    start_time: i64,
    /// Activity end timestamp (Unix epoch seconds), if finished.
    end_time: Option<i64>,
}

/// Activity item returned by `GET /api/latest`.
#[derive(Serialize)]
#[allow(
    clippy::struct_field_names,
    reason = "Field names are defined by the API specification."
)]
struct LatestActivity {
    /// The user ID.
    user: Uuid,
    /// The group ID owning the task.
    task_group: Uuid,
    /// The task name.
    task_name: String,
    /// The 6-character hex color of the task.
    task_color: String,
    /// The single-character emoji of the task.
    task_emoji: char,
    /// Activity start timestamp (Unix epoch seconds).
    start: i64,
    /// Activity end timestamp (Unix epoch seconds), if finished.
    end: Option<i64>,
}

/// Database row returned when querying a group timeline.
#[derive(FromRow)]
#[allow(
    clippy::struct_field_names,
    reason = "Matches column names for API specification."
)]
struct GroupTimelineRow {
    /// The user ID.
    user_id: Uuid,
    /// The task name.
    task_name: String,
    /// The 6-character hex color of the task.
    task_color: String,
    /// The single-character emoji of the task.
    task_emoji: String,
    /// Activity start timestamp (Unix epoch seconds).
    start_time: i64,
    /// Activity end timestamp (Unix epoch seconds), if finished.
    end_time: Option<i64>,
}

/// Database row returned when querying a user timeline.
#[derive(FromRow)]
#[allow(
    clippy::struct_field_names,
    reason = "Matches column names for API specification."
)]
struct UserTimelineRow {
    /// The task name.
    task_name: String,
    /// The 6-character hex color of the task.
    task_color: String,
    /// The single-character emoji of the task.
    task_emoji: String,
    /// Activity start timestamp (Unix epoch seconds).
    start_time: i64,
    /// Activity end timestamp (Unix epoch seconds), if finished.
    end_time: Option<i64>,
}

/// Activity item returned by timeline endpoints.
#[derive(Serialize)]
#[allow(
    clippy::struct_field_names,
    reason = "Field names are defined by the API specification."
)]
struct TimelineActivity {
    /// The task name.
    task_name: String,
    /// The 6-character hex color of the task.
    task_color: String,
    /// The single-character emoji of the task.
    task_emoji: char,
    /// Activity start timestamp (Unix epoch seconds).
    start: i64,
    /// Activity end timestamp (Unix epoch seconds), if finished.
    end: Option<i64>,
}

/// Currently running activity row for a user.
#[derive(FromRow)]
struct ActiveActivityRow {
    /// Activity ID.
    id: Uuid,
    /// Activity start timestamp (Unix epoch seconds).
    start_time: i64,
}

/// Get health status.
#[get("/health")]
const fn health() -> Json<Health> {
    Json(Health { status: "ok" })
}

/// Get all tasks belonging to the specified `groups`.
///
/// Supports both repeated (`?groups=id1&groups=id2`) and comma-separated (`?groups=id1,id2`)
/// query parameters; returns an empty list if no groups are supplied.
///
/// # Errors
///
/// - [`Status::BadRequest`] if any group ID is not a valid UUID.
/// - [`Status::InternalServerError`] if database access or row decoding fails.
#[get("/tasks?<groups>")]
async fn list_tasks(db: &State<PgPool>, groups: Vec<String>) -> Result<Json<Vec<Task>>, Status> {
    let mut group_ids = Vec::new();
    for entry in groups {
        for raw in entry.split(',').filter(|part| !part.trim().is_empty()) {
            let group_id = raw.trim().parse::<Uuid>().map_err(|_| Status::BadRequest)?;
            group_ids.push(group_id);
        }
    }

    if group_ids.is_empty() {
        return Ok(Json(Vec::new()));
    }

    let rows: Vec<TaskRow> = query_as(
        "SELECT id, name, color, emoji, group_id \
        FROM tasks \
        WHERE group_id = ANY($1) \
        ORDER BY name ASC, id ASC",
    )
    .bind(&group_ids)
    .fetch_all(&**db)
    .await
    .map_err(|_| Status::InternalServerError)?;

    let mut tasks = Vec::with_capacity(rows.len());
    for row in rows {
        let emoji = parse_emoji(&row.emoji)?;
        tasks.push(Task {
            id: row.id,
            name: row.name,
            color: row.color,
            emoji,
            group: row.group_id,
        });
    }

    Ok(Json(tasks))
}

/// Create a new task.
///
/// # Errors
///
/// - [`Status::BadRequest`] if `name` is blank or `color` is not 6 hex digits.
/// - [`Status::InternalServerError`] if database insertion fails.
#[post("/task", data = "<payload>")]
async fn create_task(db: &State<PgPool>, payload: Json<CreateTask>) -> Result<Json<Task>, Status> {
    let CreateTask { name, color, emoji, group } = payload.into_inner();

    let trimmed_name = name.trim();
    if trimmed_name.is_empty() {
        return Err(Status::BadRequest);
    }

    let hex_color = color.strip_prefix('#').unwrap_or(&color);
    if hex_color.len() != HEX_COLOR_LEN || !hex_color.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Status::BadRequest);
    }

    let normalized_name = trimmed_name.to_owned();
    let normalized_color = hex_color.to_ascii_lowercase();
    let mut emoji_buf = [0_u8; 4];
    let emoji_str = emoji.encode_utf8(&mut emoji_buf);

    let id: Uuid = query_scalar(
        "INSERT INTO tasks (group_id, name, color, emoji) \
        VALUES ($1, $2, $3, $4) \
        RETURNING id",
    )
    .bind(group)
    .bind(&normalized_name)
    .bind(&normalized_color)
    .bind(&*emoji_str)
    .fetch_one(&**db)
    .await
    .map_err(|_| Status::InternalServerError)?;

    Ok(Json(Task {
        id,
        name: normalized_name,
        color: normalized_color,
        emoji,
        group,
    }))
}

/// Delete a task by ID.
///
/// # Errors
///
/// - [`Status::NotFound`] if no task with `task_id` exists.
/// - [`Status::InternalServerError`] if database deletion fails.
#[delete("/task/<task_id>")]
async fn delete_task(db: &State<PgPool>, task_id: Uuid) -> Result<(), Status> {
    let result = query("DELETE FROM tasks WHERE id = $1")
        .bind(task_id)
        .execute(&**db)
        .await
        .map_err(|_| Status::InternalServerError)?;

    if result.rows_affected() == 0 {
        return Err(Status::NotFound);
    }

    Ok(())
}

/// Get the most recent activities across all groups and users.
///
/// # Errors
///
/// Fails with [`Status::InternalServerError`] if database access or row decoding fails.
#[get("/latest")]
async fn latest(db: &State<PgPool>) -> Result<Json<Vec<LatestActivity>>, Status> {
    let rows: Vec<LatestActivityRow> = query_as(
        "SELECT \
            a.user_id, \
            t.group_id AS task_group, \
            t.name AS task_name, \
            t.color AS task_color, \
            t.emoji AS task_emoji, \
            a.start_time, \
            a.end_time \
        FROM activities a \
        INNER JOIN tasks t ON t.id = a.task_id \
        ORDER BY a.start_time DESC \
        LIMIT $1",
    )
    .bind(LATEST_ACTIVITIES_LIMIT)
    .fetch_all(&**db)
    .await
    .map_err(|_| Status::InternalServerError)?;

    let mut activities = Vec::with_capacity(rows.len());
    for row in rows {
        let task_emoji = parse_emoji(&row.task_emoji)?;
        activities.push(LatestActivity {
            user: row.user_id,
            task_group: row.task_group,
            task_name: row.task_name,
            task_color: row.task_color,
            task_emoji,
            start: row.start_time,
            end: row.end_time,
        });
    }

    Ok(Json(activities))
}

/// Get timeline activities per user for a group over `[start, end]`.
///
/// # Errors
///
/// - [`Status::BadRequest`] if `start > end`.
/// - [`Status::InternalServerError`] if clock or database access fails.
#[get("/timeline/<group_id>?<start>&<end>")]
async fn group_timeline(
    db: &State<PgPool>,
    group_id: Uuid,
    start: Option<i64>,
    end: Option<i64>,
) -> Result<Json<BTreeMap<Uuid, Vec<TimelineActivity>>>, Status> {
    let (start_ts, end_ts) = resolve_window(start, end)?;

    let rows: Vec<GroupTimelineRow> = query_as(
        "SELECT \
            a.user_id, \
            t.name AS task_name, \
            t.color AS task_color, \
            t.emoji AS task_emoji, \
            a.start_time, \
            a.end_time \
        FROM activities a \
        INNER JOIN tasks t ON t.id = a.task_id \
        WHERE t.group_id = $1 \
            AND a.start_time <= $2 \
            AND (a.end_time IS NULL OR a.end_time >= $3) \
        ORDER BY a.start_time ASC",
    )
    .bind(group_id)
    .bind(end_ts)
    .bind(start_ts)
    .fetch_all(&**db)
    .await
    .map_err(|_| Status::InternalServerError)?;

    let mut timelines: BTreeMap<Uuid, Vec<TimelineActivity>> = BTreeMap::new();
    for row in rows {
        let task_emoji = parse_emoji(&row.task_emoji)?;
        timelines
            .entry(row.user_id)
            .or_default()
            .push(TimelineActivity {
                task_name: row.task_name,
                task_color: row.task_color,
                task_emoji,
                start: row.start_time,
                end: row.end_time,
            });
    }

    Ok(Json(timelines))
}

/// Get timeline activities for a specific user (defaults to the caller) over `[start, end]`.
///
/// # Errors
///
/// - [`Status::Unauthorized`] if `user` is omitted and `X-User-Id` is missing or invalid.
/// - [`Status::BadRequest`] if `start > end`.
/// - [`Status::InternalServerError`] if clock or database access fails.
#[get("/timeline?<user>&<start>&<end>")]
async fn user_timeline(
    db: &State<PgPool>,
    caller: Option<CallerUser>,
    user: Option<Uuid>,
    start: Option<i64>,
    end: Option<i64>,
) -> Result<Json<Vec<TimelineActivity>>, Status> {
    let target_user = user
        .or_else(|| caller.map(|u| u.id))
        .ok_or(Status::Unauthorized)?;
    let (start_ts, end_ts) = resolve_window(start, end)?;

    let rows: Vec<UserTimelineRow> = query_as(
        "SELECT \
            t.name AS task_name, \
            t.color AS task_color, \
            t.emoji AS task_emoji, \
            a.start_time, \
            a.end_time \
        FROM activities a \
        INNER JOIN tasks t ON t.id = a.task_id \
        WHERE a.user_id = $1 \
            AND a.start_time <= $2 \
            AND (a.end_time IS NULL OR a.end_time >= $3) \
        ORDER BY a.start_time ASC",
    )
    .bind(target_user)
    .bind(end_ts)
    .bind(start_ts)
    .fetch_all(&**db)
    .await
    .map_err(|_| Status::InternalServerError)?;

    let mut activities = Vec::with_capacity(rows.len());
    for row in rows {
        let task_emoji = parse_emoji(&row.task_emoji)?;
        activities.push(TimelineActivity {
            task_name: row.task_name,
            task_color: row.task_color,
            task_emoji,
            start: row.start_time,
            end: row.end_time,
        });
    }

    Ok(Json(activities))
}

/// Start tracking `task_id` for the caller, closing any active activity first.
///
/// # Errors
///
/// - [`Status::NotFound`] if `task_id` does not exist.
/// - [`Status::InternalServerError`] if clock or database access fails.
#[post("/start/<task_id>")]
async fn start_activity(
    db: &State<PgPool>,
    caller: CallerUser,
    task_id: Uuid,
) -> Result<(), Status> {
    let now = current_timestamp()?;
    let mut tx = db.begin().await.map_err(|_| Status::InternalServerError)?;

    let task_exists: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM tasks WHERE id = $1)")
        .bind(task_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| Status::InternalServerError)?;
    if !task_exists {
        return Err(Status::NotFound);
    }

    let _stopped = query(
        "UPDATE activities \
        SET end_time = GREATEST(start_time, $1) \
        WHERE user_id = $2 AND end_time IS NULL",
    )
    .bind(now)
    .bind(caller.id)
    .execute(&mut *tx)
    .await
    .map_err(|_| Status::InternalServerError)?;

    let _inserted = query(
        "INSERT INTO activities (user_id, task_id, start_time) \
        VALUES ($1, $2, $3)",
    )
    .bind(caller.id)
    .bind(task_id)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(|_| Status::InternalServerError)?;

    tx.commit().await.map_err(|_| Status::InternalServerError)?;
    Ok(())
}

/// Stop the caller's active activity as of `since` (defaults to now).
///
/// # Errors
///
/// - [`Status::BadRequest`] if `since` is earlier than the active activity's start time.
/// - [`Status::InternalServerError`] if clock or database access fails.
#[post("/stop?<since>")]
async fn stop_activity(
    db: &State<PgPool>,
    caller: CallerUser,
    since: Option<i64>,
) -> Result<(), Status> {
    let now = current_timestamp()?;
    let end_ts = since.unwrap_or(now);

    let mut tx = db.begin().await.map_err(|_| Status::InternalServerError)?;
    let active: Option<ActiveActivityRow> = query_as(
        "SELECT id, start_time \
        FROM activities \
        WHERE user_id = $1 AND end_time IS NULL \
        FOR UPDATE",
    )
    .bind(caller.id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| Status::InternalServerError)?;

    if let Some(row) = active {
        if end_ts < row.start_time {
            return Err(Status::BadRequest);
        }
        let _updated = query("UPDATE activities SET end_time = $1 WHERE id = $2")
            .bind(end_ts)
            .bind(row.id)
            .execute(&mut *tx)
            .await
            .map_err(|_| Status::InternalServerError)?;
        tx.commit().await.map_err(|_| Status::InternalServerError)?;
    }

    Ok(())
}

/// Get the number of currently active activities in `group_id`.
///
/// # Errors
///
/// Fails with [`Status::InternalServerError`] if database access fails.
#[get("/group/<group_id>/active")]
async fn group_active(db: &State<PgPool>, group_id: Uuid) -> Result<Json<i64>, Status> {
    let count: i64 = query_scalar(
        "SELECT COUNT(*) \
        FROM activities a \
        INNER JOIN tasks t ON t.id = a.task_id \
        WHERE t.group_id = $1 AND a.end_time IS NULL",
    )
    .bind(group_id)
    .fetch_one(&**db)
    .await
    .map_err(|_| Status::InternalServerError)?;

    Ok(Json(count))
}

/// Resolve optional `[start, end]` query bounds, defaulting to `[now - 24h, now]`.
///
/// # Errors
///
/// - [`Status::BadRequest`] if `start > end`.
/// - [`Status::InternalServerError`] if reading the system clock fails.
fn resolve_window(start: Option<i64>, end: Option<i64>) -> Result<(i64, i64), Status> {
    let now = current_timestamp()?;
    let start_ts = start.unwrap_or(now - SECONDS_PER_DAY);
    let end_ts = end.unwrap_or(now);
    if start_ts > end_ts {
        return Err(Status::BadRequest);
    }
    Ok((start_ts, end_ts))
}

/// Extract a single `char` emoji from a database text column.
///
/// # Errors
///
/// Fails with [`Status::InternalServerError`] if `raw` does not contain exactly one character.
fn parse_emoji(raw: &str) -> Result<char, Status> {
    let mut chars = raw.chars();
    let first = chars.next().ok_or(Status::InternalServerError)?;
    if chars.next().is_some() {
        return Err(Status::InternalServerError);
    }
    Ok(first)
}

/// Return the current Unix epoch timestamp in seconds.
///
/// # Errors
///
/// Fails with [`Status::InternalServerError`] if the system clock precedes the Unix epoch or
/// overflows [`i64`].
fn current_timestamp() -> Result<i64, Status> {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Status::InternalServerError)?;
    i64::try_from(duration.as_secs()).map_err(|_| Status::InternalServerError)
}

/// Create the required database tables and indexes if they do not exist yet.
///
/// # Errors
///
/// Returns any [`sqlx::Error`] encountered while executing the DDL statements.
async fn init_schema(pool: &PgPool) -> Result<(), sqlx::Error> {
    let statements = [
        "CREATE TABLE IF NOT EXISTS tasks (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            group_id UUID NOT NULL,
            name TEXT NOT NULL,
            color VARCHAR(6) NOT NULL,
            emoji TEXT NOT NULL CHECK (char_length(emoji) = 1)
        )",
        "CREATE TABLE IF NOT EXISTS activities (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            user_id UUID NOT NULL,
            task_id UUID NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
            start_time BIGINT NOT NULL,
            end_time BIGINT CHECK (end_time IS NULL OR end_time >= start_time)
        )",
        "CREATE INDEX IF NOT EXISTS activities_user_start_idx
            ON activities (user_id, start_time DESC)",
        "CREATE INDEX IF NOT EXISTS activities_task_idx
            ON activities (task_id)",
        "CREATE UNIQUE INDEX IF NOT EXISTS activities_one_active_per_user_idx
            ON activities (user_id)
            WHERE end_time IS NULL",
    ];

    for statement in statements {
        let _result = query(statement).execute(pool).await?;
    }

    Ok(())
}

/// Entrypoint.
///
/// # Panics
///
/// - If `DATABASE_URL` is unset.
/// - If database connection or schema initialization fails.
#[launch]
async fn rocket() -> _ {
    // NOTE: Does not exist at compile time; `env` macro can't be used.
    let database_url = env_var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool = PgPool::connect(&database_url)
        .await
        .expect("failed to connect to database");
    init_schema(&pool)
        .await
        .expect("failed to initialize database schema");

    build().manage(pool).mount("/", routes![health]).mount(
        "/api",
        routes![
            list_tasks,
            create_task,
            delete_task,
            latest,
            group_timeline,
            user_timeline,
            start_activity,
            stop_activity,
            group_active,
        ],
    )
}
