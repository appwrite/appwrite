//! Shadow mode (`appwrite_core::shadow`): every Messaging read served by a shadow process writes
//! nothing to the databases and attempts no write the guards have to refuse, and answers as the
//! same read does live. Every Messaging write is left to PHP: a shadow process refuses it.

mod support;

use std::sync::Arc;

use appwrite_core::platform::DefaultHooks;
use appwrite_core::shadow::Shadow;
use support::{Commands, all_rows, fake_redis, get, key, platform_with, pools, remove_databases, seed, send};

const READS: [&str; 9] = [
    "/v1/messaging/providers",
    "/v1/messaging/providers/pr1",
    "/v1/messaging/topics",
    "/v1/messaging/topics/t1",
    "/v1/messaging/topics/t1/subscribers",
    "/v1/messaging/topics/t1/subscribers/sb1",
    "/v1/messaging/messages",
    "/v1/messaging/messages/m1/targets",
    "/v1/messaging/messages/m2",
];

const WRITES: [(&str, &str); 4] = [
    ("POST", "/v1/messaging/topics"),
    ("DELETE", "/v1/messaging/topics/t1"),
    ("POST", "/v1/messaging/messages/email"),
    ("DELETE", "/v1/messaging/providers/pr1"),
];

#[utopia_async::test]
async fn shadow_messaging_reads_write_nothing() {
    let pools = pools("shadow").await;
    let seeded = seed(&pools).await;
    let before = all_rows(&seeded.platform, &seeded.project).await;
    let key = key(&["providers.read", "topics.read", "subscribers.read", "messages.read"]);
    let headers = [("x-appwrite-key", key.as_str())];

    let commands = Commands::default();
    let shadow = Arc::new(Shadow::default());
    let shadowed =
        platform_with(&pools, fake_redis(commands.clone()), Some(shadow.clone()), Arc::new(DefaultHooks)).await;
    let mut shadow_bodies = Vec::new();
    for target in READS {
        let answer = get(&shadowed, target, &headers).await;
        assert_eq!(answer.status, 200, "{target}: {}", answer.body);
        shadow_bodies.push(answer.body);
    }
    for (method, target) in WRITES {
        let answer = send(&shadowed, method, target, &headers).await;
        assert_eq!(answer.status, 405, "{method} {target}: {}", answer.body);
    }
    assert_eq!(get(&shadowed, "/v1/messaging/topics/nope", &headers).await.status, 404);
    utopia_async::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(all_rows(&seeded.platform, &seeded.project).await, before, "a shadow read changed the databases");
    assert_eq!(shadow.blocked_total(), 0, "a shadow read attempted a write the guards had to refuse");

    let live = platform_with(&pools, fake_redis(Commands::default()), None, Arc::new(DefaultHooks)).await;
    for (target, shadow_body) in READS.iter().zip(&shadow_bodies) {
        let answer = get(&live, target, &headers).await;
        assert_eq!(answer.status, 200, "{target}: {}", answer.body);
        assert_eq!(&answer.body, shadow_body, "{target}: live and shadow answers differ");
    }
    remove_databases("shadow");
}
