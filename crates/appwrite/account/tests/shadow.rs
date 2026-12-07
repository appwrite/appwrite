//! Shadow mode (`appwrite_core::shadow`): every Account read served by a
//! shadow process writes nothing to the databases, the cache or Redis, and
//! attempts no write the guards have to refuse; every Account write is
//! refused before its action. The same reads without shadow mode do write
//! (the cache fills, the device read purges it), which shows the counting
//! sees writes when there are some.

mod support;

use std::sync::Arc;

use appwrite_core::shadow::Shadow;
use support::{
    Commands, CountingCache, effects, fake_redis, get, platform, pools, remove_databases, rows, seed, send_json, settle,
};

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

const WRITES: [(&str, &str); 47] = [
    ("PATCH", "/v1/account/name"),
    ("PATCH", "/v1/account/prefs"),
    ("POST", "/v1/account/jwts"),
    ("POST", "/v1/account/jwt"),
    ("DELETE", "/v1/account/identities/i1"),
    ("PATCH", "/v1/account/mfa"),
    ("POST", "/v1/account/mfa/recovery-codes"),
    ("PATCH", "/v1/account/mfa/recovery-codes"),
    ("DELETE", "/v1/account/mfa/authenticators/totp"),
    ("PATCH", "/v1/account/passkeys/k1"),
    ("DELETE", "/v1/account/passkeys/k2"),
    ("DELETE", "/v1/account"),
    ("PATCH", "/v1/account/status"),
    ("DELETE", "/v1/account/sessions"),
    ("DELETE", "/v1/account/sessions/current"),
    ("POST", "/v1/account/targets/push"),
    ("PUT", "/v1/account/targets/t1/push"),
    ("DELETE", "/v1/account/targets/t1/push"),
    ("POST", "/v1/account"),
    ("POST", "/v1/account/sessions/anonymous"),
    ("POST", "/v1/account/sessions/email"),
    ("POST", "/v1/account/sessions"),
    ("POST", "/v1/account/sessions/token"),
    ("PUT", "/v1/account/sessions/magic-url"),
    ("PUT", "/v1/account/sessions/phone"),
    ("POST", "/v1/account/tokens/email"),
    ("POST", "/v1/account/tokens/magic-url"),
    ("POST", "/v1/account/sessions/magic-url"),
    ("POST", "/v1/account/tokens/phone"),
    ("POST", "/v1/account/sessions/phone"),
    ("PATCH", "/v1/account/email"),
    ("PATCH", "/v1/account/password"),
    ("PATCH", "/v1/account/phone"),
    ("POST", "/v1/account/verifications/email"),
    ("PUT", "/v1/account/verifications/email"),
    ("POST", "/v1/account/verifications/email/otp"),
    ("PUT", "/v1/account/verifications/email/otp"),
    ("POST", "/v1/account/verifications/phone"),
    ("PUT", "/v1/account/verifications/phone"),
    ("POST", "/v1/account/recovery"),
    ("PUT", "/v1/account/recovery"),
    ("POST", "/v1/account/recovery/otp"),
    ("PUT", "/v1/account/recovery/otp"),
    ("POST", "/v1/account/mfa/authenticators/totp"),
    ("PUT", "/v1/account/mfa/authenticators/totp"),
    ("POST", "/v1/account/mfa/challenges"),
    ("PUT", "/v1/account/mfa/challenges"),
];

#[utopia_async::test]
async fn shadow_account_reads_write_nothing() {
    let pools = pools("shadow").await;
    let (platform_db, project_db) = seed(&pools, "{}").await;
    let before = rows(&platform_db, &project_db).await;

    let commands = Commands::default();
    let cache = Arc::new(CountingCache::default());
    let shadow = Arc::new(Shadow::default());
    let shadowed = platform(&pools, cache.clone(), fake_redis(commands.clone()), Some(shadow.clone())).await;
    let mut shadow_bodies = Vec::new();
    for target in READS {
        let answer = get(&shadowed, target, &[ADA_ON_DEVICE]).await;
        assert_eq!(answer.status, 200, "{target}: {}", answer.body);
        shadow_bodies.push(answer.body);
    }
    // No write is served: each is refused whatever it carries.
    let body = serde_json::json!({"name": "Eve", "prefs": {"theme": "light"}, "mfa": true});
    for (method, target) in WRITES {
        let answer = send_json(&shadowed, method, target, &[ADA_ON_DEVICE], Some(&body)).await;
        assert_eq!(answer.status, 405, "{method} {target}: {}", answer.body);
    }
    // A guest's and a missing document's errors write nothing either.
    assert_eq!(get(&shadowed, "/v1/account", &[]).await.status, 401);
    assert_eq!(get(&shadowed, "/v1/account/passkeys/missing", &[ADA_ON_DEVICE]).await.status, 404);
    settle().await;
    assert_eq!(rows(&platform_db, &project_db).await, before, "a shadow read changed the databases");
    assert_eq!(cache.writes(), 0, "a shadow read wrote to the cache");
    assert_eq!(effects(&commands), Vec::<String>::new(), "a shadow read sent Redis commands");
    assert_eq!(shadow.blocked_total(), 0, "a shadow read attempted a write the guards had to refuse");

    // Live: the same answers, and the cache is written.
    let cache = Arc::new(CountingCache::default());
    let live = platform(&pools, cache.clone(), fake_redis(Commands::default()), None).await;
    for (target, shadow_body) in READS.iter().zip(&shadow_bodies) {
        let mut answer = get(&live, target, &[ADA_ON_DEVICE]).await;
        assert_eq!(answer.status, 200, "{target}: {}", answer.body);
        // A live request stamps the user's access time, which a shadow leaves alone.
        let mut shadow_body = shadow_body.clone();
        for body in [&mut answer.body, &mut shadow_body] {
            body.as_object_mut().unwrap().remove("accessedAt");
        }
        assert_eq!(answer.body, shadow_body, "{target}: live and shadow answers differ");
    }
    settle().await;
    assert!(cache.writes() > 0, "the live reads wrote nothing to the cache: the count would miss a shadow write");
    remove_databases("shadow");
}
