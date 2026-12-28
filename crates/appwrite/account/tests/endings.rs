//! The Account writes that end something: the account, its standing or its
//! sessions. What each answers, the cookies it deletes, the rows it removes
//! and what it leaves on Redis for the workers.

mod support;

use serde_json::{Value as Json, json};
use support::{
    ADA, ADMIN, CY, DEE, EVE, Stack, bearer, deleted_cookies, document, get, key, messages, refused, remove_databases,
    send, session, stack,
};
use utopia_database::{Document, Query, Value};

/// The `Set-Cookie` and `X-Fallback-Cookies` headers of an answer.
fn cookies(answer: &support::Answer) -> (Option<&str>, Option<&str>) {
    (answer.headers.get("set-cookie").map(String::as_str), answer.headers.get("x-fallback-cookies").map(String::as_str))
}

/// The sequence of user `id`.
async fn sequence(stack: &Stack, id: &str) -> String {
    stack.document("users", id).await.sequence().map(utopia_database::value::to_text).unwrap_or_default()
}

/// A presence of the user with `sequence`.
async fn presence(stack: &Stack, id: &str, sequence: &str) {
    let fields = [("userInternalId", Value::from(sequence))];
    stack.db.create_document("presenceLogs", document(id, &["any"], &fields)).await.unwrap();
}

/// The users the MQTT brokers were asked to drop since the last call.
fn revoked(stack: &Stack) -> Vec<String> {
    let revoked = messages(&stack.sent, "PUBLISH", "mqtt");
    stack.sent.lock().unwrap().retain(|args| args.get(1).is_none_or(|key| key != "mqtt"));
    revoked.iter().map(|message| message["userId"].as_str().unwrap_or_default().to_owned()).collect()
}

async fn exists(stack: &Stack, collection: &str, id: &str) -> bool {
    !stack.document(collection, id).await.is_empty()
}

#[utopia_async::test]
async fn the_account_is_deleted_with_what_it_owns() {
    let stack = stack("delete", "{}").await;
    let ada = sequence(&stack, "u1").await;
    presence(&stack, "p1", &ada).await;
    let target = [("userId", Value::from("u1")), ("userInternalId", Value::from(ada.as_str()))];
    stack.db.create_document("targets", document("t1", &["user:u1"], &target)).await.unwrap();
    get(&stack.platform, "/v1/account", &[ADA]).await;
    stack.cache.take_purged();
    stack.events().await;

    let deleted = send(&stack.platform, "DELETE", "/v1/account", &[ADA]).await;
    assert_eq!((deleted.status, &deleted.body), (204, &Json::Null));
    // PHP deletes no cookie here: the session they name is gone all the same.
    assert_eq!(cookies(&deleted), (None, None));
    for (collection, id) in
        [("users", "u1"), ("sessions", "s1"), ("sessions", "s2"), ("identities", "i1"), ("targets", "t1")]
    {
        assert!(!exists(&stack, collection, id).await, "{collection} {id} stays");
    }
    assert!(!exists(&stack, "presenceLogs", "p1").await, "the presence stays");
    for (collection, id) in [("users", "u3"), ("sessions", "s3"), ("sessions", "s4"), ("identities", "i2")] {
        assert!(exists(&stack, collection, id).await, "{collection} {id} is gone");
    }
    assert!(stack.purged_user("u1"), "the user's cached document stays");
    assert_eq!(refused(&get(&stack.platform, "/v1/account", &[ADA]).await), (401, "general_unauthorized_scope"));

    let deletes = stack.deletes().await;
    assert_eq!(deletes.len(), 1, "{deletes:?}");
    assert_eq!(deletes[0].0, "document");
    assert_eq!((&deletes[0].1["$id"], &deletes[0].1["$collection"]), (&json!("u1"), &json!("users")));
    assert_eq!(deletes[0].1["$sequence"], json!(ada));
    // PHP's route carries no `event` label: only the presence's deletion is told.
    let events = stack.events().await;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!((events[0].0.as_str(), &events[0].1["$id"]), ("presences.p1.delete", &json!("p1")));
    assert_eq!(stack.audits().await, [("user.delete".to_owned(), "user/u1".to_owned(), "u1".to_owned())]);
    assert_eq!(revoked(&stack), ["u1"]);

    // A JWT deletes its user too.
    let jwt = bearer("u5", "s6");
    let deleted = send(&stack.platform, "DELETE", "/v1/account", &[("x-appwrite-jwt", &jwt)]).await;
    assert_eq!(deleted.status, 204, "{}", deleted.body);
    assert!(!exists(&stack, "users", "u5").await && !exists(&stack, "sessions", "s6").await);
    // The Console's own account, on the platform's database.
    let console = [("x-appwrite-project", "console"), ADMIN];
    let deleted = send(&stack.platform, "DELETE", "/v1/account", &console).await;
    assert_eq!(deleted.status, 204, "{}", deleted.body);
    assert_eq!(refused(&get(&stack.platform, "/v1/account", &console).await), (401, "general_unauthorized_scope"));
    stack.events().await;
    stack.audits().await;
    stack.deletes().await;

    // FAILURE: a guest, an impersonator and a key, which is no user.
    let guest = send(&stack.platform, "DELETE", "/v1/account", &[]).await;
    assert_eq!(refused(&guest), (401, "general_unauthorized_scope"));
    let as_dee = [CY, ("x-appwrite-impersonate-user-id", "u4")];
    let impersonator = send(&stack.platform, "DELETE", "/v1/account", &as_dee).await;
    assert_eq!(refused(&impersonator), (403, "user_impersonation_read_only"));
    let key = key(&["account"]);
    let keyed = send(&stack.platform, "DELETE", "/v1/account", &[("x-appwrite-key", &key)]).await;
    assert_eq!(refused(&keyed), (404, "user_not_found"));
    assert!(exists(&stack, "users", "u4").await && exists(&stack, "users", "u3").await);
    assert!(stack.events().await.is_empty() && stack.deletes().await.is_empty(), "a refused delete left messages");
    remove_databases("delete");
}

#[utopia_async::test]
async fn the_account_blocks_itself() {
    let stack = stack("status", "{}").await;
    let ada = sequence(&stack, "u1").await;
    presence(&stack, "p1", &ada).await;
    get(&stack.platform, "/v1/account", &[ADA]).await;
    stack.cache.take_purged();
    stack.events().await;

    let blocked = send(&stack.platform, "PATCH", "/v1/account/status", &[ADA]).await;
    assert_eq!(blocked.status, 200, "{}", blocked.body);
    assert_eq!((&blocked.body["$id"], &blocked.body["status"]), (&json!("u1"), &json!(false)));
    assert!(blocked.body["targets"].is_array() && blocked.body.get("password").is_none(), "{}", blocked.body);
    // `localhost` takes no cookie domain and verifies no origin.
    assert_eq!(cookies(&blocked), (Some(deleted_cookies("a_session_p1", "").as_str()), Some("[]")));
    assert_eq!(stack.document("users", "u1").await.get("status"), Some(&Value::Bool(false)));
    assert!(exists(&stack, "sessions", "s1").await, "blocking deletes no session");
    assert!(!exists(&stack, "presenceLogs", "p1").await, "the presence stays");
    assert!(stack.purged_user("u1"), "the user's cached document stays");
    assert_eq!(refused(&get(&stack.platform, "/v1/account", &[ADA]).await), (403, "user_blocked"));

    let events = stack.events().await;
    let user_events: Vec<_> = events.iter().filter(|(event, _)| event.starts_with("users.")).collect();
    assert_eq!(user_events.len(), 1, "{events:?}");
    assert_eq!(user_events[0].0, "users.u1.update.status");
    assert_eq!((&user_events[0].1["$id"], &user_events[0].1["status"]), (&json!("u1"), &json!(false)));
    assert_eq!(stack.audits().await, [("user.update".to_owned(), "user/u1".to_owned(), "u1".to_owned())]);
    assert_eq!(revoked(&stack), ["u1"]);

    // An origin on the host's registrable domain is verified: no fallback to
    // reset, and the cookies are the host's.
    let project = stack.console.find_one("projects", vec![Query::equal("$id", ["p1"])]).await.unwrap();
    let project = project.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let rule = [
        ("domain", Value::from("app.example.com")),
        ("projectId", Value::from("p1")),
        ("projectInternalId", Value::from(project.as_str())),
    ];
    stack.console.create_document("rules", document("r1", &[], &rule)).await.unwrap();
    // The event carries the whole account, also when the answer has an older format.
    let site = [
        EVE,
        ("host", "api.example.com"),
        ("origin", "http://app.example.com"),
        ("x-appwrite-response-format", "1.8.0"),
    ];
    let blocked = send(&stack.platform, "PATCH", "/v1/account/status", &site).await;
    let events = stack.events().await;
    let event = &events.iter().find(|(event, _)| event == "users.u5.update.status").unwrap().1;
    assert!(event.get("impersonator").is_some() && blocked.body.get("impersonator").is_none(), "{event}");
    assert_eq!(blocked.status, 200, "{}", blocked.body);
    let expected = deleted_cookies("a_session_p1", "; domain=.api.example.com");
    assert_eq!(cookies(&blocked), (Some(expected.as_str()), None));
    // A JWT carries no cookie, and the session cookies are deleted all the same.
    // An IP address takes no cookie domain either.
    let jwt = bearer("u4", "s5");
    let by_address = [("x-appwrite-jwt", jwt.as_str()), ("host", "127.0.0.1")];
    let blocked = send(&stack.platform, "PATCH", "/v1/account/status", &by_address).await;
    assert_eq!(blocked.status, 200, "{}", blocked.body);
    assert_eq!(cookies(&blocked), (Some(deleted_cookies("a_session_p1", "").as_str()), Some("[]")));
    assert_eq!(stack.document("users", "u4").await.get("status"), Some(&Value::Bool(false)));
    // The Console's own account deletes the console's cookies.
    let console = [("x-appwrite-project", "console"), ADMIN];
    let blocked = send(&stack.platform, "PATCH", "/v1/account/status", &console).await;
    assert_eq!(blocked.status, 200, "{}", blocked.body);
    assert_eq!(cookies(&blocked), (Some(deleted_cookies("a_session_console", "").as_str()), Some("[]")));
    stack.events().await;
    stack.audits().await;

    // FAILURE: a guest, an impersonator and a key.
    let guest = send(&stack.platform, "PATCH", "/v1/account/status", &[]).await;
    assert_eq!(refused(&guest), (401, "general_unauthorized_scope"));
    assert_eq!(cookies(&guest), (None, None));
    let as_ada = [CY, ("x-appwrite-impersonate-user-id", "u1")];
    let impersonator = send(&stack.platform, "PATCH", "/v1/account/status", &as_ada).await;
    assert_eq!(refused(&impersonator), (403, "user_impersonation_read_only"));
    let key = key(&["account"]);
    let keyed = send(&stack.platform, "PATCH", "/v1/account/status", &[("x-appwrite-key", &key)]).await;
    assert_eq!(refused(&keyed), (404, "user_not_found"));
    assert_eq!(stack.document("users", "u3").await.get("status"), None);
    assert!(stack.events().await.is_empty() && stack.audits().await.is_empty(), "a refused write left messages");
    remove_databases("status");
}

/// Puts Ada's session `s1` on device `d1`, as its `deviceId` names it.
async fn on_device(stack: &Stack) {
    let mut updates = Document::default();
    updates.put("deviceId", Value::from("d1"));
    stack.db.update_document("sessions", "s1", updates).await.unwrap();
}

#[utopia_async::test]
async fn a_session_is_deleted() {
    let stack = stack("session", "{}").await;
    on_device(&stack).await;
    get(&stack.platform, "/v1/account", &[ADA]).await;
    stack.cache.take_purged();

    // Another session of Ada's: the request does not carry its secret.
    let deleted = send(&stack.platform, "DELETE", "/v1/account/sessions/s2", &[ADA]).await;
    assert_eq!((deleted.status, &deleted.body), (204, &Json::Null));
    assert_eq!(cookies(&deleted), (None, None));
    assert!(!exists(&stack, "sessions", "s2").await && exists(&stack, "sessions", "s1").await);
    assert_eq!(stack.document("devices", "d1").await.get("activeSessionId"), Some(&"s1".into()));
    assert!(stack.purged_user("u1"), "the user's cached document stays");
    let events = stack.events().await;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].0, "users.u1.sessions.s2.delete");
    let payload = &events[0].1;
    assert_eq!((&payload["$id"], &payload["userId"], &payload["current"]), (&json!("s2"), &json!("u1"), &json!(false)));
    assert_eq!((&payload["userName"], &payload["countryName"]), (&json!("Ada"), &json!("")));
    // Realtime leaves the session's secrets out.
    for hidden in ["secret", "providerAccessToken", "providerRefreshToken"] {
        assert!(payload.get(hidden).is_none(), "{hidden}: {payload}");
    }
    let deletes = stack.deletes().await;
    assert_eq!(deletes.len(), 1, "{deletes:?}");
    assert_eq!((deletes[0].0.as_str(), &deletes[0].1["$id"]), ("session_targets", &json!("s2")));
    assert_eq!(stack.audits().await, [("session.delete".to_owned(), "user/u1".to_owned(), "u1".to_owned())]);
    assert_eq!(revoked(&stack), ["u1"]);
    // The limit is kept per route and IP.
    let counted = stack
        .sent
        .lock()
        .unwrap()
        .iter()
        .any(|args| args.iter().any(|arg| arg.contains("url:/v1/account/sessions/:sessionId,ip:")));
    assert!(counted, "the deletion was not counted");

    // FAILURE: a session that is not the caller's, and one that does not exist.
    for id in ["s3", "missing"] {
        let answer = send(&stack.platform, "DELETE", &format!("/v1/account/sessions/{id}"), &[ADA]).await;
        assert_eq!(refused(&answer), (404, "user_session_not_found"), "{id}");
    }
    assert!(exists(&stack, "sessions", "s3").await);
    assert!(stack.events().await.is_empty() && stack.deletes().await.is_empty());
    stack.audits().await;

    // The session the request runs on: its cookies go, and the device it was
    // active on is left with no active session.
    let deleted = send(&stack.platform, "DELETE", "/v1/account/sessions/current", &[ADA]).await;
    assert_eq!(deleted.status, 204, "{}", deleted.body);
    assert_eq!(cookies(&deleted), (Some(deleted_cookies("a_session_p1", "").as_str()), Some("[]")));
    assert!(!exists(&stack, "sessions", "s1").await);
    let device = stack.document("devices", "d1").await;
    assert_eq!(
        (device.get("activeSessionId"), device.get("activeSessionInternalId")),
        (Some(&"".into()), Some(&"".into()))
    );
    let events = stack.events().await;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].0, "users.u1.sessions.s1.delete");
    assert_eq!((&events[0].1["current"], &events[0].1["countryName"]), (&json!(true), &json!("United States")));
    assert_eq!(refused(&get(&stack.platform, "/v1/account", &[ADA]).await), (401, "general_unauthorized_scope"));
    stack.audits().await;
    stack.deletes().await;

    // A JWT names its session without carrying its secret: no cookie to delete.
    let jwt = bearer("u5", "s6");
    let deleted = send(&stack.platform, "DELETE", "/v1/account/sessions/current", &[("x-appwrite-jwt", &jwt)]).await;
    assert_eq!(deleted.status, 204, "{}", deleted.body);
    assert_eq!(cookies(&deleted), (None, None));
    assert!(!exists(&stack, "sessions", "s6").await);
    // The Console's own session, by its cookie.
    let console = [("x-appwrite-project", "console"), ADMIN];
    let deleted = send(&stack.platform, "DELETE", "/v1/account/sessions/current", &console).await;
    assert_eq!(deleted.status, 204, "{}", deleted.body);
    assert_eq!(cookies(&deleted), (Some(deleted_cookies("a_session_console", "").as_str()), Some("[]")));
    stack.events().await;
    stack.audits().await;
    stack.deletes().await;

    // FAILURE: a guest and a key, which has no session.
    let guest = send(&stack.platform, "DELETE", "/v1/account/sessions/current", &[]).await;
    assert_eq!(refused(&guest), (401, "general_unauthorized_scope"));
    let key = key(&["account"]);
    let keyed = send(&stack.platform, "DELETE", "/v1/account/sessions/current", &[("x-appwrite-key", &key)]).await;
    assert_eq!(refused(&keyed), (404, "user_session_not_found"));
    let long = send(&stack.platform, "DELETE", &format!("/v1/account/sessions/{}", "a".repeat(37)), &[DEE]).await;
    assert_eq!(refused(&long), (400, "general_argument_invalid"));
    assert!(stack.events().await.is_empty() && stack.deletes().await.is_empty());
    remove_databases("session");
}

#[utopia_async::test]
async fn an_impersonator_finds_their_own_session_alone() {
    let stack = stack("session-impersonator", "{}").await;
    let as_ada = [CY, ("x-appwrite-impersonate-user-id", "u1")];
    // The target's sessions are not the impersonator's to delete.
    let other = send(&stack.platform, "DELETE", "/v1/account/sessions/s1", &as_ada).await;
    assert_eq!(refused(&other), (404, "user_session_not_found"));
    // Their own is found, but the request holds the target's roles, which may not delete it.
    let own = send(&stack.platform, "DELETE", "/v1/account/sessions/current", &as_ada).await;
    assert_eq!(refused(&own), (401, "user_unauthorized"));
    assert!(exists(&stack, "sessions", "s4").await && exists(&stack, "sessions", "s1").await);
    remove_databases("session-impersonator");
}

#[utopia_async::test]
async fn every_session_is_deleted_or_every_other_one() {
    let stack = stack("sessions", "{}").await;
    let cy = sequence(&stack, "u3").await;
    stack.db.create_document("sessions", session("s9", "u3", &cy, &[("secret", Value::from("other"))])).await.unwrap();
    get(&stack.platform, "/v1/account", &[ADA]).await;
    stack.cache.take_purged();

    // Every session: the fallback is reset for each, the cookies deleted for
    // the one the request carries, which is the event's.
    let deleted = send(&stack.platform, "DELETE", "/v1/account/sessions", &[ADA]).await;
    assert_eq!((deleted.status, &deleted.body), (204, &Json::Null));
    assert_eq!(cookies(&deleted), (Some(deleted_cookies("a_session_p1", "").as_str()), Some("[], []")));
    assert!(!exists(&stack, "sessions", "s1").await && !exists(&stack, "sessions", "s2").await);
    assert!(stack.purged_user("u1"), "the user's cached document stays");
    let events = stack.events().await;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].0, "users.u1.sessions.s1.delete");
    let payload = &events[0].1;
    assert_eq!(
        (&payload["$id"], &payload["current"], &payload["userName"]),
        (&json!("s1"), &json!(true), &json!("Ada"))
    );
    assert_eq!(payload["countryName"], "United States");
    assert!(payload.get("secret").is_none(), "{payload}");
    let deletes = stack.deletes().await;
    assert_eq!(deletes.len(), 1, "{deletes:?}");
    assert_eq!((deletes[0].0.as_str(), &deletes[0].1["$id"]), ("session_targets", &json!("s1")));
    assert_eq!(stack.audits().await, [("session.delete".to_owned(), "user/u1".to_owned(), "u1".to_owned())]);
    assert_eq!(revoked(&stack), ["u1"]);

    // Every other session: the caller stays signed in, and nothing is its event.
    let others = stack.send("DELETE", "/v1/account/sessions", &[CY], json!({"current": false})).await;
    assert_eq!(others.status, 204, "{}", others.body);
    assert_eq!(cookies(&others), (None, None));
    assert!(exists(&stack, "sessions", "s4").await && !exists(&stack, "sessions", "s9").await);
    assert_eq!(get(&stack.platform, "/v1/account", &[CY]).await.status, 200);
    assert!(stack.events().await.is_empty() && stack.deletes().await.is_empty());
    assert_eq!(stack.audits().await, [("session.delete".to_owned(), "user/u3".to_owned(), "u3".to_owned())]);

    // A JWT's session is the one kept; deleted with the rest, it has no cookie
    // to delete and no event, but the fallback is reset.
    let jwt = bearer("u5", "s6");
    let kept =
        stack.send("DELETE", "/v1/account/sessions", &[("x-appwrite-jwt", &jwt)], json!({"current": false})).await;
    assert_eq!(kept.status, 204, "{}", kept.body);
    assert!(exists(&stack, "sessions", "s6").await);
    let deleted = send(&stack.platform, "DELETE", "/v1/account/sessions", &[("x-appwrite-jwt", &jwt)]).await;
    assert_eq!(deleted.status, 204, "{}", deleted.body);
    assert_eq!(cookies(&deleted), (None, Some("[]")));
    assert!(!exists(&stack, "sessions", "s6").await);
    assert!(stack.events().await.is_empty() && stack.deletes().await.is_empty());
    stack.audits().await;

    // A key has no session: none to keep is refused, and all of none is done.
    let key = key(&["account"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let none = stack.send("DELETE", "/v1/account/sessions", &keyed, json!({"current": false})).await;
    assert_eq!(refused(&none), (404, "user_session_not_found"));
    let all = send(&stack.platform, "DELETE", "/v1/account/sessions", &keyed).await;
    assert_eq!(all.status, 204, "{}", all.body);

    // FAILURE: a `current` that is no boolean, and a guest.
    let invalid = stack.send("DELETE", "/v1/account/sessions", &[DEE], json!({"current": "no"})).await;
    assert_eq!(refused(&invalid), (400, "general_argument_invalid"));
    let guest = send(&stack.platform, "DELETE", "/v1/account/sessions", &[]).await;
    assert_eq!(refused(&guest), (401, "general_unauthorized_scope"));
    assert!(exists(&stack, "sessions", "s5").await && exists(&stack, "sessions", "s4").await);
    remove_databases("sessions");
}
