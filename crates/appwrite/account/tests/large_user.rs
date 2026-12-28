//! A user whose cached document is large (hundreds of sessions, a few
//! targets) reads the same on every request, whichever way its document is
//! served: from the database, from a cache that keeps it in process, or
//! decoded from the cache's bytes.

mod support;

use std::sync::Arc;

use support::{ADA, Answer, Commands, fake_redis, get, platform, pools, remove_databases, seed, session};
use utopia_cache::{DynAdapter, Memory};
use utopia_database::{Database, Value};

/// Ada's sessions besides the two the seed gives her: enough for her cached
/// document to pass the size up to which the cache keeps decoded payloads
/// with the small ones.
const SESSIONS: usize = 400;

const READS: [&str; 6] = [
    "/v1/account",
    "/v1/account/prefs",
    "/v1/account/sessions",
    "/v1/account/sessions/current",
    "/v1/account/memberships",
    "/v1/account/identities",
];

/// Gives Ada [`SESSIONS`] more sessions and three targets.
async fn grow(db: &Database) {
    let ada = db.get_document("users", "u1", Vec::new(), false).await.unwrap();
    let sequence = ada.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    for i in 0..SESSIONS {
        let secret = format!("{i:064x}");
        let fields = [
            ("secret", Value::from(secret.as_str())),
            ("userAgent", Value::from("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/120.0")),
            ("ip", Value::from("203.0.113.7")),
            ("osName", Value::from("GNU/Linux")),
            ("clientName", Value::from("Chrome")),
        ];
        db.create_document("sessions", session(&format!("grown{i:04}"), "u1", &sequence, &fields)).await.unwrap();
    }
    for i in 0..3 {
        let fields = [
            ("userId", Value::from("u1")),
            ("userInternalId", Value::from(sequence.as_str())),
            ("providerType", Value::from("email")),
            ("identifier", Value::from(format!("ada{i}@example.com").as_str())),
        ];
        db.create_document("targets", support::document(&format!("target{i}"), &["user:u1"], &fields)).await.unwrap();
    }
}

/// Each read's status and body, read `times` times over.
async fn read_all(platform: &appwrite_core::platform::Platform, times: usize) -> Vec<Vec<(u16, serde_json::Value)>> {
    let mut rounds = Vec::new();
    for _ in 0..times {
        let mut round = Vec::new();
        for target in READS {
            let Answer { status, body, .. } = get(platform, target, &[ADA]).await;
            round.push((status, body));
        }
        rounds.push(round);
    }
    rounds
}

/// The reads of a platform over the databases of `test` and `cache`, each
/// read four times, against the reads of a platform with a cache of its own
/// that has not served them yet.
async fn reads_match(test: &str, cache: Arc<dyn DynAdapter>) {
    let pools = pools(test).await;
    let (_, db) = seed(&pools, "{}").await;
    grow(&db).await;
    let served = platform(&pools, cache, fake_redis(Commands::default()), None).await;
    // The first read records the access time; the reads after it change nothing.
    read_all(&served, 1).await;
    let rounds = read_all(&served, 4).await;

    let fresh = platform(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None).await;
    let expected = read_all(&fresh, 1).await.remove(0);
    for (target, (status, body)) in READS.iter().zip(&expected) {
        assert_eq!(*status, 200, "{target}: {body}");
    }
    assert_eq!(expected[2].1["total"], (SESSIONS + 2) as u64);
    assert_eq!(expected[2].1["sessions"].as_array().map(Vec::len), Some(SESSIONS + 2));
    assert_eq!(expected[0].1["targets"].as_array().map(Vec::len), Some(3));
    for (i, round) in rounds.iter().enumerate() {
        for ((target, got), want) in READS.iter().zip(round).zip(&expected) {
            assert_eq!(got, want, "{target}, read {}", i + 2);
        }
    }
    remove_databases(test);
}

#[utopia_async::test]
async fn a_large_user_reads_the_same_from_a_kept_document() {
    reads_match("large-user-memory", Arc::new(Memory::new())).await;
}

/// Over Redis with PHP's codec, so the user's document is decoded from the
/// cache's bytes: the first time, then from the decoded payload kept.
#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn a_large_user_reads_the_same_from_the_cache_bytes() {
    let url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".to_owned());
    // A database of its own, emptied, so no entry of another run is served.
    let client = utopia_cache::redis::Client::open(format!("{}/15", url.trim_end_matches('/'))).unwrap();
    let mut connection = utopia_cache::redis::aio::ConnectionManager::new(client).await.unwrap();
    let _: () = utopia_cache::redis::cmd("FLUSHDB").query_async(&mut connection).await.unwrap();
    reads_match("large-user-redis", Arc::new(utopia_cache::Redis::with_codec(connection, utopia_cache::Igbinary)))
        .await;
}
