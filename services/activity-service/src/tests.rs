//! Tests of the API against a real database, with Keycloak and the user service mocked.
//!
//! Each test gets its own database on the server at `DATABASE_URL`.

use {
    crate::{activities::*, tasks::*, users::UserServiceClient},
    auth::validator,
    jsonwebtoken::{Algorithm, EncodingKey, Header, encode},
    rocket::{
        Config, custom,
        http::{Header as HttpHeader, Method, Status},
        local::asynchronous::{Client, LocalResponse},
        log::LogLevel,
        routes,
        serde::{
            json::{Value, json},
            uuid::Uuid,
        },
    },
    sqlx::{PgPool, query, query_file_scalar, query_scalar},
    std::{
        io::{BufRead as _, BufReader, Write as _},
        net::TcpListener,
        thread::spawn,
        time::{SystemTime, UNIX_EPOCH},
    },
};

/// The mock provider's signing key, shared with the tests of [`auth`].
const KEY: &[u8] = include_bytes!("../../../common/auth/test-key.der");

/// The public modulus of [`KEY`].
const MODULUS: &str = "pvveUSkOgGSgbAHoiU5loaAoopJ2KGezes7kCLknskZiPVxj8EzKwEtfxlonGEc12vJfS9Xu8EqwUOONyF-S0gNLKFq-_7B3mtCF2ugLV3j-MCJ2aSx1aOHpRFxIaqzuEE2T9hDqtkdMnwqCkYH9ObRpFWgDfR65rGMyUapHHEXG7lV2aDkXDPQzLniqqbHU2KIZ4zeh8x4crWSCUrsOTCJF2mDamT7ZocUIt7cnKr2iPkZ3W4cTjcohiHGakvAp9KxUTcteucesAyWUsT1qG8XIxaJ0OOP6Hs1vB16YyYv2bxpchrQ9NO7x5IEfuDEK0SOWPzjt5ZiKvVZtEWS8VQ";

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

/// The service, as used by one logged-in user.
struct Session {
    /// Client for the service.
    client: Client,
    /// The user's `authorization` header.
    authorization: String,
}

impl Session {
    /// Send a request with an optional JSON body.
    async fn send(&self, method: Method, uri: &str, body: Option<Value>) -> LocalResponse<'_> {
        let mut request = self.client.req(method, uri.to_owned());
        request.add_header(HttpHeader::new("authorization", self.authorization.clone()));
        if let Some(json) = body {
            request.set_body(json.to_string());
        }
        request.dispatch().await
    }

    /// Send a request without a body and get the status of the response.
    async fn status(&self, method: Method, uri: &str) -> Status {
        self.send(method, uri, None).await.status()
    }

    /// Get the JSON at `uri`, which must exist.
    async fn get(&self, uri: &str) -> Value {
        let response = self.send(Method::Get, uri, None).await;
        assert_eq!(response.status(), Status::Ok, "GET {uri}");
        response.into_json().await.expect("response is not JSON")
    }

    /// Try to create a task in `group_id`.
    async fn create_task(&self, group_id: Uuid, name: &str, color: &str) -> LocalResponse<'_> {
        let body = json!({ "name": name, "color": color, "emoji": "📖", "group_id": group_id });
        self.send(Method::Post, "/api/task", Some(body)).await
    }
}

/// The current Unix timestamp in seconds.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock before epoch")
        .as_secs()
        .try_into()
        .expect("timestamp overflow")
}

/// Log in as `user_id`, with a mock server acting as both Keycloak and the user service.
///
/// `user_service` gives the status and body with which the user service responds to a path.
async fn log_in_with(
    pool: &PgPool,
    user_id: Uuid,
    user_service: impl Fn(&str) -> (u16, Value) + Send + 'static,
) -> Session {
    let listener = TcpListener::bind("127.0.0.1:0").expect("failed to bind");
    let url = format!(
        "http://{}",
        listener.local_addr().expect("no local address")
    );

    let claims = json!({
        "iss": url,
        "aud": ["user-service", "activity-service"],
        "sub": user_id,
        "iat": now(),
        "exp": now() + 300,
    });
    let header = Header { kid: Some("key".into()), ..Header::new(Algorithm::RS256) };
    let token =
        encode(&header, &claims, &EncodingKey::from_rsa_der(KEY)).expect("failed to sign token");
    let authorization = format!("Bearer {token}");

    let discovery = json!({ "issuer": url, "jwks_uri": format!("{url}/certs") });
    let keys = json!({ "keys": [{ "kid": "key", "kty": "RSA", "alg": "RS256", "use": "sig", "n": MODULUS, "e": "AQAB" }] });
    let expected_authorization = authorization.clone();

    let _server = spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.expect("failed to accept");
            let head: Vec<_> = BufReader::new(&stream)
                .lines()
                .map(|line| line.expect("failed to read"))
                .take_while(|line| !line.is_empty())
                .collect();
            let path = head[0].split(' ').nth(1).expect("malformed request");
            let authorized = head.iter().any(|line| {
                line.split_once(": ").is_some_and(|(name, value)| {
                    name.eq_ignore_ascii_case("authorization") && value == expected_authorization
                })
            });

            let (status, body) = match path {
                "/.well-known/openid-configuration" => (200, discovery.clone()),
                "/certs" => (200, keys.clone()),
                _ if authorized => user_service(path),
                _ => (401, Value::Null),
            };
            let body = body.to_string();
            write!(
                stream,
                "HTTP/1.1 {status} Mock\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len(),
            )
            .expect("failed to respond");
        }
    });

    let validator = validator(url.clone(), "activity-service".into())
        .await
        .expect("OIDC discovery failed");
    let config = Config { log_level: LogLevel::Off, ..Config::debug_default() };
    let rocket = custom(config)
        .manage(pool.clone())
        .manage(validator)
        .manage(UserServiceClient::new(url))
        .mount(
            "/",
            routes![
                list_tasks,
                create_task,
                delete_task,
                latest,
                group_timeline,
                user_timeline,
                current,
                start_activity,
                stop_activity,
                group_active,
            ],
        );
    let client = Client::untracked(rocket).await.expect("invalid rocket");

    Session { client, authorization }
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
    let response = session.create_task(GROUP, "Study", "ffdd11").await;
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

    let response = alice.create_task(GROUP, "  Study ", "FFdd11").await;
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
        let status = alice.create_task(GROUP, name, color).await.status();
        assert_eq!(status, Status::BadRequest, "{name:?} {color:?}");
    }
    assert_eq!(count_tasks(&pool).await, 0);

    let status = alice.create_task(GROUP, &longest, "ffdd11").await.status();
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

    let response = bob.create_task(GROUP, "Gaming", "ffdd11").await;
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
    let response = outsider.create_task(GROUP, "Gaming", "ffdd11").await;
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
