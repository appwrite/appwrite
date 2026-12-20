//! Shadow mode (`appwrite_core::shadow`): every Teams read served by a shadow
//! process writes nothing to the databases, the cache or Redis, and attempts
//! no write the guards have to refuse; every unmarked write is refused before it
//! reaches a route. The same reads without shadow mode answer the same and
//! queue what PHP's `api` shutdown hooks queue for them: the usage job, with
//! the request's network metrics alone, and no event or audit (no Teams read
//! carries an `event`, `audits.*` or `usage.*` label).

mod support;

use std::sync::Arc;

use appwrite_core::shadow::Shadow;
use support::{
    ADA, Arguments, Commands, CountingCache, effects, fake_redis, get, messages, platform, pools, recording_redis,
    remove_databases, rows, seed, send, settle,
};

const READS: [&str; 5] = [
    "/v1/teams",
    "/v1/teams/team1",
    "/v1/teams/team1/prefs",
    "/v1/teams/team1/memberships",
    "/v1/teams/team1/memberships/m2",
];

/// The PHP Teams writes (`Modules/Teams/Services/Http.php`).
const WRITES: [(&str, &str); 8] = [
    ("POST", "/v1/teams"),
    ("PUT", "/v1/teams/team1"),
    ("DELETE", "/v1/teams/team1"),
    ("PUT", "/v1/teams/team1/prefs"),
    ("POST", "/v1/teams/team1/memberships"),
    ("PATCH", "/v1/teams/team1/memberships/m2"),
    ("DELETE", "/v1/teams/team1/memberships/m2"),
    ("PATCH", "/v1/teams/team1/memberships/m2/status"),
];

#[utopia_async::test]
async fn shadow_teams_reads_write_nothing() {
    let pools = pools("shadow").await;
    let (platform_db, project_db) = seed(&pools, "{}").await;
    let before = rows(&platform_db, &project_db).await;

    let commands = Commands::default();
    let cache = Arc::new(CountingCache::default());
    let shadow = Arc::new(Shadow::default());
    let shadowed = platform(&pools, cache.clone(), fake_redis(commands.clone()), Some(shadow.clone())).await;
    let mut shadow_bodies = Vec::new();
    for target in READS {
        let answer = get(&shadowed, target, &[ADA]).await;
        assert_eq!(answer.status, 200, "{target}: {}", answer.body);
        shadow_bodies.push(answer.body);
    }
    for (method, target) in WRITES {
        let answer = send(&shadowed, method, target, &[ADA]).await;
        assert_eq!(answer.status, 405, "{method} {target}: {}", answer.body);
    }
    // A guest's and a missing document's errors write nothing either.
    assert_eq!(get(&shadowed, "/v1/teams", &[]).await.status, 401);
    assert_eq!(get(&shadowed, "/v1/teams/team2/memberships/m4", &[ADA]).await.status, 404);
    settle().await;
    assert_eq!(rows(&platform_db, &project_db).await, before, "a shadow read changed the databases");
    assert_eq!(cache.writes(), 0, "a shadow read wrote to the cache");
    assert_eq!(effects(&commands), Vec::<String>::new(), "a shadow read sent Redis commands");
    assert_eq!(shadow.blocked_total(), 0, "a shadow read attempted a write the guards had to refuse");

    // Live: the same answers, and the cache and the queues are written.
    let cache = Arc::new(CountingCache::default());
    let sent = Arguments::default();
    let live = platform(&pools, cache.clone(), recording_redis(Commands::default(), sent.clone()), None).await;
    for (target, shadow_body) in READS.iter().zip(&shadow_bodies) {
        let answer = get(&live, target, &[ADA]).await;
        assert_eq!(answer.status, 200, "{target}: {}", answer.body);
        // A live request stamps Ada's access time, which a shadow leaves alone.
        let (mut live_body, mut shadow_body) = (answer.body.clone(), shadow_body.clone());
        for body in [&mut live_body, &mut shadow_body] {
            if let Some(memberships) = body.get_mut("memberships").and_then(|m| m.as_array_mut()) {
                for membership in memberships {
                    membership.as_object_mut().unwrap().remove("userAccessedAt");
                }
            }
        }
        assert_eq!(live_body, shadow_body, "{target}: live and shadow answers differ");
    }
    settle().await;
    assert!(cache.writes() > 0, "the live reads wrote nothing to the cache: the count would miss a shadow write");

    let queued: Vec<String> = sent
        .lock()
        .unwrap()
        .iter()
        .filter(|args| args.first().is_some_and(|command| command.eq_ignore_ascii_case("LPUSH")))
        .map(|args| args[1].clone())
        .collect();
    let usage = "utopia-queue.queue.v1-stats-usage";
    assert_eq!(queued, vec![usage; READS.len()], "the live reads queued more than their usage");
    for message in messages(&sent, "LPUSH", usage) {
        let metrics: Vec<&str> =
            message["payload"]["metrics"].as_array().unwrap().iter().map(|m| m["key"].as_str().unwrap()).collect();
        assert_eq!(metrics, ["network.requests", "network.inbound", "network.outbound"], "{message}");
    }
    remove_databases("shadow");
}

#[utopia_async::test]
async fn team_update_dry_runs_return_changes_without_persisting_or_delivering_them() {
    let pools = pools("shadow-updates").await;
    let (platform_db, project_db) = seed(&pools, "{}").await;
    for (membership, user) in [("m2", "u2"), ("m5", "u5")] {
        let mut pending = utopia_database::Document::default();
        pending.put("confirm", utopia_database::Value::Bool(false));
        pending.put(
            "secret",
            utopia_database::Value::from(appwrite_core::auth::proofs::token_hash("proof").unwrap().as_str()),
        );
        let update = format!(r#"update("user:{user}")"#);
        pending.put("$permissions", support::strings(&[r#"read("any")"#, &update, r#"delete("team:team1/owner")"#]));
        project_db.update_document("memberships", membership, pending).await.unwrap();
    }
    let before = rows(&platform_db, &project_db).await;
    let commands = Commands::default();
    let cache = Arc::new(CountingCache::default());
    let shadow = Arc::new(Shadow::new("teams-fixture"));
    let notifications = Arc::new(support::VerifiedEmails::default());
    let shadowed = support::platform_for_edition(
        &pools,
        cache.clone(),
        fake_redis(commands.clone()),
        Some(shadow.clone()),
        notifications.clone(),
        "cloud",
    )
    .await;
    let headers = [
        ADA,
        ("content-type", "application/json"),
        ("x-appwrite-shadow", "1"),
        ("x-appwrite-shadow-key", "teams-fixture"),
        ("x-appwrite-shadow-effects", "1"),
    ];
    for (target, body, field, expected) in [
        ("/v1/teams/team1", r#"{"name":"Renamed"}"#, "name", "Renamed"),
        ("/v1/teams/team1/prefs", r#"{"prefs":{"theme":"light"}}"#, "theme", "light"),
    ] {
        let reply = support::send_body(&shadowed, "PUT", target, &headers, body.into()).await;
        assert_eq!(reply.status, 200);
        assert_eq!(reply.body["status"], 200);
        assert_eq!(reply.body["body"][field], expected);
        let jobs = reply.body["effects"]["queues"].as_array().unwrap();
        let mut audits = jobs.iter().filter(|job| job["queue"] == "v1-audits");
        let audit = &audits.next().expect("team update must produce an audit")["payload"];
        assert_eq!(audit["resource"], "team/team1");
        assert_eq!(audit["event"], "team.update");
        assert!(audits.next().is_none());
        settle().await;
        assert!(rows(&platform_db, &project_db).await == before, "dry run changed stored state");
        assert_eq!(cache.writes(), 0);
        assert!(effects(&commands).is_empty());
        assert_eq!(shadow.blocked_total(), 0);
    }
    let writer = support::key(&["teams.write", "teams.read"]);
    let mut request = headers;
    for (actor, method, target, payload, expected) in [
        (ADA, "POST", "/v1/teams", r#"{"teamId":"shadow-team","name":"Shadow"}"#, 201),
        (ADA, "PATCH", "/v1/teams/team1/memberships/m3", r#"{"roles":["editor"]}"#, 200),
        (support::BOB, "PATCH", "/v1/teams/team1/memberships/m2/status", r#"{"userId":"u2","secret":"proof"}"#, 200),
        (support::EVE, "PATCH", "/v1/teams/team1/memberships/m5/status", r#"{"userId":"u5","secret":"proof"}"#, 200),
        (
            ("x-appwrite-key", writer.as_str()),
            "POST",
            "/v1/teams/team1/memberships",
            r#"{"userId":"u4","roles":["guest"]}"#,
            201,
        ),
        (ADA, "DELETE", "/v1/teams/team1/memberships/m3", "", 204),
        (ADA, "DELETE", "/v1/teams/team1", "", 204),
    ] {
        request[0] = actor;
        let reply = support::send_body(&shadowed, method, target, &request, payload.into()).await;
        assert_eq!(reply.status, 200, "{method} {target}");
        assert_eq!(reply.body["status"], expected, "{method} {target}");
        settle().await;
        assert!(rows(&platform_db, &project_db).await == before, "dry run changed stored state");
        assert_eq!(cache.writes(), 0);
        // A shadow peeks at abuse counters on invitations and acceptance.
        // Check each request separately without logging Redis keys.
        let observed = effects(&commands);
        let limited = (method == "POST" && target.ends_with("/memberships")) || target.ends_with("/status");
        assert!(
            observed.iter().all(|command| limited && command.starts_with("GET abuse__")),
            "unexpected Redis activity during {method} {target}"
        );
        commands.lock().unwrap().clear();
        assert_eq!(shadow.blocked_total(), 0);
    }
    assert_eq!(notifications.count(), 0, "a dry run notified email verification listeners");
    remove_databases("shadow-updates");
}
