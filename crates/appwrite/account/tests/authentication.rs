//! Who a request authenticates as, on an Account read and a Users read, live
//! and in shadow mode: a session or JWT the project invalidated is a guest's
//! (PHP: `User::sessionVerify()` and `User::sessionActive()` with
//! `auths.sessionsInvalidatedAt`), and a blocked impersonator impersonates
//! nobody and is refused as the blocked user they are (PHP: the
//! `impersonatorUser` resource and the blocked check of `shared/api.php`).

mod support;

use std::sync::Arc;

use appwrite_core::auth::jwt;
use appwrite_core::platform::Platform;
use appwrite_core::shadow::Shadow;
use serde_json::{Map, json};
use support::{
    ADA, ADMIN, Answer, CY, Commands, DEE, OPENSSL_KEY, fake_redis, get, platform, pools, remove_databases, seed,
    session, user,
};
use utopia_cache::Memory;
use utopia_database::Value;

/// The session cookie of `u6` (Fay, an impersonator who is blocked).
const FAY: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InU2Iiwic2VjcmV0Ijoic2VjcmV0In0=");

/// When Dee's session `s5` was created.
const DEE_SIGNED_IN: &str = "2020-01-01T00:00:00.000+00:00";

/// The Account and Users modules over the databases of `test`, with project
/// `p1`'s `auths`, served live and by a shadow process. Besides the seeded
/// users there are Fay (`u6`), a blocked impersonator on session `s7`, and
/// Gus (`u7`), who has a phone.
async fn serving(test: &str, auths: &str) -> [(&'static str, Platform); 2] {
    let pools = pools(test).await;
    let (_, db) = seed(&pools, auths).await;
    let fay = user(
        &db,
        "u6",
        &[
            ("name", Value::from("Fay")),
            ("email", Value::from("fay@example.com")),
            ("impersonator", Value::Bool(true)),
            ("status", Value::Bool(false)),
        ],
    )
    .await;
    db.create_document("sessions", session("s7", "u6", &fay, &[])).await.unwrap();
    user(&db, "u7", &[("name", Value::from("Gus")), ("phone", Value::from("+15550100"))]).await;

    let live = platform(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None).await;
    let shadow = Some(Arc::new(Shadow::default()));
    let shadowed = platform(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), shadow).await;
    [("live", live.module(&appwrite_users::Users)), ("shadow", shadowed.module(&appwrite_users::Users))]
}

/// An `X-Appwrite-JWT` of project `p1` for `user`, bound to `session` unless it is empty.
fn bearer(user: &str, session: &str) -> String {
    let mut claims = Map::new();
    claims.insert("projectId".into(), json!("p1"));
    claims.insert("userId".into(), json!(user));
    if !session.is_empty() {
        claims.insert("sessionId".into(), json!(session));
    }
    jwt::encode(OPENSSL_KEY, claims, 900)
}

fn refused(answer: &Answer) -> (u16, &str) {
    (answer.status, answer.kind())
}

/// A guest's answer: `GET /v1/account` needs `account`, the Users reads `users.read`.
fn guest(answer: &Answer, context: &str) {
    assert_eq!(refused(answer), (401, "general_unauthorized_scope"), "{context}: {}", answer.body);
    let message = answer.body["message"].as_str().unwrap_or_default();
    assert!(message.starts_with("User (role: guests) missing scopes"), "{context}: {message}");
}

fn blocked(answer: &Answer, context: &str) {
    assert_eq!(refused(answer), (403, "user_blocked"), "{context}: {}", answer.body);
    assert_eq!(answer.body["message"], "The current user has been blocked.", "{context}");
    assert_eq!(answer.body["code"], 403, "{context}");
}

#[utopia_async::test]
async fn a_session_created_when_the_project_invalidated_its_sessions_is_a_guest_s() {
    // The cut-off is the instant Dee's session was created: PHP drops a session created at or
    // before it, and keeps the ones created since (every other session here).
    let auths = format!(r#"{{"sessionsInvalidatedAt":"{DEE_SIGNED_IN}"}}"#);
    for (mode, platform) in serving("cutoff", &auths).await {
        // The session's secret.
        guest(&get(&platform, "/v1/account", &[DEE]).await, mode);
        guest(&get(&platform, "/v1/account/sessions/current", &[DEE]).await, mode);
        // A JWT bound to the session.
        let dee = bearer("u4", "s5");
        guest(&get(&platform, "/v1/account", &[("x-appwrite-jwt", &dee)]).await, mode);

        // Sessions created since still authenticate, by secret and by JWT.
        let ada = get(&platform, "/v1/account", &[ADA]).await;
        assert_eq!((ada.status, &ada.body["$id"]), (200, &json!("u1")), "{mode}: {}", ada.body);
        let ada = get(&platform, "/v1/account", &[("x-appwrite-jwt", &bearer("u1", "s1"))]).await;
        assert_eq!((ada.status, &ada.body["$id"]), (200, &json!("u1")), "{mode}: {}", ada.body);
        // The cut-off is the project's: a console session is none of its sessions.
        let console = get(&platform, "/v1/account", &[("x-appwrite-project", "console"), ADMIN]).await;
        assert_eq!((console.status, &console.body["$id"]), (200, &json!("admin")), "{mode}: {}", console.body);
    }
    remove_databases("cutoff");

    // A millisecond earlier, the session was created after the cut-off.
    let auths = r#"{"sessionsInvalidatedAt":"2019-12-31T23:59:59.999+00:00"}"#;
    for (mode, platform) in serving("before-cutoff", auths).await {
        for headers in [[DEE], [("x-appwrite-jwt", bearer("u4", "s5").as_str())]] {
            let dee = get(&platform, "/v1/account", &headers).await;
            assert_eq!((dee.status, &dee.body["$id"]), (200, &json!("u4")), "{mode}: {}", dee.body);
        }
    }
    remove_databases("before-cutoff");
}

#[utopia_async::test]
async fn an_invalidated_session_reads_no_user() {
    // An impersonator may read users, on a session the project has not invalidated.
    for (mode, platform) in serving("users-valid", "{}").await {
        for headers in [[CY], [("x-appwrite-jwt", bearer("u3", "s4").as_str())]] {
            let read = get(&platform, "/v1/users/u1", &headers).await;
            assert_eq!((read.status, &read.body["$id"]), (200, &json!("u1")), "{mode}: {}", read.body);
            let list = get(&platform, "/v1/users", &headers).await;
            assert_eq!(list.status, 200, "{mode}: {}", list.body);
        }
    }
    remove_databases("users-valid");

    let auths = r#"{"sessionsInvalidatedAt":"2098-01-01T00:00:00.000+00:00"}"#;
    for (mode, platform) in serving("users-invalidated", auths).await {
        let jwt = bearer("u3", "s4");
        let impersonating = ("x-appwrite-impersonate-user-id", "u1");
        for headers in [vec![CY], vec![("x-appwrite-jwt", jwt.as_str())], vec![CY, impersonating]] {
            for target in ["/v1/users/u1", "/v1/users", "/v1/account"] {
                guest(&get(&platform, target, &headers).await, &format!("{mode} {target}"));
            }
        }
    }
    remove_databases("users-invalidated");
}

#[utopia_async::test]
async fn a_blocked_impersonator_impersonates_nobody() {
    for (mode, platform) in serving("blocked-impersonator", "{}").await {
        // An impersonator who is not blocked reads the target's account, however it names it.
        for target in [
            ("x-appwrite-impersonate-user-id", "u1"),
            ("x-appwrite-impersonate-user-email", "Ada@example.com"),
            ("x-appwrite-impersonate-user-phone", "+15550100"),
        ] {
            let account = get(&platform, "/v1/account", &[CY, target]).await;
            assert_eq!(account.status, 200, "{mode} {target:?}: {}", account.body);
            assert_eq!(account.body["impersonatorUserId"], "u3", "{mode} {target:?}");
            let expected = if target.0.ends_with("phone") { "u7" } else { "u1" };
            assert_eq!(account.body["$id"], expected, "{mode} {target:?}");
        }

        // Blocked, they are refused as themselves on every read, with a target or without.
        let session_jwt = bearer("u6", "s7");
        let user_jwt = bearer("u6", "");
        let credentials = [FAY, ("x-appwrite-jwt", session_jwt.as_str()), ("x-appwrite-jwt", user_jwt.as_str())];
        for credential in credentials {
            for target in [
                None,
                Some(("x-appwrite-impersonate-user-id", "u1")),
                Some(("x-appwrite-impersonate-user-email", "ada@example.com")),
                Some(("x-appwrite-impersonate-user-phone", "+15550100")),
            ] {
                let headers: Vec<(&str, &str)> = std::iter::once(credential).chain(target).collect();
                for read in ["/v1/account", "/v1/account/sessions", "/v1/users/u1", "/v1/users"] {
                    blocked(&get(&platform, read, &headers).await, &format!("{mode} {read} {target:?}"));
                }
            }
            // The target named in the query string, as the console's file URLs do.
            for query in ["impersonateUserId=u1", "impersonateEmail=ada@example.com", "impersonatePhone=%2B15550100"] {
                for read in ["/v1/account", "/v1/users/u1"] {
                    let answer = get(&platform, &format!("{read}?{query}"), &[credential]).await;
                    blocked(&answer, &format!("{mode} {read}?{query}"));
                }
            }
        }

        // A blocked target is refused too: the blocked check is on whoever the request acts as.
        let as_bob = get(&platform, "/v1/account", &[CY, ("x-appwrite-impersonate-user-id", "u2")]).await;
        blocked(&as_bob, mode);
    }
    remove_databases("blocked-impersonator");
}
