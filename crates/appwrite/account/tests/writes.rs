//! The Account writes: what each answers, the document it changes, the
//! audit and the event it leaves on Redis, and the cache it purges.

mod support;

use appwrite_account::Account;
use appwrite_core::auth::jwt;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::Module;
use appwrite_core::validators::CustomId;
use serde_json::{Value as Json, json};
use support::{
    ADA, ADMIN, Answer, CY, DEE, EVE, OPENSSL_KEY, Stack, get, key, messages, refused, remove_databases, send, stack,
    stack_configured,
};
use utopia_database::{Document, Query, Value};
use utopia_validators::object::Validator;

#[utopia_async::test]
async fn the_name_is_updated() {
    let stack = stack("name", "{}").await;
    assert_eq!(get(&stack.platform, "/v1/account", &[ADA]).await.body["name"], "Ada");
    stack.cache.take_purged();

    let answer = stack.send("PATCH", "/v1/account/name", &[ADA], json!({"name": "Ada L."})).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!((&answer.body["$id"], &answer.body["name"]), (&json!("u1"), &json!("Ada L.")));
    assert_eq!(answer.body["impersonatorUserId"], json!(null));
    assert!(answer.body["targets"].is_array() && answer.body.get("password").is_none(), "{}", answer.body);
    assert_eq!(stack.document("users", "u1").await.get("name"), Some(&"Ada L.".into()));
    assert!(stack.purged_user("u1"), "the user's cached document stays");
    assert_eq!(get(&stack.platform, "/v1/account", &[ADA]).await.body["name"], "Ada L.");

    let events = stack.events().await;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].0, "users.u1.update.name");
    assert_eq!((&events[0].1["$id"], &events[0].1["name"]), (&json!("u1"), &json!("Ada L.")));
    // The audit names the actor as renamed, on the host the request named.
    let audits = stack.audit_messages().await;
    assert_eq!(audits.len(), 1, "{audits:?}");
    assert_eq!((&audits[0]["event"], &audits[0]["resource"]), (&json!("user.update"), &json!("user/u1")));
    assert_eq!((&audits[0]["user"]["$id"], &audits[0]["user"]["name"]), (&json!("u1"), &json!("Ada L.")));
    assert_eq!(audits[0]["hostname"], "localhost");
    assert!(audits[0].get("payload").is_none(), "{}", audits[0]);

    // The same name again changes nothing, so `$updatedAt` stays, as PHP's
    // update does since utopia-php/database 10.4.1.
    let same = stack.send("PATCH", "/v1/account/name", &[ADA], json!({"name": "Ada L."})).await;
    assert_eq!(same.status, 200, "{}", same.body);
    assert_eq!(same.body["$updatedAt"], answer.body["$updatedAt"]);
    assert_eq!((stack.events().await.len(), stack.audits().await.len()), (1, 1));

    // FAILURE: the validator's errors, a guest and an impersonator.
    let missing = stack.send("PATCH", "/v1/account/name", &[ADA], json!({})).await;
    assert_eq!(refused(&missing), (400, "general_argument_invalid"));
    assert_eq!(missing.body["message"], "Param \"name\" is not optional.");
    let long = stack.send("PATCH", "/v1/account/name", &[ADA], json!({"name": "a".repeat(129)})).await;
    assert_eq!(refused(&long), (400, "general_argument_invalid"));
    let guest = stack.send("PATCH", "/v1/account/name", &[], json!({"name": "Guest"})).await;
    assert_eq!(refused(&guest), (401, "general_unauthorized_scope"));
    let as_ada = [CY, ("x-appwrite-impersonate-user-id", "u1")];
    let impersonator = stack.send("PATCH", "/v1/account/name", &as_ada, json!({"name": "Cy"})).await;
    assert_eq!(refused(&impersonator), (403, "user_impersonation_read_only"));
    assert_eq!(stack.document("users", "u1").await.get("name"), Some(&"Ada L.".into()));
    assert!(stack.events().await.is_empty() && stack.audits().await.is_empty(), "a refused write left messages");
    remove_databases("name");
}

#[utopia_async::test]
async fn the_preferences_are_replaced() {
    let stack = stack("prefs", "{}").await;
    assert_eq!(get(&stack.platform, "/v1/account/prefs", &[ADA]).await.body, json!({"theme": "dark"}));
    stack.cache.take_purged();

    let prefs = json!({"language": "en", "nested": {"a": [1, 2]}});
    let answer = stack.send("PATCH", "/v1/account/prefs", &[ADA], json!({"prefs": prefs})).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!((&answer.body["$id"], &answer.body["prefs"]), (&json!("u1"), &prefs));
    assert!(stack.purged_user("u1"), "the user's cached document stays");
    assert_eq!(get(&stack.platform, "/v1/account/prefs", &[ADA]).await.body, prefs);

    let events = stack.events().await;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!((events[0].0.as_str(), &events[0].1["prefs"]), ("users.u1.update.prefs", &prefs));
    assert_eq!(stack.audits().await, [("user.update".to_owned(), "user/u1".to_owned(), "u1".to_owned())]);

    let emptied = stack.send("PATCH", "/v1/account/prefs", &[ADA], json!({"prefs": {}})).await;
    assert_eq!((emptied.status, &emptied.body["prefs"]), (200, &json!({})), "{}", emptied.body);

    let invalid = stack.send("PATCH", "/v1/account/prefs", &[ADA], json!({"prefs": "dark"})).await;
    assert_eq!(refused(&invalid), (400, "general_argument_invalid"));
    let missing = stack.send("PATCH", "/v1/account/prefs", &[ADA], json!({})).await;
    assert_eq!(missing.body["message"], "Param \"prefs\" is not optional.");
    remove_databases("prefs");
}

/// The four actions that inject `requestTimestamp` in PHP refuse a malformed header after the
/// parameters and before a rule of their own.
#[utopia_async::test]
async fn a_malformed_timestamp_is_refused_after_the_params_and_before_the_action() {
    let stack = stack("request_timestamp", "{}").await;
    let malformed = ("x-appwrite-timestamp", "not-a-date");
    let change = json!({"email": "new@example.com", "password": "new-password"});
    for (method, target, user, body) in [
        ("PATCH", "/v1/account/email", ADA, change),
        ("PATCH", "/v1/account/mfa", DEE, json!({"mfa": false})),
        ("PATCH", "/v1/account/prefs", ADA, json!({"prefs": {"theme": "light"}})),
        ("DELETE", "/v1/account/sessions/missing", ADA, json!({})),
        ("DELETE", "/v1/account/sessions/s2", ADA, json!({})),
    ] {
        let answer = stack.send(method, target, &[user, malformed], body).await;
        assert_eq!(refused(&answer), (400, "general_argument_invalid"), "{method} {target}: {}", answer.body);
        assert_eq!(answer.body["message"], "Invalid X-Appwrite-Timestamp header value", "{method} {target}");
    }
    for (target, param) in [("email", "email"), ("mfa", "mfa"), ("prefs", "prefs")] {
        let answer = stack.send("PATCH", &format!("/v1/account/{target}"), &[ADA, malformed], json!({})).await;
        assert_eq!(answer.body["message"], format!("Param \"{param}\" is not optional."));
    }
    let guest = stack.send("PATCH", "/v1/account/prefs", &[malformed], json!({"prefs": {}})).await;
    assert_eq!(refused(&guest), (401, "general_unauthorized_scope"));
    assert_eq!(get(&stack.platform, "/v1/account/prefs", &[ADA]).await.body, json!({"theme": "dark"}));
    assert_eq!(stack.document("sessions", "s2").await.id(), "s2");
    assert_ne!(stack.document("users", "u1").await.get("email"), Some(&"new@example.com".into()));
    assert!(stack.events().await.is_empty() && stack.audits().await.is_empty(), "a refused write left messages");

    // PHP's `empty()` skips "0" as it does a missing header.
    for accepted in ["0", "2026-12-22T14:00:00.000+00:00"] {
        let headers = [ADA, ("x-appwrite-timestamp", accepted)];
        let answer = stack.send("PATCH", "/v1/account/prefs", &headers, json!({"prefs": {"theme": "light"}})).await;
        assert_eq!(answer.status, 200, "{accepted}: {}", answer.body);
    }
    remove_databases("request_timestamp");
}

/// The expected values are what PHP's `Receipts::withReceipts()` answers for the same input.
#[utopia_async::test]
async fn the_console_keeps_the_stored_receipts() {
    let stack = stack("receipts", "{}").await;
    let console = [("x-appwrite-project", "console"), ADMIN];
    let seen: Vec<String> = (100..200).map(|i| format!("é/{i}")).collect();
    let receipts = json!({"changelog": seen, "other": ["z"], "7": ["dropped"], "text": "dropped"});
    let mut updates = Document::default();
    updates.put("prefs", Value::from_json(&json!({"theme": "light", "console.receipts": receipts})));
    stack.console.authorization().skip(stack.console.update_document("users", "admin", updates)).await.unwrap();

    let stale = json!({"theme": "dark", "console.receipts": {"unknown": ["injected"]}});
    let answer = stack.send("PATCH", "/v1/account/prefs", &console, json!({"prefs": stale})).await;
    let kept = json!({"theme": "dark", "console.receipts": {"changelog": seen, "other": ["z"]}});
    assert_eq!((answer.status, &answer.body["prefs"]), (200, &kept), "{}", answer.body);
    assert_eq!(get(&stack.platform, "/v1/account/prefs", &console).await.body, kept);

    // The settings take the room they need: the newest entries stay, counted as escaped JSON.
    let settings = "x".repeat(65335);
    let answer = stack.send("PATCH", "/v1/account/prefs", &console, json!({"prefs": {"a": settings}})).await;
    let newest = json!({"a": settings, "console.receipts": {"changelog": seen[89..]}});
    assert_eq!(answer.status, 200);
    assert!(answer.body["prefs"] == newest, "{}", answer.body["prefs"]["console.receipts"]);
    remove_databases("receipts");
}

#[utopia_async::test]
async fn an_identity_is_deleted_by_its_user_alone() {
    let stack = stack("identity", "{}").await;

    let deleted = send(&stack.platform, "DELETE", "/v1/account/identities/i1", &[ADA]).await;
    assert_eq!((deleted.status, &deleted.body), (204, &Json::Null));
    assert!(stack.document("identities", "i1").await.is_empty());
    let events = stack.events().await;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].0, "users.u1.identities.i1.delete");
    assert_eq!((&events[0].1["$id"], &events[0].1["userId"]), (&json!("i1"), &json!("u1")));
    assert_eq!(stack.audits().await, [("identity.delete".into(), "identity/i1".into(), "u1".into())]);

    for id in ["i1", "i2", "missing"] {
        let answer = send(&stack.platform, "DELETE", &format!("/v1/account/identities/{id}"), &[ADA]).await;
        assert_eq!(refused(&answer), (404, "user_identity_not_found"), "{id}");
    }
    assert!(!stack.document("identities", "i2").await.is_empty(), "another user's identity is gone");
    remove_databases("identity");
}

#[utopia_async::test]
async fn a_passkey_is_renamed_and_deleted() {
    let stack = stack("passkey", "{}").await;
    get(&stack.platform, "/v1/account", &[ADA]).await;
    stack.cache.take_purged();

    let renamed = stack.send("PATCH", "/v1/account/passkeys/k1", &[ADA], json!({"name": "Laptop"})).await;
    assert_eq!(renamed.status, 200, "{}", renamed.body);
    assert_eq!((&renamed.body["$id"], &renamed.body["name"]), (&json!("k1"), &json!("Laptop")));
    assert_eq!(stack.document("authenticators", "k1").await.get("name"), Some(&"Laptop".into()));
    assert!(stack.purged_user("u1"), "the user's cached document stays");
    assert_eq!(stack.audits().await, [("passkey.update".to_owned(), "user/u1".to_owned(), "u1".to_owned())]);
    assert!(stack.events().await.is_empty(), "the route has no event");

    // An unverified passkey, another user's and none.
    for id in ["k2", "k3", "missing"] {
        let target = format!("/v1/account/passkeys/{id}");
        let answer = stack.send("PATCH", &target, &[ADA], json!({"name": "Phone"})).await;
        assert_eq!(refused(&answer), (404, "user_passkey_not_found"), "{id}");
    }
    let unnamed = stack.send("PATCH", "/v1/account/passkeys/k1", &[ADA], json!({})).await;
    assert_eq!(unnamed.body["message"], "Param \"name\" is not optional.");

    // A token that names no session has no recent sign-in to show.
    let token = support::bearer("u1", "");
    let sessionless =
        send(&stack.platform, "DELETE", "/v1/account/passkeys/k1", &[("x-appwrite-jwt", token.as_str())]).await;
    assert_eq!(refused(&sessionless), (401, "user_reauthentication_required"));
    // Nor one that changes the factors of a session.
    let factors = json!({"mfa": true});
    let sessionless = stack.send("PATCH", "/v1/account/mfa", &[("x-appwrite-jwt", token.as_str())], factors).await;
    assert_eq!(refused(&sessionless), (401, "user_unauthorized"));
    assert!(!stack.document("authenticators", "k1").await.is_empty());

    // An unverified passkey is deleted too.
    let deleted = send(&stack.platform, "DELETE", "/v1/account/passkeys/k2", &[ADA]).await;
    assert_eq!((deleted.status, &deleted.body), (204, &Json::Null));
    assert!(stack.document("authenticators", "k2").await.is_empty());
    assert!(stack.purged_user("u1"), "the user's cached document stays");
    assert_eq!(stack.audits().await, [("passkey.delete".to_owned(), "user/u1".to_owned(), "u1".to_owned())]);
    for id in ["k2", "k3"] {
        let answer = send(&stack.platform, "DELETE", &format!("/v1/account/passkeys/{id}"), &[ADA]).await;
        assert_eq!(refused(&answer), (404, "user_passkey_not_found"), "{id}");
    }

    // Dee signed in long ago and completed no challenge since.
    let stale = send(&stack.platform, "DELETE", "/v1/account/passkeys/k4", &[DEE]).await;
    assert_eq!(refused(&stale), (401, "user_reauthentication_required"));
    assert!(!stack.document("authenticators", "k4").await.is_empty());
    let renamed = stack.send("PATCH", "/v1/account/passkeys/k4", &[DEE], json!({"name": "Old"})).await;
    assert_eq!(renamed.status, 200, "renaming needs no recent sign-in: {}", renamed.body);
    remove_databases("passkey");
}

#[utopia_async::test]
async fn mfa_is_turned_on_and_off() {
    let stack = stack("mfa", "{}").await;
    get(&stack.platform, "/v1/account", &[ADA]).await;
    stack.cache.take_purged();

    let on = stack.send("PATCH", "/v1/account/mfa", &[ADA], json!({"mfa": true})).await;
    assert_eq!(on.status, 200, "{}", on.body);
    assert_eq!((&on.body["$id"], &on.body["mfa"]), (&json!("u1"), &json!(true)));
    assert_eq!(stack.document("users", "u1").await.get("mfa"), Some(&true.into()));
    // The session gains the factors the account already verified.
    let session = stack.document("sessions", "s1").await;
    assert_eq!(
        utopia_database::value::to_plain(session.get("factors").unwrap()).to_json(),
        json!(["password", "totp", "email"])
    );
    assert!(stack.purged_user("u1"), "the user's cached document stays");
    let revoked = messages(&stack.sent, "PUBLISH", "mqtt");
    assert_eq!(revoked, [json!({"action": "revoke", "project": "p1", "userId": "u1"})]);
    let events = stack.events().await;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!((events[0].0.as_str(), &events[0].1["mfa"]), ("users.u1.update.mfa", &json!(true)));
    assert_eq!(stack.audits().await, [("user.update".to_owned(), "user/u1".to_owned(), "u1".to_owned())]);

    // Ada completed a challenge recently: she may turn it off again.
    let off = stack.send("PATCH", "/v1/account/mfa", &[ADA], json!({"mfa": false})).await;
    assert_eq!((off.status, &off.body["mfa"]), (200, &json!(false)), "{}", off.body);
    assert_eq!(messages(&stack.sent, "PUBLISH", "mqtt").len(), 2, "turning MFA off revokes too");

    // Dee enforces MFA and completed none.
    let unchallenged = stack.send("PATCH", "/v1/account/mfa", &[DEE], json!({"mfa": false})).await;
    assert_eq!(refused(&unchallenged), (401, "user_challenge_required"));
    assert_eq!(stack.document("users", "u4").await.get("mfa"), Some(&true.into()));
    let kept = stack.send("PATCH", "/v1/account/mfa", &[DEE], json!({"mfa": true})).await;
    assert_eq!(kept.status, 200, "{}", kept.body);

    let missing = stack.send("PATCH", "/v1/account/mfa", &[ADA], json!({})).await;
    assert_eq!(missing.body["message"], "Param \"mfa\" is not optional.");
    let invalid = stack.send("PATCH", "/v1/account/mfa", &[ADA], json!({"mfa": "yes"})).await;
    assert_eq!(refused(&invalid), (400, "general_argument_invalid"));
    remove_databases("mfa");
}

/// Six codes of ten hexadecimal characters.
fn codes(answer: &Answer) -> Vec<String> {
    let codes: Vec<String> = serde_json::from_value(answer.body["recoveryCodes"].clone()).unwrap();
    assert_eq!(codes.len(), 6, "{}", answer.body);
    assert!(codes.iter().all(|code| code.len() == 10 && code.chars().all(|c| c.is_ascii_hexdigit())), "{codes:?}");
    codes
}

async fn stored_codes(stack: &Stack, user: &str) -> Json {
    let user = stack.document("users", user).await;
    utopia_database::value::to_plain(user.get("mfaRecoveryCodes").unwrap()).to_json()
}

#[utopia_async::test]
async fn recovery_codes_are_created_once_and_regenerated() {
    let stack = stack("codes", "{}").await;
    get(&stack.platform, "/v1/account", &[CY]).await;
    stack.cache.take_purged();

    // Cy has none and does not enforce MFA: no challenge to ask for.
    let created = send(&stack.platform, "POST", "/v1/account/mfa/recovery-codes", &[CY]).await;
    assert_eq!(created.status, 201, "{}", created.body);
    assert_eq!(stored_codes(&stack, "u3").await, json!(codes(&created)));
    assert!(stack.purged_user("u3"), "the user's cached document stays");
    // Realtime leaves the codes out, and the response has no `$id` for the
    // audit's resource (`user/{response.$id}`): PHP queues none either.
    assert_eq!(stack.events().await, [("users.u3.update.mfa".to_owned(), json!([]))]);
    assert_eq!(stack.audits().await, []);

    let again = send(&stack.platform, "POST", "/v1/account/mfa/recovery-codes", &[CY]).await;
    assert_eq!(refused(&again), (409, "user_recovery_codes_already_exists"));
    // Dee enforces MFA and completed no challenge: asked before her codes are looked at.
    let unchallenged = send(&stack.platform, "POST", "/v1/account/mfa/recovery-codes", &[DEE]).await;
    assert_eq!(refused(&unchallenged), (401, "user_challenge_required"));

    // Regenerating needs a recent challenge, which Ada has.
    let regenerated = send(&stack.platform, "PATCH", "/v1/account/mfa/recovery-codes", &[ADA]).await;
    assert_eq!(regenerated.status, 200, "{}", regenerated.body);
    let new = codes(&regenerated);
    assert!(!new.contains(&"aaaaaaaaaa".to_owned()));
    assert_eq!(stored_codes(&stack, "u1").await, json!(new));
    assert_eq!(stack.events().await, [("users.u1.update.mfa".to_owned(), json!([]))]);
    assert_eq!(stack.audits().await, []);

    for unchallenged in [CY, DEE] {
        let answer = send(&stack.platform, "PATCH", "/v1/account/mfa/recovery-codes", &[unchallenged]).await;
        assert_eq!(refused(&answer), (401, "user_challenge_required"));
    }
    let none = send(&stack.platform, "PATCH", "/v1/account/mfa/recovery-codes", &[EVE]).await;
    assert_eq!(refused(&none), (404, "user_recovery_codes_not_found"));
    assert_eq!(stored_codes(&stack, "u4").await, json!(["cccccccccc"]));
    remove_databases("codes");
}

#[utopia_async::test]
async fn the_authenticator_is_deleted_unless_it_is_the_last_factor() {
    let stack = stack("authenticator", "{}").await;
    get(&stack.platform, "/v1/account", &[ADA]).await;
    stack.cache.take_purged();

    let deleted = send(&stack.platform, "DELETE", "/v1/account/mfa/authenticators/totp", &[ADA]).await;
    assert_eq!((deleted.status, &deleted.body), (204, &Json::Null));
    assert!(stack.document("authenticators", "t1").await.is_empty());
    assert!(stack.purged_user("u1"), "the user's cached document stays");
    assert_eq!(get(&stack.platform, "/v1/account/mfa/factors", &[ADA]).await.body["totp"], false);
    let events = stack.events().await;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0], ("users.u1.delete.mfa".to_owned(), json!([])));
    assert_eq!(stack.audits().await, [("user.update".to_owned(), "user/u1".to_owned(), "u1".to_owned())]);

    let gone = send(&stack.platform, "DELETE", "/v1/account/mfa/authenticators/totp", &[ADA]).await;
    assert_eq!(refused(&gone), (404, "user_authenticator_not_found"));
    // Eve enforces MFA with her authenticator alone.
    let last = send(&stack.platform, "DELETE", "/v1/account/mfa/authenticators/totp", &[EVE]).await;
    assert_eq!(refused(&last), (400, "user_authenticator_last_factor"));
    assert!(!stack.document("authenticators", "t2").await.is_empty());
    let unchallenged = send(&stack.platform, "DELETE", "/v1/account/mfa/authenticators/totp", &[DEE]).await;
    assert_eq!(refused(&unchallenged), (401, "user_challenge_required"));
    let unknown = send(&stack.platform, "DELETE", "/v1/account/mfa/authenticators/sms", &[ADA]).await;
    assert_eq!(refused(&unknown), (400, "general_argument_invalid"));
    remove_databases("authenticator");
}

/// The claims of the JWT `answer` carries, verified with the test key.
fn claims(answer: &Answer) -> serde_json::Map<String, Json> {
    assert_eq!(answer.status, 201, "{}", answer.body);
    jwt::decode(OPENSSL_KEY, answer.body["jwt"].as_str().unwrap(), 3600).unwrap()
}

#[utopia_async::test]
async fn a_jwt_stands_for_the_session_the_request_carries() {
    let stack = stack("jwt", "{}").await;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;

    let created = send(&stack.platform, "POST", "/v1/account/jwts", &[ADA]).await;
    let token = claims(&created);
    assert_eq!(
        (&token["projectId"], &token["userId"], &token["sessionId"]),
        (&json!("p1"), &json!("u1"), &json!("s1"))
    );
    assert!((now + 899..=now + 902).contains(&token["exp"].as_i64().unwrap()), "{token:?}");
    assert_eq!(created.body.as_object().unwrap().len(), 1, "{}", created.body);

    // The legacy path is the same route: it counts on the same limit.
    let short = stack.send("POST", "/v1/account/jwt", &[ADA], json!({"duration": 60})).await;
    assert!((now + 59..=now + 62).contains(&claims(&short)["exp"].as_i64().unwrap()));
    let counted: Vec<Vec<String>> = stack
        .sent
        .lock()
        .unwrap()
        .iter()
        .filter(|args| args.iter().any(|arg| arg.contains("projectId:p1,url:")))
        .cloned()
        .collect();
    assert_eq!(counted.len(), 2, "{counted:?}");
    for args in &counted {
        assert!(args.iter().any(|arg| arg.contains("projectId:p1,url:/v1/account/jwts,userId:u1")), "{args:?}");
    }

    // An impersonator gets a JWT of their own session.
    let as_ada = [CY, ("x-appwrite-impersonate-user-id", "u1")];
    let own = claims(&send(&stack.platform, "POST", "/v1/account/jwts", &as_ada).await);
    assert_eq!((&own["userId"], &own["sessionId"]), (&json!("u3"), &json!("s4")));
    // In admin mode the session is a console session.
    let console =
        claims(&send(&stack.platform, "POST", "/v1/account/jwts", &[("x-appwrite-project", "console"), ADMIN]).await);
    assert_eq!(
        (&console["projectId"], &console["userId"], &console["sessionId"]),
        (&json!("console"), &json!("admin"), &json!("sa"))
    );
    let served = [true, false].map(|console| stack.counted_for("/v1/account/jwts", console));
    assert_eq!(served, [1.0, 3.0], "the console's, then the project's");

    // FAILURE: a JWT cannot mint the next one, and the duration's bounds.
    let bearer = created.body["jwt"].as_str().unwrap();
    let chained = send(&stack.platform, "POST", "/v1/account/jwts", &[("x-appwrite-jwt", bearer)]).await;
    assert_eq!(refused(&chained), (403, "user_jwt_creation_denied"));
    let long = stack.send("POST", "/v1/account/jwts", &[ADA], json!({"duration": 3601})).await;
    assert_eq!(refused(&long), (400, "general_argument_invalid"));
    let none = stack.send("POST", "/v1/account/jwts", &[ADA], json!({"duration": 0})).await;
    assert_eq!(refused(&none), (400, "general_argument_invalid"));
    let guest = send(&stack.platform, "POST", "/v1/account/jwts", &[]).await;
    assert_eq!(refused(&guest), (401, "general_unauthorized_scope"));
    assert!(guest.body.get("jwt").is_none());
    assert!(stack.events().await.is_empty() && stack.audits().await.is_empty(), "a JWT left messages");
    remove_databases("jwt");
}

async fn assert_jwt_refused(stack: &Stack, headers: &[(&str, &str)], reason: &str) {
    let answer = send(&stack.platform, "POST", "/v1/account/jwts", headers).await;
    assert_eq!(refused(&answer), (401, reason));
    assert!(answer.body.get("jwt").is_none());
}

#[utopia_async::test]
async fn jwt_issuance_requires_an_active_session_with_all_factors() {
    let stack = stack("jwt-sessions", r#"{"sessionsInvalidatedAt":"2020-01-01T00:00:00.000+00:00"}"#).await;
    // Dee signed in at the cutoff. Eve's only session expired. Ada has yet to complete MFA.
    let mut expired = Document::default();
    expired.put("expire", Value::from("2021-01-01T00:00:00.000+00:00"));
    stack.db.update_document("sessions", "s6", expired).await.unwrap();
    let mut mfa = Document::default();
    mfa.put("mfa", Value::Bool(true));
    stack.db.update_document("users", "u1", mfa).await.unwrap();

    assert_jwt_refused(&stack, &[DEE], "general_unauthorized_scope").await;
    assert_jwt_refused(&stack, &[EVE], "general_unauthorized_scope").await;
    assert_jwt_refused(&stack, &[ADA], "user_more_factors_required").await;

    let deleted = send(&stack.platform, "DELETE", "/v1/account/sessions/current", &[CY]).await;
    assert_eq!(deleted.status, 204);
    assert_jwt_refused(&stack, &[CY], "general_unauthorized_scope").await;
    remove_databases("jwt-sessions");
}

#[utopia_async::test]
async fn jwt_issuance_reports_the_credential_that_failed() {
    let stack = support::stack_configured("jwt-auth", "{}", |config| config.router_protection = true).await;
    let expired = jwt::encode(OPENSSL_KEY, serde_json::Map::new(), -60);
    assert_jwt_refused(&stack, &[("x-appwrite-jwt", &expired)], "user_jwt_invalid").await;
    // The router renders its refusal as an HTML error page even for SDK requests.
    let page = send(&stack.platform, "POST", "/v1/account/jwts", &[("host", "unknown.invalid")]).await;
    assert_eq!(page.status, 401);
    assert!(page.body.as_str().is_some_and(|html| html.contains("general_access_forbidden")));
    let unknown = ("x-appwrite-key", "standard_unknown");
    assert_jwt_refused(&stack, &[unknown], "user_unauthorized").await;
    assert_jwt_refused(&stack, &[unknown, ADA], "user_unauthorized").await;
    remove_databases("jwt-auth");
}

#[utopia_async::test]
async fn a_contested_domain_is_served_only_once_issued_a_certificate() {
    let stack = support::stack_configured("contested", "{}", |config| config.router_protection = true).await;
    let certificates: [(&str, &[(&str, Value)]); 2] =
        [("pending", &[]), ("issued", &[("issueDate", Value::from("2026-01-01T00:00:00.000+00:00"))])];
    for (id, fields) in certificates {
        stack.console.create_document("certificates", support::document(id, &[], fields)).await.unwrap();
    }
    for (id, certificate, served) in [("none", "", false), ("pending", "pending", false), ("issued", "issued", true)] {
        let host = format!("{id}.example.com");
        let rule = [
            ("domain", Value::from(host.as_str())),
            ("type", Value::from("api")),
            ("status", Value::from("created")),
            ("projectId", Value::from("p1")),
            ("certificateId", Value::from(certificate)),
        ];
        let rule = stack.console.create_document("rules", support::document(id, &[], &rule)).await.unwrap();
        let record = [
            ("ruleInternalId", Value::from(rule.sequence_text().as_str())),
            ("type", Value::from("TXT")),
            ("required", Value::Bool(true)),
        ];
        stack.console.create_document("ruleRecords", support::document(id, &[], &record)).await.unwrap();

        let response = send(&stack.platform, "POST", "/v1/account/jwts", &[("host", &host)]).await;
        let refused = response.body.as_str().is_some_and(|html| html.contains("general_access_forbidden"));
        assert_eq!(refused, !served, "{id}: {}", response.body);
    }
    remove_databases("contested");
}

#[utopia_async::test]
async fn expired_project_and_account_keys_cannot_issue_jwts() {
    let stack = stack("jwt-keys", "{}").await;
    for (collection, owner, secret) in [("projects", "p1", "standard_retired"), ("users", "admin", "account_retired")] {
        let row = stack.console.find_one(collection, vec![Query::equal("$id", [owner])]).await.unwrap();
        let fields = [
            ("resourceType", Value::from(collection)),
            ("resourceInternalId", Value::from(row.sequence_text().as_str())),
            ("secret", Value::from(secret)),
            ("expire", Value::from("2020-01-01T00:00:00.000+00:00")),
        ];
        stack.console.create_document("keys", support::document(owner, &["any"], &fields)).await.unwrap();
    }
    assert_jwt_refused(&stack, &[("x-appwrite-key", "standard_retired")], "project_key_expired").await;
    let account =
        [("x-appwrite-project", "console"), ("x-appwrite-user", "admin"), ("x-appwrite-key", "account_retired")];
    assert_jwt_refused(&stack, &account, "account_key_expired").await;
    remove_databases("jwt-keys");
}

#[utopia_async::test]
async fn a_project_without_jwt_authentication_issues_none() {
    let stack = stack("jwt-disabled", r#"{"JWT":false}"#).await;
    let answer = send(&stack.platform, "POST", "/v1/account/jwts", &[ADA]).await;
    assert_eq!(refused(&answer), (501, "user_auth_method_unsupported"));
    assert_eq!(answer.body["message"], "JWT authentication is disabled for this project");
    remove_databases("jwt-disabled");
}

/// The console user signed in in admin mode, as an owner of `p1`'s organization.
const AS_ADMIN: [(&str, &str); 2] = [ADMIN, ("x-appwrite-mode", "admin")];

/// Makes the console user an owner of `p1`'s organization.
async fn own_project(stack: &Stack) {
    let console = &stack.console;
    let skip = console.authorization();
    let organization = support::document("org", &["any"], &[("name", Value::from("Org"))]);
    let organization = skip.skip(console.create_document("teams", organization)).await.unwrap();
    let sequence = |document: &Document| document.sequence().map(utopia_database::value::to_text).unwrap();
    let admin = skip.skip(console.get_document("users", "admin", Vec::new(), false)).await.unwrap();
    let fields = [
        ("userId", Value::from("admin")),
        ("userInternalId", Value::from(sequence(&admin).as_str())),
        ("teamId", Value::from("org")),
        ("roles", support::strings(&["owner"])),
        ("confirm", Value::Bool(true)),
    ];
    skip.skip(console.create_document("memberships", support::document("mo", &["any"], &fields))).await.unwrap();
    let mut updates = Document::default();
    updates.put("teamInternalId", Value::from(sequence(&organization).as_str()));
    skip.skip(console.update_document("projects", "p1", updates)).await.unwrap();
}

#[utopia_async::test]
async fn admin_mode_on_a_project_changes_no_account() {
    let stack = stack("admin_mode", "{}").await;
    own_project(&stack).await;
    let refused_write = "Admin mode is not allowed for account changes";
    let answer = stack.send("DELETE", "/v1/account", &AS_ADMIN, json!({})).await;
    assert_eq!(refused(&answer), (400, "general_bad_request"), "{}", answer.body);
    assert_eq!(answer.body["message"], refused_write);
    assert!(stack.deletes().await.is_empty(), "a refused delete left a job");
    assert!(stack.events().await.is_empty() && stack.audits().await.is_empty(), "a refused write left messages");

    // Reads, by HEAD too, still answer with the console user.
    let account = get(&stack.platform, "/v1/account", &AS_ADMIN).await;
    assert_eq!((account.status, &account.body["$id"]), (200, &json!("admin")), "{}", account.body);
    assert_eq!(send(&stack.platform, "HEAD", "/v1/account", &AS_ADMIN).await.status, 200);

    // Every write of the module is refused, but for those labelled, also when a project key is
    // sent with the session.
    let key = key(&["account", "sessions.write", "targets.write"]);
    let session = ADMIN.1.trim_start_matches("a_session_console=");
    let with_key = [("x-appwrite-session", session), ("x-appwrite-key", key.as_str()), AS_ADMIN[1]];
    let cookies = json!({"a_session_console": session}).to_string();
    let fallback = [("x-fallback-cookies", cookies.as_str()), with_key[1], AS_ADMIN[1]];
    let mut writes = 0;
    for route in Account.rust_routes() {
        if route.namespace() != "account" || *route.method() == "GET" || route.labels().admin_mode {
            continue;
        }
        let target = route.path().split('/').map(|part| if part.starts_with(':') { "x" } else { part });
        let target = target.collect::<Vec<_>>().join("/");
        for headers in [&AS_ADMIN[..], &with_key[..], &fallback[..]] {
            let answer = stack.send(route.method().as_str(), &target, headers, json!({})).await;
            assert_eq!(refused(&answer), (400, "general_bad_request"), "{} {target}: {}", route.method(), answer.body);
            assert_eq!(answer.body["message"], refused_write, "{} {target}", route.method());
        }
        writes += 1;
    }
    assert!(writes > 10, "only {writes} account writes were asked");
    let jwt = stack.send("POST", "/v1/account/jwts", &AS_ADMIN, json!({})).await;
    assert_eq!(jwt.status, 201, "{}", jwt.body);

    // A key alone is not signed in as a user.
    let keyed = stack.send("DELETE", "/v1/account/targets/x/push", &with_key[1..], json!({})).await;
    assert_eq!(refused(&keyed), (404, "user_target_not_found"), "{}", keyed.body);

    let mut allowed: Vec<_> =
        Account.routes().iter().filter(|route| route.labels().admin_mode).map(|route| route.name()).collect();
    allowed.sort_unstable();
    assert_eq!(allowed, ["createDevice", "createJWT", "deleteDevice", "updateDeviceSession"]);

    // A project's own user can still change their account.
    let own = stack.send("PATCH", "/v1/account/name", &[ADA], json!({"name": "Ada L."})).await;
    assert_eq!(own.status, 200, "{}", own.body);
    remove_databases("admin_mode");
}

/// A role leaves out the identifier `0`, so a user of that ID could not be stored.
#[utopia_async::test]
async fn a_new_user_cannot_have_the_id_zero() {
    let auths = r#"{"mockNumbers": [{"phone": "+15550001111", "otp": "123456"}, {"phone": "+15550002222", "otp": "123456"}, {"phone": "+15550003333", "otp": "123456"}]}"#;
    let stack = stack_configured("zero", auths, |config| {
        config.smtp_host = "maildev".to_owned();
        config.sms_provider = "sms://user:secret@mock".to_owned();
    })
    .await;
    let stored = async |collection| stack.db.count(collection, Vec::new(), None).await.unwrap();
    let (users, tokens) = (stored("users").await, stored("tokens").await);
    let body = |route: &str, id: &str, number: usize| match route {
        "/v1/account/tokens/phone" => {
            json!({"userId": id, "phone": format!("+1555000{number}{number}{number}{number}")})
        }
        "/v1/account" => {
            json!({"userId": id, "email": format!("account{number}@example.com"), "password": "correct horse battery"})
        }
        _ => json!({"userId": id, "email": format!("{}{number}@example.com", route.rsplit('/').next().unwrap())}),
    };
    let routes =
        ["/v1/account", "/v1/account/tokens/email", "/v1/account/tokens/magic-url", "/v1/account/tokens/phone"];
    let mut answers = Vec::new();
    for route in routes {
        let answer = stack.send("POST", route, &[], body(route, "0", 1)).await;
        answers.push((route, answer.status, answer.body["type"].clone(), answer.body["message"].clone()));
    }
    let message = format!("Invalid `userId` param: {}", CustomId.description());
    let expected = routes.map(|route| (route, 400, json!("general_argument_invalid"), json!(message)));
    assert_eq!(answers, expected);
    assert_eq!((stored("users").await, stored("tokens").await), (users, tokens), "a refused user was stored");
    for queue in ["v1-mails", "v1-messaging"] {
        assert!(stack.queued(queue).await.is_empty(), "a refused user was sent a code in {queue}");
    }
    assert!(stack.events().await.is_empty(), "a refused user was announced");

    for (place, route) in routes.into_iter().enumerate() {
        for (number, id) in [(1, "0".repeat(place + 2)), (2, format!("0{place}a")), (3, "unique()".to_owned())] {
            let answer = stack.send("POST", route, &[], body(route, &id, number)).await;
            assert_eq!(answer.status, 201, "{route} {id}: {}", answer.body);
        }
    }
    assert_eq!(stored("users").await, users + 12);

    // An address or a number that has an account leaves the ID unused.
    for (place, route) in routes.into_iter().enumerate().skip(1) {
        let answer = stack.send("POST", route, &[], body(route, "0", 1)).await;
        assert_eq!(answer.status, 201, "{route}: {}", answer.body);
        let token = stack.document("tokens", answer.body["$id"].as_str().unwrap()).await;
        assert_eq!(token.string("userId"), Some("0".repeat(place + 2)), "{route}");
    }
    assert_eq!(stored("users").await, users + 12);
    remove_databases("zero");
}
