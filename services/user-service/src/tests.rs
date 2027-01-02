//! Tests of the API against a real database, with Keycloak mocked.
//!
//! Each test gets its own database on the server at `DATABASE_URL`.

use {
    crate::{
        image::{MAX_GROUP_IMAGE_BYTES, MAX_PFP_BYTES},
        service,
    },
    auth::validator,
    rocket::{
        http::{ContentType, Method, Status},
        serde::{
            json::{Value, json},
            uuid::Uuid,
        },
    },
    sqlx::{PgPool, query},
    std::time::Duration,
    test_utils::{MockServer, Session},
};

/// The owner of the group in most tests.
const ALICE: Uuid = Uuid::from_u128(0xA);

/// An admin of the group in most tests.
const BOB: Uuid = Uuid::from_u128(0xB);

/// A regular member of the group in most tests.
const CAROL: Uuid = Uuid::from_u128(0xC);

/// A user who isn't in the group.
const DAVE: Uuid = Uuid::from_u128(0xD);

/// An ID which nothing has.
const MISSING: Uuid = Uuid::from_u128(0xDEAD);

/// Get the username of one of the users above.
fn username(user_id: Uuid) -> &'static str {
    match user_id {
        ALICE => "alice",
        BOB => "bob",
        CAROL => "carol",
        DAVE => "dave",
        _ => panic!("unknown user"),
    }
}

/// Log in as `user_id`.
async fn log_in(pool: &PgPool, user_id: Uuid) -> Session {
    let server = MockServer::new();
    let issuer = server.issuer.clone();
    let authorization = server.authorization(json!({
        "aud": ["user-service", "activity-service"],
        "sub": user_id,
        "preferred_username": username(user_id),
    }));
    server.serve(Duration::ZERO, |_, _| (404, Value::Null));

    let validator = validator(issuer, "user-service".into())
        .await
        .expect("OIDC discovery failed");
    Session::new(service(pool.clone()).manage(validator), authorization).await
}

/// Send a request with a JSON body and get the status of the response.
async fn send(session: &Session, method: Method, uri: &str, body: Value) -> Status {
    let request = session.request(method, uri).json(&body);
    request.dispatch().await.status()
}

/// Try to create a group.
async fn post_group(session: &Session, name: &str) -> (Status, Option<Uuid>) {
    let request = session.request(Method::Post, "/api/group").body(name);
    let response = request.dispatch().await;
    (response.status(), response.into_json().await)
}

/// Create an invite as `session`, who must be allowed to.
async fn invite(session: &Session, group_id: Uuid) -> String {
    let request = session.request(Method::Post, &format!("/api/group/{group_id}/invite"));
    let response = request.dispatch().await;
    assert_eq!(response.status(), Status::Ok);
    let id: Uuid = response.into_json().await.expect("response is not an ID");
    format!("/api/invite/{id}")
}

/// Create a group with its owner, an admin and a regular member, in that order.
async fn create_group(pool: &PgPool) -> (Uuid, [Session; 3]) {
    let alice = log_in(pool, ALICE).await;
    let bob = log_in(pool, BOB).await;
    let carol = log_in(pool, CAROL).await;

    let (_, id) = post_group(&alice, "Group").await;
    let group_id = id.expect("failed to create group");
    for member in [&bob, &carol] {
        let uri = invite(&alice, group_id).await;
        assert_eq!(member.status(Method::Post, &uri).await, Status::NoContent);
    }
    let _updated = query("UPDATE group_members SET role = 'admin' WHERE user_id = $1")
        .bind(BOB)
        .execute(pool)
        .await
        .expect("failed to make admin");

    (group_id, [alice, bob, carol])
}

/// Get the usernames and roles of a group's members.
async fn roles(session: &Session, group_id: Uuid) -> Value {
    let members = session.get(&format!("/api/group/{group_id}/members")).await;
    members
        .as_array()
        .expect("not a list")
        .iter()
        .map(|member| json!([member["username"], member["role"]]))
        .collect()
}

/// Send an image and get the status of the response.
async fn put_image(session: &Session, uri: &str, content_type: ContentType, size: u64) -> Status {
    let size = size.try_into().expect("size overflow");
    let request = session.request(Method::Put, uri).header(content_type);
    let response = request.body(vec![1; size]).dispatch().await;
    response.status()
}

/// Ensure that `uri` has an image like the one sent by [`put_image`].
async fn assert_image(session: &Session, uri: &str, content_type: ContentType, size: u64) {
    let response = session.request(Method::Get, uri).dispatch().await;
    assert_eq!(response.status(), Status::Ok, "{uri}");
    assert_eq!(response.content_type(), Some(content_type), "{uri}");
    let bytes = response.into_bytes().await.expect("no body");
    assert_eq!(u64::try_from(bytes.len()), Ok(size), "{uri}");
    assert!(bytes.iter().all(|byte| *byte == 1), "{uri}");
}

#[sqlx::test]
async fn requires_token(pool: PgPool) {
    let session = Session {
        authorization: "Bearer invalid".into(),
        ..log_in(&pool, ALICE).await
    };

    for (method, uri) in [
        (Method::Get, format!("/api/user/{ALICE}")),
        (Method::Get, format!("/api/user/{ALICE}/pfp")),
        (Method::Put, format!("/api/user/{ALICE}/pfp")),
        (Method::Get, format!("/api/group/{MISSING}")),
        (Method::Get, format!("/api/group/{MISSING}/image")),
        (Method::Get, format!("/api/group/{MISSING}/members")),
        (Method::Get, "/api/groups".into()),
        (Method::Post, "/api/group".into()),
        (Method::Patch, format!("/api/group/{MISSING}")),
        (Method::Put, format!("/api/group/{MISSING}/pfp")),
        (Method::Delete, format!("/api/group/{MISSING}")),
        (
            Method::Patch,
            format!("/api/group/{MISSING}/members/{ALICE}"),
        ),
        (
            Method::Delete,
            format!("/api/group/{MISSING}/members/{ALICE}"),
        ),
        (Method::Post, format!("/api/group/{MISSING}/invite")),
        (Method::Get, format!("/api/invite/{MISSING}")),
        (Method::Post, format!("/api/invite/{MISSING}")),
    ] {
        let status = session.status(method, &uri).await;
        assert_eq!(status, Status::Unauthorized, "{method} {uri}");
    }
}

#[sqlx::test]
async fn serves_health_and_docs_without_token(pool: PgPool) {
    let session = log_in(&pool, ALICE).await;
    for uri in ["/livez", "/readyz", "/docs/user-service/openapi.json"] {
        let status = session.client.get(uri).dispatch().await.status();
        assert_eq!(status, Status::Ok, "{uri}");
    }
}

/// The activity service relies on the format of these responses.
#[sqlx::test]
async fn creates_group(pool: PgPool) {
    let alice = log_in(&pool, ALICE).await;
    assert_eq!(alice.get("/api/groups").await, json!([]));

    let (status, id) = post_group(&alice, "  Friends ").await;
    assert_eq!(status, Status::Ok);
    let group = id.expect("response is not an ID");

    assert_eq!(
        alice.get("/api/groups").await,
        json!([{ "id": group, "name": "Friends", "image_url": null }])
    );
    assert_eq!(
        alice.get(&format!("/api/group/{group}")).await,
        json!({ "name": "Friends", "image_url": null })
    );
    assert_eq!(
        alice.get(&format!("/api/group/{group}/members")).await,
        json!([{ "user_id": ALICE, "username": "alice", "pfp_url": null, "role": "Admin" }])
    );
}

#[sqlx::test]
async fn validates_group_name(pool: PgPool) {
    let (group, [alice, ..]) = create_group(&pool).await;
    let uri = format!("/api/group/{group}");
    let longest = "a".repeat(64);
    let too_long = "a".repeat(65);

    for name in ["", "  ", &too_long] {
        assert_eq!(post_group(&alice, name).await.0, Status::BadRequest);
        let renamed = send(&alice, Method::Patch, &uri, json!({ "name": name })).await;
        assert_eq!(renamed, Status::BadRequest, "{name:?}");
    }
    assert_eq!(alice.get(&uri).await["name"], "Group");

    assert_eq!(post_group(&alice, &longest).await.0, Status::Ok);
    let renamed = send(&alice, Method::Patch, &uri, json!({ "name": longest })).await;
    assert_eq!(renamed, Status::NoContent);
}

#[sqlx::test]
async fn admin_renames_group(pool: PgPool) {
    let (group, [_, bob, _]) = create_group(&pool).await;
    let (_, other) = post_group(&bob, "Other").await;
    let uri = format!("/api/group/{group}");

    for body in [json!({ "name": " Friends " }), json!({})] {
        let status = send(&bob, Method::Patch, &uri, body).await;
        assert_eq!(status, Status::NoContent);
        assert_eq!(bob.get(&uri).await["name"], "Friends");
    }

    let other = other.expect("failed to create group");
    assert_eq!(
        bob.get(&format!("/api/group/{other}")).await["name"],
        "Other"
    );
}

#[sqlx::test]
async fn only_owner_deletes_group(pool: PgPool) {
    let (group, [alice, bob, carol]) = create_group(&pool).await;
    let uri = format!("/api/group/{group}");

    for session in [&bob, &carol] {
        let status = session.status(Method::Delete, &uri).await;
        assert_eq!(status, Status::Forbidden);
    }
    assert_eq!(alice.status(Method::Delete, &uri).await, Status::NoContent);
    assert_eq!(bob.get("/api/groups").await, json!([]));
    assert_eq!(alice.status(Method::Delete, &uri).await, Status::NotFound);
}

#[sqlx::test]
async fn regular_member_cannot_manage_group(pool: PgPool) {
    let (group, [alice, _, carol]) = create_group(&pool).await;
    let uri = format!("/api/group/{group}");
    let before = roles(&alice, group).await;

    let renamed = send(&carol, Method::Patch, &uri, json!({ "name": "Mine" })).await;
    assert_eq!(renamed, Status::Forbidden);
    let image = put_image(&carol, &format!("{uri}/pfp"), ContentType::PNG, 1).await;
    assert_eq!(image, Status::Forbidden);
    let invited = carol.status(Method::Post, &format!("{uri}/invite")).await;
    assert_eq!(invited, Status::Forbidden);
    for user in [ALICE, BOB, CAROL] {
        let member = format!("{uri}/members/{user}");
        for role in ["Member", "Admin"] {
            let status = send(&carol, Method::Patch, &member, json!({ "role": role })).await;
            assert_eq!(status, Status::Forbidden, "{user} {role}");
        }
        if user != CAROL {
            let status = carol.status(Method::Delete, &member).await;
            assert_eq!(status, Status::Forbidden, "{user}");
        }
    }

    assert_eq!(
        alice.get(&uri).await,
        json!({ "name": "Group", "image_url": null })
    );
    assert_eq!(roles(&alice, group).await, before);
}

#[sqlx::test]
async fn keeps_outsiders_out_of_group(pool: PgPool) {
    let (group, [alice, ..]) = create_group(&pool).await;
    let dave = log_in(&pool, DAVE).await;
    let uri = format!("/api/group/{group}");
    let before = roles(&alice, group).await;

    for (method, path, expected) in [
        (Method::Get, String::new(), Status::Forbidden),
        (Method::Get, "/image".into(), Status::Forbidden),
        (Method::Get, "/members".into(), Status::Forbidden),
        (Method::Delete, String::new(), Status::Forbidden),
        (Method::Post, "/invite".into(), Status::NotFound),
        (
            Method::Delete,
            format!("/members/{CAROL}"),
            Status::NotFound,
        ),
        (Method::Delete, format!("/members/{DAVE}"), Status::NotFound),
    ] {
        let status = dave.status(method, &format!("{uri}{path}")).await;
        assert_eq!(status, expected, "{method} {path}");
    }
    let renamed = send(&dave, Method::Patch, &uri, json!({ "name": "Mine" })).await;
    assert_eq!(renamed, Status::NotFound);
    let image = put_image(&dave, &format!("{uri}/pfp"), ContentType::PNG, 1).await;
    assert_eq!(image, Status::NotFound);
    let member = format!("{uri}/members/{CAROL}");
    let role = send(&dave, Method::Patch, &member, json!({ "role": "Member" })).await;
    assert_eq!(role, Status::NotFound);

    assert_eq!(
        alice.get(&uri).await,
        json!({ "name": "Group", "image_url": null })
    );
    assert_eq!(roles(&alice, group).await, before);
}

#[sqlx::test]
async fn owner_changes_roles(pool: PgPool) {
    let (group, [alice, ..]) = create_group(&pool).await;
    let uri = format!("/api/group/{group}/members");

    for (user, body, expected) in [
        (
            CAROL,
            json!({ "role": "Admin" }),
            json!([["alice", "Admin"], ["bob", "Admin"], ["carol", "Admin"]]),
        ),
        (
            BOB,
            json!({ "role": "Member" }),
            json!([["alice", "Admin"], ["bob", "Member"], ["carol", "Admin"]]),
        ),
        (
            CAROL,
            json!({}),
            json!([["alice", "Admin"], ["bob", "Member"], ["carol", "Admin"]]),
        ),
    ] {
        let status = send(&alice, Method::Patch, &format!("{uri}/{user}"), body).await;
        assert_eq!(status, Status::NoContent, "{user}");
        assert_eq!(roles(&alice, group).await, expected);
    }

    let missing = format!("{uri}/{DAVE}");
    let status = send(&alice, Method::Patch, &missing, json!({ "role": "Admin" })).await;
    assert_eq!(status, Status::NotFound);
}

/// The hierarchy is owner > admin > member, and users can only affect and assign roles below their own.
#[sqlx::test]
async fn cannot_change_roles_from_or_to_own_level(pool: PgPool) {
    let (group, [alice, bob, _]) = create_group(&pool).await;
    let before = roles(&alice, group).await;

    for (session, user, role) in [
        (&alice, ALICE, "Member"),
        (&bob, ALICE, "Member"),
        (&bob, BOB, "Member"),
        (&bob, CAROL, "Admin"),
    ] {
        let uri = format!("/api/group/{group}/members/{user}");
        let status = send(session, Method::Patch, &uri, json!({ "role": role })).await;
        assert_eq!(status, Status::Forbidden, "{user} {role}");
        assert_eq!(roles(&alice, group).await, before, "{user} {role}");
    }
}

#[sqlx::test]
async fn kicks_only_lower_roles(pool: PgPool) {
    let (group, [alice, bob, _]) = create_group(&pool).await;
    let uri = format!("/api/group/{group}/members");

    let owner = bob.status(Method::Delete, &format!("{uri}/{ALICE}")).await;
    assert_eq!(owner, Status::Forbidden);
    let missing = bob.status(Method::Delete, &format!("{uri}/{DAVE}")).await;
    assert_eq!(missing, Status::NotFound);

    let carol = format!("{uri}/{CAROL}");
    for (role, expected) in [("Admin", Status::Forbidden), ("Member", Status::NoContent)] {
        let changed = send(&alice, Method::Patch, &carol, json!({ "role": role })).await;
        assert_eq!(changed, Status::NoContent);
        let kicked = bob.status(Method::Delete, &carol).await;
        assert_eq!(kicked, expected, "{role}");
    }
    assert_eq!(
        roles(&alice, group).await,
        json!([["alice", "Admin"], ["bob", "Admin"]])
    );

    let admin = alice.status(Method::Delete, &format!("{uri}/{BOB}")).await;
    assert_eq!(admin, Status::NoContent);
    assert_eq!(roles(&alice, group).await, json!([["alice", "Admin"]]));
}

#[sqlx::test]
async fn everyone_but_owner_can_leave(pool: PgPool) {
    let (group, [alice, bob, carol]) = create_group(&pool).await;
    let uri = format!("/api/group/{group}/members");

    for (session, user) in [(&bob, BOB), (&carol, CAROL)] {
        let status = session
            .status(Method::Delete, &format!("{uri}/{user}"))
            .await;
        assert_eq!(status, Status::NoContent);
        assert_eq!(session.get("/api/groups").await, json!([]));
    }

    let status = alice
        .status(Method::Delete, &format!("{uri}/{ALICE}"))
        .await;
    assert_eq!(status, Status::Forbidden);
    assert_eq!(roles(&alice, group).await, json!([["alice", "Admin"]]));
}

#[sqlx::test]
async fn invite_works_once(pool: PgPool) {
    let alice = log_in(&pool, ALICE).await;
    let bob = log_in(&pool, BOB).await;
    let (_, id) = post_group(&alice, "Group").await;
    let group = id.expect("failed to create group");
    let uri = invite(&alice, group).await;

    let description = |is_member: bool| {
        json!({
            "group_id": group,
            "group_name": "Group",
            "group_image_url": null,
            "inviter_username": "alice",
            "inviter_pfp_url": null,
            "is_member": is_member,
        })
    };
    assert_eq!(alice.get(&uri).await, description(true));
    assert_eq!(bob.get(&uri).await, description(false));

    // Existing members don't use up the invite.
    let conflict = alice.status(Method::Post, &uri).await;
    assert_eq!(conflict, Status::Conflict);

    assert_eq!(bob.status(Method::Post, &uri).await, Status::NoContent);
    assert_eq!(
        roles(&bob, group).await,
        json!([["alice", "Admin"], ["bob", "Member"]])
    );

    let carol = log_in(&pool, CAROL).await;
    for used in [uri, format!("/api/invite/{MISSING}")] {
        for method in [Method::Get, Method::Post] {
            let status = carol.status(method, &used).await;
            assert_eq!(status, Status::NotFound, "{method} {used}");
        }
    }
    assert_eq!(carol.get("/api/groups").await, json!([]));
}

#[sqlx::test]
async fn sees_only_users_in_shared_groups(pool: PgPool) {
    let (group, [alice, _, carol]) = create_group(&pool).await;
    let dave = log_in(&pool, DAVE).await;
    let uri = format!("/api/user/{CAROL}");
    let expected = json!({ "username": "carol", "pfp_url": null });

    assert_eq!(carol.get(&uri).await, expected);
    assert_eq!(alice.get(&uri).await, expected);
    for path in [&uri, &format!("{uri}/pfp")] {
        let status = dave.status(Method::Get, path).await;
        assert_eq!(status, Status::Forbidden, "{path}");
    }

    let member = format!("/api/group/{group}/members/{CAROL}");
    let left = carol.status(Method::Delete, &member).await;
    assert_eq!(left, Status::NoContent);
    assert_eq!(alice.status(Method::Get, &uri).await, Status::Forbidden);
}

#[sqlx::test]
async fn stores_pfp(pool: PgPool) {
    let (group, [alice, bob, _]) = create_group(&pool).await;
    let user = format!("/api/user/{ALICE}");
    let uri = format!("{user}/pfp");
    assert_eq!(alice.status(Method::Get, &uri).await, Status::NotFound);

    for (content_type, size) in [
        (ContentType::JPEG, 1),
        (ContentType::WEBP, 1),
        (ContentType::PNG, MAX_PFP_BYTES),
    ] {
        let status = put_image(&alice, &uri, content_type.clone(), size).await;
        assert_eq!(status, Status::NoContent, "{content_type}");
        assert_image(&bob, &uri, content_type, size).await;
    }

    assert_eq!(bob.get(&user).await["pfp_url"], json!(uri));
    let members = bob.get(&format!("/api/group/{group}/members")).await;
    assert_eq!(members[0]["pfp_url"], json!(uri));

    let status = put_image(&bob, &uri, ContentType::PNG, 1).await;
    assert_eq!(status, Status::Forbidden, "changed another user's picture");
}

#[sqlx::test]
async fn stores_group_image(pool: PgPool) {
    let (group, [_, bob, carol]) = create_group(&pool).await;
    let uri = format!("/api/group/{group}");
    let image = format!("{uri}/image");
    assert_eq!(carol.status(Method::Get, &image).await, Status::NotFound);

    let size = MAX_GROUP_IMAGE_BYTES;
    let status = put_image(&bob, &format!("{uri}/pfp"), ContentType::PNG, size).await;
    assert_eq!(status, Status::NoContent);

    assert_image(&carol, &image, ContentType::PNG, size).await;
    assert_eq!(carol.get(&uri).await["image_url"], json!(image));
    assert_eq!(carol.get("/api/groups").await[0]["image_url"], json!(image));
}

#[sqlx::test]
async fn rejects_bad_images(pool: PgPool) {
    let (group, [alice, ..]) = create_group(&pool).await;

    for (uri, max) in [
        (format!("/api/user/{ALICE}/pfp"), MAX_PFP_BYTES),
        (format!("/api/group/{group}/pfp"), MAX_GROUP_IMAGE_BYTES),
    ] {
        for (content_type, size, expected) in [
            (ContentType::PNG, 0, Status::BadRequest),
            (ContentType::PNG, max + 1, Status::PayloadTooLarge),
            (ContentType::PNG, max * 3, Status::PayloadTooLarge),
            (ContentType::SVG, 1, Status::UnsupportedMediaType),
        ] {
            let status = put_image(&alice, &uri, content_type, size).await;
            assert_eq!(status, expected, "{uri} {size}");
        }
    }

    for uri in [
        format!("/api/user/{ALICE}/pfp"),
        format!("/api/group/{group}/image"),
    ] {
        assert_eq!(alice.status(Method::Get, &uri).await, Status::NotFound);
    }
}
