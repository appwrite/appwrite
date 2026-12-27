//! `GET /v1/messaging/topics/:topicId/subscribers[/:subscriberId]` against PHP's
//! `Modules/Messaging/Http/Topics/Subscribers` and `Response\Model\Subscriber`.

mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::time::Duration;

use appwrite_core::platform::DefaultHooks;
use php_std::types::Value as Cached;
use support::{
    Commands, document, fake_redis, get, key, platform_on, pools_of, query, remove_databases, seed, sequence, serving,
};
use utopia_cache::{Adapter, Memory, Result, Snapshot};
use utopia_database::{Document, Value};

#[utopia_async::test]
async fn subscribers_carry_their_target_and_user_name() {
    let (platform, _) = serving("subscribers").await;
    let key = key(&["subscribers.read"]);
    let headers = [("x-appwrite-key", key.as_str())];

    let ada = get(&platform, "/v1/messaging/topics/t1/subscribers/sb1", &headers).await;
    assert_eq!(ada.status, 200, "{}", ada.body);
    assert_eq!(
        ada.keys(),
        ["$id", "$createdAt", "$updatedAt", "targetId", "target", "userId", "userName", "topicId", "providerType"]
    );
    assert_eq!(ada.body["userName"], "Ada");
    let target = ada.body["target"].as_object().unwrap();
    let keys: Vec<&str> = target.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        ["$id", "$createdAt", "$updatedAt", "name", "userId", "providerId", "providerType", "identifier", "expired"]
    );
    assert_eq!((&target["$id"], &target["providerId"]), (&"tg1".into(), &"pr1".into()));
    assert!(target["$createdAt"].as_str().unwrap().ends_with("+00:00"));

    // A deleted target: the target's defaults and no user name.
    let gone = get(&platform, "/v1/messaging/topics/t1/subscribers/sb3", &headers).await;
    assert_eq!(gone.body["userName"], "");
    assert_eq!(gone.body["target"]["$id"], "");
    assert!(gone.body["target"]["providerId"].is_null(), "{}", gone.body);

    for (target, refusal) in [
        ("/v1/messaging/topics/t1/subscribers/sb4", "subscriber_not_found"),
        ("/v1/messaging/topics/t1/subscribers/nope", "subscriber_not_found"),
        ("/v1/messaging/topics/nope/subscribers/sb1", "topic_not_found"),
        ("/v1/messaging/topics/nope/subscribers", "topic_not_found"),
    ] {
        assert_eq!(get(&platform, target, &headers).await.refusal(), (404, refusal), "{target}");
    }

    let list = get(&platform, "/v1/messaging/topics/t1/subscribers", &headers).await;
    assert_eq!(list.keys(), ["total", "subscribers"]);
    assert_eq!(list.body["total"], 3);
    let names: Vec<&str> =
        list.body["subscribers"].as_array().unwrap().iter().map(|s| s["userName"].as_str().unwrap()).collect();
    assert_eq!(names, ["Ada", "Grace", ""]);
    assert_eq!(list.body["subscribers"][0], ada.body);
    let filter = query(r#"{"method":"equal","attribute":"providerType","values":["sms"]}"#);
    let list = get(&platform, &format!("/v1/messaging/topics/t1/subscribers?{filter}"), &headers).await;
    assert_eq!((list.body["total"].clone(), list.body["subscribers"][0]["$id"].clone()), (1.into(), "sb2".into()));
    // A cursor is any subscriber, as PHP reads it without the topic.
    let cursor = query(r#"{"method":"cursorAfter","values":["sb1"]}"#);
    let list = get(&platform, &format!("/v1/messaging/topics/t1/subscribers?{cursor}"), &headers).await;
    assert_eq!(list.body["subscribers"].as_array().unwrap().len(), 2, "{}", list.body);
    let cursor = query(r#"{"method":"cursorAfter","values":["nope"]}"#);
    let list = get(&platform, &format!("/v1/messaging/topics/t1/subscribers?{cursor}"), &headers).await;
    assert_eq!(list.refusal(), (400, "general_cursor_not_found"));
    assert_eq!(list.body["message"], "Subscriber 'nope' for the 'cursor' value not found.");
    remove_databases("subscribers");
}

/// The most reads of the page's targets a [`Counting`] cache served at the same time.
#[derive(Default)]
struct Reads {
    running: AtomicUsize,
    most: AtomicUsize,
}

/// A cache in memory that takes a millisecond per read and counts those of [`Reads`].
struct Counting(Memory, Arc<Reads>);

impl Counting {
    async fn read(&self, key: &str) {
        if !key.contains("page-target") {
            return;
        }
        self.1.most.fetch_max(self.1.running.fetch_add(1, SeqCst) + 1, SeqCst);
        utopia_async::sleep(Duration::from_millis(1)).await;
        self.1.running.fetch_sub(1, SeqCst);
    }
}

impl Adapter for Counting {
    async fn load(&self, key: &str, ttl: i64, hash: &str) -> Result<Option<Cached>> {
        self.read(key).await;
        self.0.load(key, ttl, hash).await
    }

    async fn save(&self, key: &str, data: &Cached, hash: &str, ttl: i64) -> Result<bool> {
        self.0.save(key, data, hash, ttl).await
    }

    async fn touch(&self, key: &str, hash: &str) -> Result<bool> {
        self.0.touch(key, hash).await
    }

    async fn list(&self, key: &str) -> Result<Vec<String>> {
        self.0.list(key).await
    }

    async fn purge(&self, key: &str, hash: &str) -> Result<bool> {
        self.0.purge(key, hash).await
    }

    async fn flush(&self) -> Result<bool> {
        self.0.flush().await
    }

    async fn ping(&self) -> Result<bool> {
        self.0.ping().await
    }

    async fn size(&self) -> Result<i64> {
        self.0.size().await
    }

    fn name(&self, key: Option<&str>) -> &str {
        self.0.name(key)
    }

    fn supports_versioning(&self) -> bool {
        self.0.supports_versioning()
    }

    async fn version(&self, key: &str) -> Result<String> {
        self.0.version(key).await
    }

    async fn load_versioned(&self, key: &str) -> Result<Snapshot> {
        self.read(key).await;
        self.0.load_versioned(key).await
    }

    async fn peek_versioned(&self, key: &str) -> Result<Option<Snapshot>> {
        self.read(key).await;
        self.0.peek_versioned(key).await
    }

    async fn compare_and_swap(&self, key: &str, data: &Cached, hash: &str, version: &str) -> Result<Option<String>> {
        self.0.compare_and_swap(key, data, hash, version).await
    }
}

/// A long page reads its targets at most 8 at a time and keeps the subscribers' order; every
/// tenth target is gone.
#[utopia_async::test]
async fn a_long_page_reads_a_limited_number_of_targets_at_once() {
    let pools = pools_of("page", 20).await;
    let seeded = seed(&pools).await;
    let reads = Arc::new(Reads::default());
    let cache = Arc::new(Counting(Memory::new(), reads.clone()));
    let platform = platform_on(&pools, fake_redis(Commands::default()), None, Arc::new(DefaultHooks), cache).await;
    let db = &seeded.project;
    let mut topics = Vec::new();
    for id in ["full", "empty"] {
        let topic = document(id, &[], &[("name", Value::from(id))]);
        topics.push(sequence(&db.create_document("topics", topic).await.unwrap()));
    }
    let target = |i: usize| format!("page-target-{i}");
    let targets: Vec<Document> = (0..1000)
        .filter(|i| i % 10 != 0)
        .map(|i| {
            document(&target(i), &[], &[("userId", Value::from("u1")), ("identifier", Value::from(target(i).as_str()))])
        })
        .collect();
    db.create_documents("targets", targets, 100, None).await.unwrap();
    let subscribers: Vec<Document> = (0..1000)
        .map(|i| {
            let fields = [
                ("topicId", Value::from("full")),
                ("topicInternalId", Value::from(topics[0].as_str())),
                ("targetId", Value::from(target(i).as_str())),
                ("userId", Value::from("u1")),
            ];
            document(&format!("page-{i}"), &[], &fields)
        })
        .collect();
    db.create_documents("subscribers", subscribers, 100, None).await.unwrap();

    let key = key(&["subscribers.read"]);
    let headers = [("x-appwrite-key", key.as_str())];
    let page = query(r#"{"method":"limit","values":[1000]}"#);
    for read in ["cold", "warm"] {
        let list = get(&platform, &format!("/v1/messaging/topics/full/subscribers?{page}"), &headers).await;
        assert_eq!((list.status, &list.body["total"]), (200, &1000.into()), "{read}");
        let subscribers = list.body["subscribers"].as_array().unwrap();
        assert_eq!(subscribers.len(), 1000, "{read}");
        for (i, subscriber) in subscribers.iter().enumerate() {
            let (identifier, name) = if i % 10 == 0 { (String::new(), "") } else { (target(i), "Ada") };
            assert_eq!(subscriber["$id"], format!("page-{i}"), "{read}");
            assert_eq!(subscriber["target"]["$id"], identifier, "{read}");
            assert_eq!(subscriber["userName"], name, "{read}");
        }
        let most = reads.most.swap(0, SeqCst);
        assert!((2..=8).contains(&most), "{read}: {most} at once");
    }
    let empty = get(&platform, "/v1/messaging/topics/empty/subscribers", &headers).await;
    assert_eq!((empty.status, empty.body), (200, serde_json::json!({ "total": 0, "subscribers": [] })));
    remove_databases("page");
}
