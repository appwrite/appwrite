//! The Account reads as their callers see them: a guest, a user on a
//! session, a blocked user, an impersonator and a console user.

mod support;

use std::sync::Arc;

use serde_json::json;
use support::{
    ADA, ADMIN, BOB, CY, Commands, DEVICE, fake_redis, get, key, platform, pools, remove_databases, seed, send,
};
use utopia_cache::Memory;

/// A platform over the databases of `test`, with project `p1`'s `auths`.
async fn serving(test: &str, auths: &str) -> appwrite_core::platform::Platform {
    let pools = pools(test).await;
    seed(&pools, auths).await;
    platform(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None).await
}

/// Ada's session and the device, in one `Cookie` header.
const ADA_ON_DEVICE: (&str, &str) = (
    "cookie",
    "a_session_p1=eyJpZCI6InUxIiwic2VjcmV0Ijoic2VjcmV0In0=; a_device_p1=eyJpZCI6ImQxIiwic2VjcmV0Ijoic2VjcmV0In0=",
);

const READS: [&str; 11] = [
    "/v1/account",
    "/v1/account/prefs",
    "/v1/account/sessions",
    "/v1/account/sessions/current",
    "/v1/account/identities",
    "/v1/account/memberships",
    "/v1/account/mfa/factors",
    "/v1/account/mfa/recovery-codes",
    "/v1/account/passkeys",
    "/v1/account/passkeys/k1",
    "/v1/account/devices/current",
];

#[utopia_async::test]
async fn a_guest_is_refused_with_the_scope_the_route_needs() {
    let platform = serving("guest", "{}").await;
    for target in READS {
        let answer = get(&platform, target, &[]).await;
        if target.contains("/devices/") {
            // A guest has `sessions.write`, the scope a device is read with.
            assert_eq!((answer.status, answer.kind()), (404, "user_device_not_found"));
            continue;
        }
        assert_eq!(answer.status, 401, "{target}");
        assert_eq!(answer.kind(), "general_unauthorized_scope", "{target}");
        assert_eq!(answer.body["message"], "User (role: guests) missing scopes ([\"account\"])");
        assert_eq!(answer.body["code"], 401);
    }
    // A device needs no session: it lists the accounts to switch to.
    let device = get(&platform, "/v1/account/devices/current", &[DEVICE]).await;
    assert_eq!((device.status, &device.body["$id"]), (200, &json!("d1")));
    remove_databases("guest");
}

#[utopia_async::test]
async fn a_session_reads_its_own_account() {
    let platform = serving("session", "{}").await;

    let account = get(&platform, "/v1/account", &[ADA]).await;
    assert_eq!(account.status, 200, "{}", account.body);
    assert_eq!(account.body["$id"], "u1");
    assert_eq!(account.body["email"], "ada@example.com");
    assert_eq!(account.body["prefs"], json!({"theme": "dark"}));
    for hidden in ["password", "hash", "hashOptions", "mfaRecoveryCodes", "sessions"] {
        assert!(account.body.get(hidden).is_none(), "{hidden}: {}", account.body);
    }
    assert_eq!(account.body["impersonatorUserId"], json!(null));
    for header in ["set-cookie", "x-fallback-cookies"] {
        assert!(!account.headers.contains_key(header), "a read sent {header}");
    }

    let prefs = get(&platform, "/v1/account/prefs", &[ADA]).await;
    assert_eq!((prefs.status, &prefs.body), (200, &json!({"theme": "dark"})));

    let sessions = get(&platform, "/v1/account/sessions", &[ADA]).await;
    assert_eq!(sessions.status, 200, "{}", sessions.body);
    assert_eq!(sessions.body["total"], 2);
    let listed = sessions.body["sessions"].as_array().unwrap();
    assert_eq!(
        listed.iter().map(|s| (&s["$id"], &s["current"])).collect::<Vec<_>>(),
        [(&json!("s1"), &json!(true)), (&json!("s2"), &json!(false))]
    );
    for session in listed {
        assert_eq!(session["secret"], "", "{session}");
        // A credential, which its owner sees.
        assert_eq!(session["providerAccessToken"], "provider-token", "{session}");
    }
    assert_eq!(listed[0]["countryName"], "United States");
    assert_eq!(listed[1]["countryName"], "Unknown");
    assert_eq!(get(&platform, "/v1/account/sessions?total=false", &[ADA]).await.body["total"], 0);

    let current = get(&platform, "/v1/account/sessions/current", &[ADA]).await;
    assert_eq!((current.status, &current.body["$id"], &current.body["current"]), (200, &json!("s1"), &json!(true)));
    assert_eq!(current.body["secret"], "");
    let other = get(&platform, "/v1/account/sessions/s2", &[ADA]).await;
    assert_eq!((other.status, &other.body["current"]), (200, &json!(false)));
    // Another user's session, and none.
    for target in ["/v1/account/sessions/s3", "/v1/account/sessions/missing"] {
        let answer = get(&platform, target, &[ADA]).await;
        assert_eq!((answer.status, answer.kind()), (404, "user_session_not_found"), "{target}");
    }
    remove_databases("session");
}

#[utopia_async::test]
async fn a_session_reads_its_identities_memberships_passkeys_and_factors() {
    let platform = serving("lists", "{}").await;

    let identities = get(&platform, "/v1/account/identities", &[ADA]).await;
    assert_eq!(identities.status, 200, "{}", identities.body);
    assert_eq!(identities.body["total"], 1);
    assert_eq!(identities.body["identities"][0]["$id"], "i1");
    assert_eq!(identities.body["identities"][0]["providerAccessToken"], "provider-token");

    let memberships = get(&platform, "/v1/account/memberships", &[ADA]).await;
    assert_eq!(memberships.status, 200, "{}", memberships.body);
    assert_eq!(memberships.body["total"], 1);
    assert_eq!(memberships.body["memberships"][0]["$id"], "m1");
    assert_eq!(memberships.body["memberships"][0]["teamName"], "Crew");
    assert_eq!(memberships.body["memberships"][0]["userName"], "Ada");

    // Only the caller's verified passkeys: not the unverified one, another user's or a TOTP.
    let passkeys = get(&platform, "/v1/account/passkeys", &[ADA]).await;
    assert_eq!(passkeys.status, 200, "{}", passkeys.body);
    assert_eq!(passkeys.body["total"], 1);
    assert_eq!(passkeys.body["passkeys"][0]["$id"], "k1");
    assert_eq!(get(&platform, "/v1/account/passkeys/k1", &[ADA]).await.body["$id"], "k1");
    // A project key is no user, so it owns none of either.
    let key = key(&["account"]);
    for route in ["identities", "passkeys"] {
        let keyed = get(&platform, &format!("/v1/account/{route}"), &[("x-appwrite-key", &key)]).await;
        assert_eq!((keyed.status, &keyed.body), (200, &json!({"total": 0, route: []})));
    }
    for id in ["k2", "k3", "t1", "missing"] {
        let answer = get(&platform, &format!("/v1/account/passkeys/{id}"), &[ADA]).await;
        assert_eq!((answer.status, answer.kind()), (404, "user_passkey_not_found"), "{id}");
    }
    let cursor = get(
        &platform,
        "/v1/account/passkeys?queries[]=%7B%22method%22%3A%22cursorAfter%22%2C%22values%22%3A%5B%22k3%22%5D%7D",
        &[ADA],
    )
    .await;
    assert_eq!((cursor.status, cursor.kind()), (400, "general_cursor_not_found"));
    assert_eq!(cursor.body["message"], "Passkey 'k3' for the 'cursor' value not found.");

    let factors = get(&platform, "/v1/account/mfa/factors", &[ADA]).await;
    assert_eq!(factors.status, 200, "{}", factors.body);
    assert_eq!(
        factors.body,
        json!({"totp": true, "phone": false, "email": true, "recoveryCode": true, "custom": false})
    );

    let codes = get(&platform, "/v1/account/mfa/recovery-codes", &[ADA]).await;
    assert_eq!((codes.status, &codes.body), (200, &json!({"recoveryCodes": ["aaaaaaaaaa", "bbbbbbbbbb"]})));
    // A session without a recent MFA challenge.
    let unchallenged = get(&platform, "/v1/account/mfa/recovery-codes", &[CY]).await;
    assert_eq!((unchallenged.status, unchallenged.kind()), (401, "user_challenge_required"));
    remove_databases("lists");
}

#[utopia_async::test]
async fn a_device_presents_its_sessions_without_their_secrets() {
    let platform = serving("device", "{}").await;

    for target in ["/v1/account/devices/current", "/v1/account/devices/d1"] {
        let device = get(&platform, target, &[ADA_ON_DEVICE]).await;
        assert_eq!(device.status, 200, "{target}: {}", device.body);
        assert_eq!(device.body["$id"], "d1");
        assert_eq!(device.body["activeSessionId"], "s1");
        assert_eq!(device.body["secret"], "");
        let sessions = device.body["sessions"].as_array().unwrap();
        let seen: Vec<_> = sessions.iter().map(|s| (&s["$id"], &s["userName"], &s["current"])).collect();
        assert_eq!(seen, [(&json!("s1"), &json!("Ada"), &json!(true)), (&json!("s4"), &json!("Cy"), &json!(false))]);
        for session in sessions {
            assert_eq!(session["secret"], "", "{session}");
            assert_eq!(session["providerAccessToken"], "", "{session}");
        }
        assert!(!device.headers.contains_key("set-cookie"));
    }
    // The device travels in `X-Appwrite-Device` too.
    let header = ("x-appwrite-device", "eyJpZCI6ImQxIiwic2VjcmV0Ijoic2VjcmV0In0=");
    assert_eq!(get(&platform, "/v1/account/devices/current", &[ADA, header]).await.status, 200);

    // No device, another device's id, and a wrong secret.
    let wrong = ("x-appwrite-device", "eyJpZCI6ImQxIiwic2VjcmV0Ijoibm9wZSJ9");
    for (target, headers) in [
        ("/v1/account/devices/current", vec![ADA]),
        ("/v1/account/devices/d2", vec![ADA_ON_DEVICE]),
        ("/v1/account/devices/current", vec![ADA, wrong]),
    ] {
        let answer = get(&platform, target, &headers).await;
        assert_eq!((answer.status, answer.kind()), (404, "user_device_not_found"), "{target}");
    }
    remove_databases("device");
}

#[utopia_async::test]
async fn a_project_without_account_devices_has_none() {
    let platform = serving("nodevices", r#"{"accountDevices":false}"#).await;
    let answer = get(&platform, "/v1/account/devices/current", &[ADA_ON_DEVICE]).await;
    assert_eq!((answer.status, answer.kind()), (404, "user_device_not_found"));
    remove_databases("nodevices");
}

#[utopia_async::test]
async fn a_blocked_user_is_refused() {
    let platform = serving("blocked", "{}").await;
    for target in READS {
        let answer = get(&platform, target, &[BOB]).await;
        assert_eq!((answer.status, answer.kind()), (403, "user_blocked"), "{target}");
        assert_eq!(answer.body["message"], "The current user has been blocked.");
    }
    remove_databases("blocked");
}

#[utopia_async::test]
async fn sessions_the_project_invalidated_are_guests() {
    let platform = serving("invalidated", r#"{"sessionsInvalidatedAt":"2098-01-01T00:00:00.000+00:00"}"#).await;
    let answer = get(&platform, "/v1/account", &[ADA]).await;
    assert_eq!((answer.status, answer.kind()), (401, "general_unauthorized_scope"));
    remove_databases("invalidated");
}

#[utopia_async::test]
async fn an_impersonator_reads_the_target_account_but_its_own_passkeys() {
    let platform = serving("impersonation", "{}").await;
    let as_ada = [CY, ("x-appwrite-impersonate-user-id", "u1")];

    let account = get(&platform, "/v1/account", &as_ada).await;
    assert_eq!(account.status, 200, "{}", account.body);
    assert_eq!((&account.body["$id"], &account.body["impersonatorUserId"]), (&json!("u1"), &json!("u3")));
    assert_eq!(get(&platform, "/v1/account/prefs", &as_ada).await.body, json!({"theme": "dark"}));

    // The target's sessions, none of them the one the request runs on.
    let sessions = get(&platform, "/v1/account/sessions", &as_ada).await;
    let listed = sessions.body["sessions"].as_array().unwrap();
    assert_eq!(
        listed.iter().map(|s| (&s["$id"], &s["current"])).collect::<Vec<_>>(),
        [(&json!("s1"), &json!(false)), (&json!("s2"), &json!(false))]
    );
    let current = get(&platform, "/v1/account/sessions/current", &as_ada).await;
    assert_eq!((current.status, current.kind()), (404, "user_session_not_found"));
    // Credentials stay hidden from an impersonator.
    assert_eq!(listed[0]["providerAccessToken"], "");
    let identities = get(&platform, "/v1/account/identities", &as_ada).await;
    assert_eq!(identities.body["identities"][0]["$id"], "i1");
    assert_eq!(identities.body["identities"][0]["providerAccessToken"], "");
    assert_eq!(get(&platform, "/v1/account/mfa/factors", &as_ada).await.body["totp"], true);

    // PHP reads these with `$user`, the impersonator.
    assert_eq!(get(&platform, "/v1/account/passkeys", &as_ada).await.body["passkeys"][0]["$id"], "k3");
    assert_eq!(get(&platform, "/v1/account/memberships", &as_ada).await.body["memberships"][0]["$id"], "m2");

    let codes = get(&platform, "/v1/account/mfa/recovery-codes", &as_ada).await;
    assert_eq!((codes.status, codes.kind()), (403, "user_impersonation_read_only"), "{}", codes.body);
    remove_databases("impersonation");
}

#[utopia_async::test]
async fn a_console_session_reads_the_console_account() {
    let platform = serving("console", "{}").await;
    let console = ("x-appwrite-project", "console");
    let account = get(&platform, "/v1/account", &[console, ADMIN]).await;
    assert_eq!(account.status, 200, "{}", account.body);
    assert_eq!(account.body["$id"], "admin");
    let session = get(&platform, "/v1/account/sessions/current", &[console, ADMIN]).await;
    assert_eq!((&session.body["$id"], &session.body["current"]), (&json!("sa"), &json!(true)));
    // The console's session is none of the project's.
    assert_eq!(get(&platform, "/v1/account", &[ADMIN]).await.status, 401);
    remove_databases("console");
}

#[utopia_async::test]
async fn a_route_php_keeps_is_not_served() {
    let platform = serving("methods", "{}").await;
    for (method, target) in
        [("PUT", "/v1/account/prefs"), ("DELETE", "/v1/account/devices/current"), ("POST", "/v1/account/passkeys")]
    {
        let answer = send(&platform, method, target, &[ADA]).await;
        assert_eq!(answer.status, 404, "{method} {target}");
    }
    remove_databases("methods");
}

#[utopia_async::test]
async fn a_rejected_access_update_keeps_the_stored_date_in_the_answer() {
    use appwrite_core::database::{Project, documents::Attributes};
    use std::sync::atomic::{AtomicBool, Ordering};
    use utopia_database::{Database, Document, Value, database::Hook, event::Domain, hook::Lifecycle};

    #[derive(Clone, Default)]
    struct RejectUserUpdate(Arc<AtomicBool>);

    #[async_trait::async_trait]
    impl Lifecycle for RejectUserUpdate {
        fn transactional(&self) -> bool {
            true
        }

        async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
            if let Domain::DocumentUpdated { collection, document } = event
                && collection == "users"
                && document.id() == "u1"
            {
                self.0.store(true, Ordering::Relaxed);
                return Err(utopia_database::Error::database("user update rejected"));
            }
            Ok(())
        }
    }

    impl appwrite_core::platform::Hooks for RejectUserUpdate {
        fn project_handle(&self, _: &Project, db: &Database) -> appwrite_core::Result<()> {
            db.add_hook(Hook::lifecycle(Arc::new(self.clone())))?;
            Ok(())
        }
    }

    let pools = pools("access-rejected").await;
    let (_, db) = seed(&pools, "{}").await;
    let old = "2020-06-01T00:00:00.000+00:00";
    let mut stamp = Document::default();
    stamp.put("accessedAt", Value::from(old));
    db.update_document("users", "u1", stamp).await.unwrap();
    let reject = Arc::new(RejectUserUpdate::default());
    let platform = support::platform_with(
        &pools,
        Arc::new(Memory::new()),
        fake_redis(Commands::default()),
        None,
        "self-hosted",
        reject.clone(),
    )
    .await
    .module(&appwrite_account::Account);
    let answer = get(&platform, "/v1/account", &[ADA]).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert!(reject.0.load(Ordering::Relaxed));
    assert_eq!(answer.body["accessedAt"], old);
    let user = db.get_document("users", "u1", Vec::new(), false).await.unwrap();
    assert_eq!(user.datetime("accessedAt").unwrap().format_tz(), old);
    remove_databases("access-rejected");
}
