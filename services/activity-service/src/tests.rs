//! Tests of the API against a real database, with Keycloak and the user service mocked.
//!
//! Each test gets its own database on the server at `DATABASE_URL`.

use {
    crate::{service, users::UserServiceClient},
    auth::validator,
    rocket::{
        http::{Method, Status},
        local::asynchronous::LocalResponse,
        serde::{
            json::{Value, json},
            uuid::Uuid,
        },
    },
    sqlx::{PgPool, query, query_file_scalar, query_scalar},
    std::time::Duration,
    test_utils::{MockServer, Session, now},
};

/// A user, who is an admin of every group.
const ALICE: Uuid = Uuid::from_u128(0xA);

/// Another user, who is a regular member of every group, and whom everyone is allowed to see.
const BOB: Uuid = Uuid::from_u128(0xB);

/// A user whom nobody else is allowed to see.
const STRANGER: Uuid = Uuid::from_u128(0xC);

/// A group.
const GROUP: Uuid = Uuid::from_u128(1);

/// Another group.
const OTHER_GROUP: Uuid = Uuid::from_u128(2);

/// An ID which nothing has.
const MISSING: Uuid = Uuid::from_u128(0xDEAD);

/// Try to create a task in `group_id`.
async fn post_task<'s>(
    session: &'s Session,
    group_id: Uuid,
    name: &str,
    color: &str,
) -> LocalResponse<'s> {
    let body = json!({ "name": name, "color": color, "emoji": "📖", "group_id": group_id });
    let request = session.request(Method::Post, "/api/task");
    request.json(&body).dispatch().await
}

/// Log in as `user_id`, with a mock server acting as both Keycloak and the user service.
///
/// `user_service` gives the status and body with which the user service responds to a path.
async fn log_in_with(
    pool: &PgPool,
    user_id: Uuid,
    user_service: impl Fn(&str) -> (u16, Value) + Send + 'static,
) -> Session {
    let server = MockServer::new();
    let (url, issuer) = (server.url.clone(), server.issuer.clone());
    let authorization = server
        .authorization(json!({ "aud": ["user-service", "activity-service"], "sub": user_id }));

    let expected = authorization.clone();
    server.serve(Duration::ZERO, move |path, received| {
        if received == Some(&expected) {
            user_service(path)
        } else {
            (401, Value::Null)
        }
    });

    let validator = validator(issuer, "activity-service".into())
        .await
        .expect("OIDC discovery failed");
    let service = service(pool.clone())
        .manage(validator)
        .manage(UserServiceClient::new(url));
    Session::new(service, authorization).await
}

/// Log in as `user_id`, a member of `groups`.
async fn log_in(pool: &PgPool, user_id: Uuid, groups: &[Uuid]) -> Session {
    let groups = groups.to_vec();
    log_in_with(pool, user_id, move |path| {
        if path == "/api/groups" {
            let entries = groups.iter().map(|id| json!({ "id": id, "name": "Group" }));
            (200, entries.collect())
        } else if groups
            .iter()
            .any(|id| path == format!("/api/group/{id}/members"))
        {
            let members = json!([
                { "user_id": ALICE, "username": "alice", "role": "Admin" },
                { "user_id": BOB, "username": "bob", "role": "Member" },
            ]);
            (200, members)
        } else if path.starts_with("/api/group/") {
            (403, Value::Null)
        } else if path == format!("/api/user/{BOB}") {
            (200, json!({ "username": "bob" }))
        } else if path == format!("/api/user/{STRANGER}") {
            (403, Value::Null)
        } else {
            (404, Value::Null)
        }
    })
    .await
}

/// Add a task directly to the database.
async fn add_task(pool: &PgPool, group_id: Uuid, name: &str) -> Uuid {
    query_file_scalar!("queries/tasks/create.sql", group_id, name, "ffdd11", "📖")
        .fetch_one(pool)
        .await
        .expect("failed to add task")
}

/// Add an activity directly to the database.
async fn add_activity(pool: &PgPool, user_id: Uuid, task_id: Uuid, start: i64, end: Option<i64>) {
    let _added = query(
        "INSERT INTO activities (user_id, task_id, start_time, end_time) VALUES ($1, $2, $3, $4)",
    )
    .bind(user_id)
    .bind(task_id)
    .bind(start)
    .bind(end)
    .execute(pool)
    .await
    .expect("failed to add activity");
}

/// Get the number of tasks in the database.
async fn count_tasks(pool: &PgPool) -> i64 {
    query_scalar("SELECT COUNT(*) FROM tasks")
        .fetch_one(pool)
        .await
        .expect("failed to count tasks")
}

/// Get the end times of all activities in the database, in order of their start.
async fn end_times(pool: &PgPool) -> Vec<Option<i64>> {
    query_scalar("SELECT end_time FROM activities ORDER BY start_time, id")
        .fetch_all(pool)
        .await
        .expect("failed to get end times")
}

/// Get the start times in a list of activities, which tests use to tell activities apart.
fn starts(activities: &Value) -> Vec<i64> {
    activities
        .as_array()
        .expect("not a list")
        .iter()
        .map(|activity| activity["start"].as_i64().expect("no start time"))
        .collect()
}

#[sqlx::test]
async fn requires_token(pool: PgPool) {
    let session = Session {
        authorization: "Bearer invalid".into(),
        ..log_in(&pool, ALICE, &[GROUP]).await
    };

    for (method, uri) in [
        (Method::Get, "/api/tasks".into()),
        (Method::Delete, format!("/api/task/{MISSING}")),
        (Method::Get, "/api/latest".into()),
        (Method::Get, format!("/api/timeline/{GROUP}")),
        (Method::Get, "/api/timeline".into()),
        (Method::Get, "/api/current".into()),
        (Method::Post, format!("/api/start/{MISSING}")),
        (Method::Post, "/api/stop".into()),
        (Method::Get, format!("/api/active/{GROUP}")),
    ] {
        let status = session.status(method, &uri).await;
        assert_eq!(status, Status::Unauthorized, "{method} {uri}");
    }
    let response = post_task(&session, GROUP, "Study", "ffdd11").await;
    assert_eq!(response.status(), Status::Unauthorized);
}

/// Failing to check permissions must never be treated as having them.
#[sqlx::test]
async fn fails_when_user_service_fails(pool: PgPool) {
    let task = add_task(&pool, GROUP, "Study").await;

    for (status, body) in [
        (500, Value::Null),
        (401, Value::Null),
        (200, json!("not a list of groups")),
    ] {
        let session = log_in_with(&pool, ALICE, move |_| (status, body.clone())).await;
        for (method, uri) in [
            (Method::Get, "/api/tasks".into()),
            (Method::Get, "/api/latest".into()),
            (Method::Get, format!("/api/timeline/{GROUP}")),
            (Method::Post, format!("/api/start/{task}")),
            (Method::Delete, format!("/api/task/{task}")),
        ] {
            let response = session.status(method, &uri).await;
            assert_eq!(
                response,
                Status::InternalServerError,
                "{method} {uri} with {status}"
            );
        }
    }

    assert_eq!(count_tasks(&pool).await, 1);
    assert_eq!(end_times(&pool).await, []);
}

#[sqlx::test]
async fn creates_task(pool: PgPool) {
    let alice = log_in(&pool, ALICE, &[GROUP]).await;

    let response = post_task(&alice, GROUP, "  Study ", "FFdd11").await;
    assert_eq!(response.status(), Status::Ok);
    let task: Value = response.into_json().await.expect("response is not JSON");

    assert_eq!(
        task,
        json!({ "id": task["id"], "name": "Study", "color": "ffdd11", "emoji": "📖", "group_id": GROUP })
    );
    assert_eq!(alice.get("/api/tasks").await, json!([task]));
}

#[sqlx::test]
async fn validates_new_task(pool: PgPool) {
    let alice = log_in(&pool, ALICE, &[GROUP]).await;
    let longest = "a".repeat(64);
    let too_long = "a".repeat(65);

    for (name, color) in [
        ("", "ffdd11"),
        ("  ", "ffdd11"),
        (&too_long, "ffdd11"),
        ("Study", ""),
        ("Study", "ffdd1"),
        ("Study", "#ffdd1"),
        ("Study", "ffdd111"),
        ("Study", "ååå"),
    ] {
        let status = post_task(&alice, GROUP, name, color).await.status();
        assert_eq!(status, Status::BadRequest, "{name:?} {color:?}");
    }
    assert_eq!(count_tasks(&pool).await, 0);

    let status = post_task(&alice, GROUP, &longest, "ffdd11").await.status();
    assert_eq!(status, Status::Ok);
}

#[sqlx::test]
async fn lists_tasks_in_own_groups(pool: PgPool) {
    let _hidden = add_task(&pool, OTHER_GROUP, "Baking").await;
    for name in ["Study", "Gaming"] {
        let _visible = add_task(&pool, GROUP, name).await;
    }

    let tasks = log_in(&pool, ALICE, &[GROUP]).await.get("/api/tasks").await;
    let names: Vec<_> = tasks
        .as_array()
        .expect("not a list")
        .iter()
        .map(|task| &task["name"])
        .collect();
    assert_eq!(names, ["Gaming", "Study"]);

    let without_groups = log_in(&pool, BOB, &[]).await;
    assert_eq!(without_groups.get("/api/tasks").await, json!([]));
}

#[sqlx::test]
async fn deletes_task_with_activities(pool: PgPool) {
    let alice = log_in(&pool, ALICE, &[GROUP]).await;
    let task = add_task(&pool, GROUP, "Study").await;
    let kept = add_task(&pool, GROUP, "Gaming").await;
    add_activity(&pool, ALICE, task, 100, None).await;
    add_activity(&pool, BOB, kept, 100, Some(200)).await;

    let uri = format!("/api/task/{task}");
    assert_eq!(alice.status(Method::Delete, &uri).await, Status::NoContent);
    assert_eq!(count_tasks(&pool).await, 1);
    assert_eq!(end_times(&pool).await, [Some(200)]);

    assert_eq!(alice.status(Method::Delete, &uri).await, Status::NotFound);
}

#[sqlx::test]
async fn only_admin_changes_tasks(pool: PgPool) {
    let bob = log_in(&pool, BOB, &[GROUP]).await;
    let task = add_task(&pool, GROUP, "Study").await;

    let response = post_task(&bob, GROUP, "Gaming", "ffdd11").await;
    assert_eq!(response.status(), Status::Forbidden);
    let deleted = bob
        .status(Method::Delete, &format!("/api/task/{task}"))
        .await;
    assert_eq!(deleted, Status::Forbidden);
    assert_eq!(count_tasks(&pool).await, 1);

    // Other members can still use the tasks.
    assert_eq!(bob.get("/api/tasks").await[0]["id"], json!(task));
    let started = bob
        .status(Method::Post, &format!("/api/start/{task}"))
        .await;
    assert_eq!(started, Status::NoContent);
}

#[sqlx::test]
async fn keeps_outsiders_out_of_group(pool: PgPool) {
    let task = add_task(&pool, GROUP, "Study").await;
    let outsider = log_in(&pool, ALICE, &[OTHER_GROUP]).await;

    for (method, uri) in [
        (Method::Delete, format!("/api/task/{task}")),
        (Method::Post, format!("/api/start/{task}")),
        (Method::Get, format!("/api/timeline/{GROUP}")),
        (Method::Get, format!("/api/active/{GROUP}")),
    ] {
        let status = outsider.status(method, &uri).await;
        assert_eq!(status, Status::Forbidden, "{method} {uri}");
    }
    let response = post_task(&outsider, GROUP, "Gaming", "ffdd11").await;
    assert_eq!(response.status(), Status::Forbidden);

    assert_eq!(count_tasks(&pool).await, 1);
    assert_eq!(end_times(&pool).await, []);
}

#[sqlx::test]
async fn starts_and_stops_activity(pool: PgPool) {
    let alice = log_in(&pool, ALICE, &[GROUP]).await;
    let task = add_task(&pool, GROUP, "Study").await;
    assert_eq!(alice.get("/api/current").await, Value::Null);

    let before = now();
    let status = alice
        .status(Method::Post, &format!("/api/start/{task}"))
        .await;
    assert_eq!(status, Status::NoContent);

    let current = alice.get("/api/current").await;
    let start = current["start"].as_i64().expect("no start time");
    assert!((before..=now()).contains(&start), "started at {start}");
    assert_eq!(
        current["task"],
        json!({ "id": task, "name": "Study", "color": "ffdd11", "emoji": "📖", "group_id": GROUP })
    );

    assert_eq!(
        alice.status(Method::Post, "/api/stop").await,
        Status::NoContent
    );
    assert_eq!(alice.get("/api/current").await, Value::Null);
    let ends = end_times(&pool).await;
    assert!(
        matches!(ends[..], [Some(end)] if (start..=now()).contains(&end)),
        "{ends:?}"
    );

    // Nothing is running now, which is not an error.
    assert_eq!(
        alice.status(Method::Post, "/api/stop").await,
        Status::NoContent
    );
    assert_eq!(end_times(&pool).await, ends);
}

#[sqlx::test]
async fn starting_activity_stops_only_own_current(pool: PgPool) {
    let alice = log_in(&pool, ALICE, &[GROUP]).await;
    let study = add_task(&pool, GROUP, "Study").await;
    let gaming = add_task(&pool, GROUP, "Gaming").await;
    add_activity(&pool, ALICE, study, 100, None).await;
    add_activity(&pool, BOB, study, 200, None).await;

    let status = alice
        .status(Method::Post, &format!("/api/start/{gaming}"))
        .await;
    assert_eq!(status, Status::NoContent);

    assert_eq!(alice.get("/api/current").await["task"]["id"], json!(gaming));
    let ends = end_times(&pool).await;
    assert!(matches!(ends[..], [Some(_), None, None]), "{ends:?}");
}

#[sqlx::test]
async fn cannot_start_missing_task(pool: PgPool) {
    let alice = log_in(&pool, ALICE, &[GROUP]).await;
    let task = add_task(&pool, GROUP, "Study").await;
    add_activity(&pool, ALICE, task, 100, None).await;

    let status = alice
        .status(Method::Post, &format!("/api/start/{MISSING}"))
        .await;
    assert_eq!(status, Status::NotFound);
    assert_eq!(end_times(&pool).await, [None], "stopped the current one");
}

#[sqlx::test]
async fn stops_activity_in_the_past(pool: PgPool) {
    let alice = log_in(&pool, ALICE, &[GROUP]).await;
    let task = add_task(&pool, GROUP, "Study").await;
    let start = now() - 1000;
    add_activity(&pool, ALICE, task, start, None).await;

    for since in [start - 1, now() + 1000] {
        let status = alice
            .status(Method::Post, &format!("/api/stop?since={since}"))
            .await;
        assert_eq!(status, Status::BadRequest, "{since}");
        assert_eq!(end_times(&pool).await, [None]);
    }

    let end = start + 500;
    let status = alice
        .status(Method::Post, &format!("/api/stop?since={end}"))
        .await;
    assert_eq!(status, Status::NoContent);
    assert_eq!(end_times(&pool).await, [Some(end)]);
}

#[sqlx::test]
async fn group_timeline_has_overlapping_activities_by_user(pool: PgPool) {
    let alice = log_in(&pool, ALICE, &[GROUP, OTHER_GROUP]).await;
    let task = add_task(&pool, GROUP, "Study").await;
    let other_task = add_task(&pool, OTHER_GROUP, "Baking").await;
    for (user, start, end) in [
        (ALICE, 100, Some(199)), // Ends just before.
        (ALICE, 101, Some(200)), // Ends as the window starts.
        (ALICE, 250, Some(260)), // Inside.
        (ALICE, 300, Some(400)), // Starts as the window ends.
        (ALICE, 301, Some(400)), // Starts just after.
        (BOB, 102, None),        // Still running.
    ] {
        add_activity(&pool, user, task, start, end).await;
    }
    add_activity(&pool, BOB, other_task, 250, Some(260)).await;

    let timeline = alice
        .get(&format!("/api/timeline/{GROUP}?start=200&end=300"))
        .await;

    assert_eq!(timeline.as_object().expect("not an object").len(), 2);
    assert_eq!(starts(&timeline[ALICE.to_string()]), [101, 250, 300]);
    let bobs = &timeline[BOB.to_string()];
    assert_eq!(starts(bobs), [102]);
    assert_eq!(bobs[0]["end"], Value::Null);
    assert_eq!(bobs[0]["task"]["id"], json!(task));
}

#[sqlx::test]
async fn timelines_default_to_last_day(pool: PgPool) {
    let alice = log_in(&pool, ALICE, &[GROUP]).await;
    let task = add_task(&pool, GROUP, "Study").await;
    let hours_ago = |hours: i64| now() - hours * 3600;
    let recent = hours_ago(23);
    add_activity(&pool, ALICE, task, hours_ago(26), Some(hours_ago(25))).await;
    add_activity(&pool, ALICE, task, recent, Some(hours_ago(22))).await;

    let timeline = alice.get(&format!("/api/timeline/{GROUP}")).await;
    assert_eq!(starts(&timeline[ALICE.to_string()]), [recent]);
    assert_eq!(starts(&alice.get("/api/timeline").await), [recent]);
}

#[sqlx::test]
async fn timelines_reject_reversed_window(pool: PgPool) {
    let alice = log_in(&pool, ALICE, &[GROUP]).await;
    for path in [format!("/api/timeline/{GROUP}"), "/api/timeline".into()] {
        let status = alice
            .status(Method::Get, &format!("{path}?start=2&end=1"))
            .await;
        assert_eq!(status, Status::BadRequest, "{path}");
    }
}

#[sqlx::test]
async fn user_timeline_hides_groups_not_shared(pool: PgPool) {
    let task = add_task(&pool, GROUP, "Study").await;
    let other_task = add_task(&pool, OTHER_GROUP, "Baking").await;
    add_activity(&pool, BOB, task, 100, Some(150)).await;
    add_activity(&pool, BOB, other_task, 200, Some(250)).await;
    add_activity(&pool, ALICE, task, 300, Some(350)).await;

    let window = "start=0&end=1000";
    let alice = log_in(&pool, ALICE, &[GROUP]).await;
    let bob = log_in(&pool, BOB, &[GROUP, OTHER_GROUP]).await;

    let own = bob.get(&format!("/api/timeline?{window}")).await;
    assert_eq!(starts(&own), [100, 200]);

    let visible = alice
        .get(&format!("/api/timeline?user_id={BOB}&{window}"))
        .await;
    assert_eq!(starts(&visible), [100]);

    for (user, expected) in [(STRANGER, Status::Forbidden), (MISSING, Status::NotFound)] {
        let status = alice
            .status(Method::Get, &format!("/api/timeline?user_id={user}"))
            .await;
        assert_eq!(status, expected);
    }
}

#[sqlx::test]
async fn latest_has_newest_activities_in_own_groups(pool: PgPool) {
    let alice = log_in(&pool, ALICE, &[GROUP]).await;
    let task = add_task(&pool, GROUP, "Study").await;
    let other_task = add_task(&pool, OTHER_GROUP, "Baking").await;
    for start in 0..101 {
        add_activity(&pool, BOB, task, start, Some(start)).await;
    }
    add_activity(&pool, BOB, other_task, 500, Some(500)).await;

    let latest = alice.get("/api/latest").await;

    // Only the 100 latest are included.
    assert_eq!(starts(&latest), (1..=100).rev().collect::<Vec<_>>());
    assert_eq!(latest[0]["user_id"], json!(BOB));
}

#[sqlx::test]
async fn counts_active_in_group(pool: PgPool) {
    let alice = log_in(&pool, ALICE, &[GROUP]).await;
    let task = add_task(&pool, GROUP, "Study").await;
    let other_task = add_task(&pool, OTHER_GROUP, "Baking").await;
    let uri = format!("/api/active/{GROUP}");
    assert_eq!(alice.get(&uri).await, json!(0));

    add_activity(&pool, ALICE, task, 100, Some(200)).await;
    add_activity(&pool, ALICE, task, 300, None).await;
    add_activity(&pool, BOB, task, 300, None).await;
    add_activity(&pool, STRANGER, other_task, 300, None).await;
    assert_eq!(alice.get(&uri).await, json!(2));
}
