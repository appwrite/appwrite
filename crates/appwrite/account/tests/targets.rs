//! The push targets of the account: what registering, updating and deleting
//! one answers, the target rows it leaves and what it queues.

mod support;

use serde_json::{Value as Json, json};
use support::{ADA, CY, DEE, EVE, IPHONE, Stack, bearer, document, get, key, refused, remove_databases, send, stack};
use utopia_database::{PermissionType, Query, Value};

const PUSH: &str = "/v1/account/targets/push";

/// The sequence of the document `id` of `collection`.
async fn sequence(stack: &Stack, collection: &str, id: &str) -> String {
    stack.document(collection, id).await.sequence().map(utopia_database::value::to_text).unwrap_or_default()
}

/// A push target `id` of `user` holding the token `identifier`, registered
/// by `session` (none when empty), which the user may update and delete.
async fn target(stack: &Stack, id: &str, user: &str, session: &str, identifier: &str) {
    let owner = sequence(stack, "users", user).await;
    let mut fields = vec![
        ("userId", Value::from(user)),
        ("userInternalId", Value::from(owner.as_str())),
        ("providerType", Value::from("push")),
        ("identifier", Value::from(identifier)),
        ("expired", Value::Bool(false)),
    ];
    let registered;
    if !session.is_empty() {
        registered = sequence(stack, "sessions", session).await;
        fields.push(("sessionId", Value::from(session)));
        fields.push(("sessionInternalId", Value::from(registered.as_str())));
    }
    let mut target = document(id, &[&format!("user:{user}")], &fields);
    let mut permissions = target.permissions().unwrap_or_default();
    permissions.extend([format!("update(\"user:{user}\")"), format!("delete(\"user:{user}\")")]);
    target.put("$permissions", utopia_database::value::list(permissions.iter().map(|p| Value::from(p.as_str()))));
    stack.db.create_document("targets", target).await.unwrap();
}

/// A push provider `id` of kind `provider`, with its APNs `credentials` and `options`.
async fn provider(stack: &Stack, id: &str, provider: &str, enabled: bool, credentials: Json, options: Json) {
    let fields = [
        ("provider", Value::from(provider)),
        ("type", Value::from("push")),
        ("enabled", Value::Bool(enabled)),
        ("credentials", Value::from(credentials.to_string().as_str())),
        ("options", Value::from(options.to_string().as_str())),
    ];
    stack.db.create_document("providers", document(id, &[], &fields)).await.unwrap();
}

/// The targets of `user`, oldest first: each one's id, token and whether it expired.
async fn targets(stack: &Stack, user: &str) -> Vec<(String, String, bool)> {
    let queries = vec![Query::equal("userId", [user]), Query::order_asc("$sequence", None)];
    let found = stack.db.find("targets", queries, PermissionType::Read).await.unwrap();
    let text = |target: &utopia_database::Document, key: &str| {
        target.get(key).map(utopia_database::value::to_text).unwrap_or_default()
    };
    found
        .iter()
        .map(|target| (target.id().to_owned(), text(target, "identifier"), target.get("expired") == Some(&true.into())))
        .collect()
}

#[utopia_async::test]
async fn a_push_target_is_registered_once_per_session() {
    let stack = stack("target-create", "{}").await;
    get(&stack.platform, "/v1/account", &[ADA]).await;
    stack.cache.take_purged();

    let created =
        stack.send("POST", PUSH, &[ADA, IPHONE], json!({"targetId": "unique()", "identifier": "token-1"})).await;
    assert_eq!(created.status, 201, "{}", created.body);
    let id = created.body["$id"].as_str().unwrap().to_owned();
    assert!(id.len() == 20 && id != "unique()", "{id}");
    let expected = json!({
        "$id": id,
        "$createdAt": created.body["$createdAt"],
        "$updatedAt": created.body["$updatedAt"],
        "name": "Apple iPhone",
        "userId": "u1",
        "providerId": null,
        "providerType": "push",
        "identifier": "token-1",
        "expired": false,
    });
    assert_eq!(created.body, expected);
    let stored = stack.document("targets", &id).await;
    assert_eq!(stored.get("sessionId"), Some(&"s1".into()));
    assert_eq!(stored.get("sessionInternalId"), Some(&sequence(&stack, "sessions", "s1").await.as_str().into()));
    assert_eq!(stored.get("userInternalId"), Some(&sequence(&stack, "users", "u1").await.as_str().into()));
    assert_eq!(
        stored.permissions().unwrap_or_default(),
        ["read(\"user:u1\")", "update(\"user:u1\")", "delete(\"user:u1\")"]
    );
    assert!(stack.purged_user("u1"), "the user's cached document stays");
    let events = stack.events().await;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].0, format!("users.u1.targets.{id}.create"));
    assert_eq!(events[0].1["identifier"], "token-1");
    // PHP's audit resource (`target/response.$id`) has no placeholder to render: none is queued.
    assert_eq!(stack.audits().await, []);

    // The session registers a rotated token: its target takes it, under the ID it has.
    let rotated = stack.send("POST", PUSH, &[ADA], json!({"targetId": "second", "identifier": "token-2"})).await;
    assert_eq!(rotated.status, 201, "{}", rotated.body);
    assert_eq!((&rotated.body["$id"], &rotated.body["identifier"]), (&json!(id), &json!("token-2")));
    // No device is told apart from this request's user agent.
    assert_eq!(rotated.body["name"], " ");
    assert_eq!(targets(&stack, "u1").await, [(id.clone(), "token-2".to_owned(), false)]);

    // Of several targets of the session, the one that holds the token is the
    // one kept, else the oldest; the others expire.
    target(&stack, "extra", "u1", "s1", "token-3").await;
    target(&stack, "elsewhere", "u1", "s2", "token-4").await;
    let held = stack.send("POST", PUSH, &[ADA], json!({"targetId": "third", "identifier": "token-3"})).await;
    assert_eq!((held.status, &held.body["$id"]), (201, &json!("extra")));
    let all = [
        (id.clone(), "token-2".to_owned(), true),
        ("extra".to_owned(), "token-3".to_owned(), false),
        ("elsewhere".to_owned(), "token-4".to_owned(), false),
    ];
    assert_eq!(targets(&stack, "u1").await, all);
    let oldest = stack.send("POST", PUSH, &[ADA], json!({"targetId": "fourth", "identifier": "token-5"})).await;
    assert_eq!((oldest.status, &oldest.body["$id"], &oldest.body["expired"]), (201, &json!(id), &json!(false)));
    let all = [
        (id.clone(), "token-5".to_owned(), false),
        ("extra".to_owned(), "token-3".to_owned(), true),
        ("elsewhere".to_owned(), "token-4".to_owned(), false),
    ];
    assert_eq!(targets(&stack, "u1").await, all);

    // A JWT registers for the session it names.
    let jwt = bearer("u4", "s5");
    let body = json!({"targetId": "dee", "identifier": "token-dee"});
    let created = stack.send("POST", PUSH, &[("x-appwrite-jwt", &jwt)], body).await;
    assert_eq!((created.status, &created.body["$id"], &created.body["userId"]), (201, &json!("dee"), &json!("u4")));
    assert_eq!(stack.document("targets", "dee").await.get("sessionId"), Some(&"s5".into()));
    stack.events().await;
    stack.audits().await;

    // FAILURE: an ID or a token another target holds, the validators, a guest,
    // an impersonator and a key.
    let taken = stack.send("POST", PUSH, &[CY], json!({"targetId": "extra", "identifier": "token-cy"})).await;
    assert_eq!(refused(&taken), (409, "user_target_already_exists"));
    let held = stack.send("POST", PUSH, &[CY], json!({"targetId": "cy", "identifier": "token-dee"})).await;
    assert_eq!(refused(&held), (409, "user_target_already_exists"));
    assert!(targets(&stack, "u3").await.is_empty());
    let missing = stack.send("POST", PUSH, &[ADA], json!({"identifier": "token"})).await;
    assert_eq!(refused(&missing), (400, "general_argument_invalid"));
    assert_eq!(missing.body["message"], "Param \"targetId\" is not optional.");
    let missing = stack.send("POST", PUSH, &[ADA], json!({"targetId": "x"})).await;
    assert_eq!(missing.body["message"], "Param \"identifier\" is not optional.");
    for invalid in [
        json!({"targetId": "x", "identifier": ""}),
        json!({"targetId": "_x", "identifier": "token"}),
        json!({"targetId": "x", "identifier": "token", "environment": "staging"}),
        json!({"targetId": "x", "identifier": "token", "bundleId": "b".repeat(257)}),
    ] {
        let answer = stack.send("POST", PUSH, &[ADA], invalid.clone()).await;
        assert_eq!(refused(&answer), (400, "general_argument_invalid"), "{invalid}");
    }
    let guest = stack.send("POST", PUSH, &[], json!({"targetId": "x", "identifier": "token"})).await;
    assert_eq!(refused(&guest), (401, "general_unauthorized_scope"));
    let as_ada = [CY, ("x-appwrite-impersonate-user-id", "u1")];
    let impersonator = stack.send("POST", PUSH, &as_ada, json!({"targetId": "x", "identifier": "token"})).await;
    assert_eq!(refused(&impersonator), (403, "user_impersonation_read_only"));
    let key = key(&["targets.write"]);
    let keyed =
        stack.send("POST", PUSH, &[("x-appwrite-key", &key)], json!({"targetId": "x", "identifier": "token"})).await;
    // A key is no user: the target's permissions would name none, which the database refuses.
    assert_eq!(refused(&keyed), (500, "general_unknown"));
    assert!(stack.document("targets", "x").await.is_empty());
    assert!(stack.events().await.is_empty() && stack.audits().await.is_empty(), "a refused write left messages");
    remove_databases("target-create");
}

/// The providers the APNs routing chooses among: FCM, two APNs apps'
/// builds and a disabled one.
async fn providers(stack: &Stack) {
    provider(stack, "fcm", "fcm", true, json!({}), json!({})).await;
    provider(stack, "off", "apns", false, json!({"bundleId": "com.app"}), json!({})).await;
    provider(stack, "debug", "apns", true, json!({"bundleId": "com.app"}), json!({"sandbox": true})).await;
    let legacy = json!({"bundle": "com.app", "bundleId": "com.other"});
    provider(stack, "store", "apns", true, legacy, json!({"sandbox": false})).await;
}

#[utopia_async::test]
async fn a_push_target_goes_to_the_provider_of_its_app() {
    let stack = stack("target-route", "{}").await;
    providers(&stack).await;
    let register = async |who: (&'static str, &'static str), body: Json| {
        let answer = stack.send("POST", PUSH, &[who], body).await;
        assert_eq!(answer.status, 201, "{}", answer.body);
        let stored = stack.document("targets", answer.body["$id"].as_str().unwrap()).await;
        let internal = stored.get("providerInternalId").map(utopia_database::value::to_text).unwrap_or_default();
        (answer.body["$id"].as_str().unwrap().to_owned(), answer.body["providerId"].clone(), internal)
    };
    let (debug, store) = (sequence(&stack, "providers", "debug").await, sequence(&stack, "providers", "store").await);

    // No provider and no app: the default provider, which is none.
    let plain = register(ADA, json!({"targetId": "a1", "identifier": "ada-1"})).await;
    assert_eq!(plain, ("a1".to_owned(), Json::Null, String::new()));
    // The app's oldest enabled APNs provider adopts the session's providerless target.
    let routed = register(ADA, json!({"targetId": "a2", "identifier": "ada-2", "bundleId": "com.app"})).await;
    assert_eq!(routed, ("a1".to_owned(), json!("debug"), debug.clone()));
    // The environment picks the build, and a legacy `bundle` names the app.
    let body = json!({"targetId": "c1", "identifier": "cy-1", "bundleId": "com.app", "environment": "production"});
    assert_eq!(register(CY, body).await, ("c1".to_owned(), json!("store"), store));
    let body = json!({"targetId": "c2", "identifier": "cy-2", "bundleId": "com.other"});
    assert_eq!(register(CY, body).await, ("c2".to_owned(), Json::Null, String::new()));
    // A provider named outright is taken as given, even one that does not exist.
    let named = register(EVE, json!({"targetId": "e1", "identifier": "eve-1", "providerId": "fcm"})).await;
    assert_eq!(named, ("e1".to_owned(), json!("fcm"), sequence(&stack, "providers", "fcm").await));
    let body = json!({"targetId": "e2", "identifier": "eve-2", "providerId": "nowhere", "bundleId": "com.app"});
    assert_eq!(register(EVE, body).await, ("e2".to_owned(), json!("nowhere"), String::new()));

    // An update re-routes a target on no provider or on an APNs one, never one on another kind.
    let update = async |who: (&'static str, &'static str), id: &str, body: Json| {
        let answer = stack.send("PUT", &format!("/v1/account/targets/{id}/push"), &[who], body).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        answer.body["providerId"].clone()
    };
    let production = json!({"identifier": "ada-3", "bundleId": "com.app", "environment": "production"});
    assert_eq!(update(ADA, "a1", production).await, json!("store"));
    assert_eq!(update(CY, "c2", json!({"identifier": "cy-3", "bundleId": "com.app"})).await, json!("debug"));
    assert_eq!(update(CY, "c2", json!({"identifier": "cy-3", "bundleId": "com.none"})).await, json!("debug"));
    assert_eq!(update(EVE, "e1", json!({"identifier": "eve-3", "bundleId": "com.app"})).await, json!("fcm"));
    assert_eq!(stack.document("targets", "c2").await.get("providerInternalId"), Some(&debug.as_str().into()));
    remove_databases("target-route");
}

#[utopia_async::test]
async fn a_push_target_takes_a_new_token() {
    let stack = stack("target-update", "{}").await;
    target(&stack, "t1", "u1", "s1", "token-1").await;
    target(&stack, "t3", "u3", "s4", "token-cy").await;
    let mut expired = utopia_database::Document::default();
    expired.put("expired", Value::Bool(true));
    stack.db.update_document("targets", "t1", expired).await.unwrap();
    get(&stack.platform, "/v1/account", &[ADA]).await;
    stack.cache.take_purged();

    let updated =
        stack.send("PUT", "/v1/account/targets/t1/push", &[ADA, IPHONE], json!({"identifier": "token-2"})).await;
    assert_eq!(updated.status, 200, "{}", updated.body);
    let body = &updated.body;
    assert_eq!((&body["$id"], &body["identifier"], &body["expired"]), (&json!("t1"), &json!("token-2"), &json!(false)));
    assert_eq!(
        (&body["name"], &body["userId"], &body["providerId"]),
        (&json!("Apple iPhone"), &json!("u1"), &json!(null))
    );
    assert_eq!(stack.document("targets", "t1").await.get("identifier"), Some(&"token-2".into()));
    assert!(stack.purged_user("u1"), "the user's cached document stays");
    let events = stack.events().await;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!((events[0].0.as_str(), &events[0].1["identifier"]), ("users.u1.targets.t1.update", &json!("token-2")));
    // As for the creation, PHP's audit resource renders nothing: none is queued.
    assert_eq!(stack.audits().await, []);

    // `"0"` is no token to PHP: the target keeps its own.
    let kept = stack.send("PUT", "/v1/account/targets/t1/push", &[ADA], json!({"identifier": "0"})).await;
    assert_eq!((kept.status, &kept.body["identifier"], &kept.body["name"]), (200, &json!("token-2"), &json!(" ")));
    let jwt = bearer("u1", "s1");
    let by_jwt = stack
        .send("PUT", "/v1/account/targets/t1/push", &[("x-appwrite-jwt", &jwt)], json!({"identifier": "token-3"}))
        .await;
    assert_eq!((by_jwt.status, &by_jwt.body["identifier"]), (200, &json!("token-3")));
    stack.events().await;
    stack.audits().await;

    // FAILURE: another user's target, none, a token another target holds,
    // the validators, a guest, an impersonator and a key.
    for id in ["t3", "missing"] {
        let answer =
            stack.send("PUT", &format!("/v1/account/targets/{id}/push"), &[ADA], json!({"identifier": "x"})).await;
        assert_eq!(refused(&answer), (404, "user_target_not_found"), "{id}");
    }
    let held = stack.send("PUT", "/v1/account/targets/t1/push", &[ADA], json!({"identifier": "token-cy"})).await;
    assert_eq!(refused(&held), (409, "user_target_already_exists"));
    let missing = stack.send("PUT", "/v1/account/targets/t1/push", &[ADA], json!({})).await;
    assert_eq!(refused(&missing), (400, "general_argument_invalid"));
    assert_eq!(missing.body["message"], "Param \"identifier\" is not optional.");
    let invalid = json!({"identifier": "x", "environment": "staging"});
    let invalid = stack.send("PUT", "/v1/account/targets/t1/push", &[ADA], invalid).await;
    assert_eq!(refused(&invalid), (400, "general_argument_invalid"));
    let guest = stack.send("PUT", "/v1/account/targets/t1/push", &[], json!({"identifier": "x"})).await;
    assert_eq!(refused(&guest), (401, "general_unauthorized_scope"));
    let as_ada = [CY, ("x-appwrite-impersonate-user-id", "u1")];
    let impersonator = stack.send("PUT", "/v1/account/targets/t1/push", &as_ada, json!({"identifier": "x"})).await;
    assert_eq!(refused(&impersonator), (403, "user_impersonation_read_only"));
    let key = key(&["targets.write"]);
    let keyed =
        stack.send("PUT", "/v1/account/targets/t1/push", &[("x-appwrite-key", &key)], json!({"identifier": "x"})).await;
    assert_eq!(refused(&keyed), (404, "user_target_not_found"));
    assert_eq!(stack.document("targets", "t1").await.get("identifier"), Some(&"token-3".into()));
    assert!(stack.events().await.is_empty() && stack.audits().await.is_empty(), "a refused write left messages");
    remove_databases("target-update");
}

#[utopia_async::test]
async fn a_push_target_is_deleted_by_its_user_alone() {
    let stack = stack("target-delete", "{}").await;
    target(&stack, "t1", "u1", "s1", "token-1").await;
    target(&stack, "t2", "u1", "", "token-2").await;
    target(&stack, "t3", "u3", "s4", "token-cy").await;
    get(&stack.platform, "/v1/account", &[ADA]).await;
    stack.cache.take_purged();

    let deleted = send(&stack.platform, "DELETE", "/v1/account/targets/t1/push", &[ADA]).await;
    assert_eq!((deleted.status, &deleted.body), (204, &Json::Null));
    assert!(stack.document("targets", "t1").await.is_empty());
    assert!(stack.purged_user("u1"), "the user's cached document stays");
    let deletes = stack.deletes().await;
    assert_eq!(deletes.len(), 1, "{deletes:?}");
    assert_eq!((deletes[0].0.as_str(), &deletes[0].1["$id"]), ("target", &json!("t1")));
    assert_eq!(deletes[0].1["providerType"], "push");
    let events = stack.events().await;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].0, "users.u1.targets.t1.delete");
    assert_eq!((&events[0].1["$id"], &events[0].1["identifier"]), (&json!("t1"), &json!("token-1")));
    assert_eq!(stack.audits().await, [("target.delete".to_owned(), "target/t1".to_owned(), "u1".to_owned())]);

    let jwt = bearer("u1", "s1");
    let by_jwt = send(&stack.platform, "DELETE", "/v1/account/targets/t2/push", &[("x-appwrite-jwt", &jwt)]).await;
    assert_eq!(by_jwt.status, 204, "{}", by_jwt.body);
    assert!(stack.document("targets", "t2").await.is_empty());
    stack.events().await;
    stack.audits().await;
    stack.deletes().await;

    // FAILURE: another user's target, none, a guest, an impersonator and a key.
    for id in ["t3", "missing"] {
        let answer = send(&stack.platform, "DELETE", &format!("/v1/account/targets/{id}/push"), &[ADA]).await;
        assert_eq!(refused(&answer), (404, "user_target_not_found"), "{id}");
    }
    let guest = send(&stack.platform, "DELETE", "/v1/account/targets/t3/push", &[]).await;
    assert_eq!(refused(&guest), (401, "general_unauthorized_scope"));
    let as_cy = [DEE, ("x-appwrite-impersonate-user-id", "u3")];
    let not_impersonating = send(&stack.platform, "DELETE", "/v1/account/targets/t3/push", &as_cy).await;
    assert_eq!(refused(&not_impersonating), (404, "user_target_not_found"));
    let as_ada = [CY, ("x-appwrite-impersonate-user-id", "u1")];
    let impersonator = send(&stack.platform, "DELETE", "/v1/account/targets/t3/push", &as_ada).await;
    assert_eq!(refused(&impersonator), (403, "user_impersonation_read_only"));
    let key = key(&["targets.write"]);
    let keyed = send(&stack.platform, "DELETE", "/v1/account/targets/t3/push", &[("x-appwrite-key", &key)]).await;
    assert_eq!(refused(&keyed), (404, "user_target_not_found"));
    assert!(!stack.document("targets", "t3").await.is_empty());
    assert!(stack.events().await.is_empty() && stack.deletes().await.is_empty(), "a refused delete left messages");
    remove_databases("target-delete");
}
