use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use utopia_client::Client as HttpClient;
use utopia_feed::{
    Appendable, Batch, CloudEvent, Consumer, Cursor, Error, ExtensionValue, MEDIA_TYPE, MemoryCursor, MemoryStore,
    NoneCursor, NoneStore, Producer, Readable, Remote, Server, Start, TIP, format_rfc3339_millis, id, key,
};

#[test]
fn id_round_trip_and_after() {
    assert!(id::is_valid("1760000000000-0"));
    assert!(!id::is_valid(""));
    assert!(!id::is_valid("$"));
    assert!(!id::is_valid("abc-0"));
    assert!(!id::is_valid("1-2-3"));

    assert_eq!(id::decode("1760000000000-4").unwrap(), (1_760_000_000_000, 4));
    assert_eq!(id::encode(1_760_000_000_000, 4), "1760000000000-4");
    assert_eq!(id::after("1760000000000-4").unwrap(), "1760000000000-5");
    assert!(id::after(&format!("1-{}", u64::MAX)).is_err());
}

#[test]
fn key_escapes_percent_and_colon_reversibly() {
    assert_eq!(key::feed("edge"), "feed:edge");
    assert_eq!(key::feed("a:b%c"), "feed:a%3Ab%25c");
    assert_eq!(key::cursor("edge:fra", "worker:1%"), "feed:edge%3Afra:cursor:worker%3A1%25");
    assert_eq!(key::tip("edge"), "feed:edge:tip");
}

#[test]
fn cloudevent_flat_fields_match_php_wire_format() {
    let event = CloudEvent::new(
        "io.appwrite.edge.invalidate-rule",
        "urn:appwrite:cloud:fra",
        json!({ "domain": "example.com", "isAppwriteNetwork": false }),
    )
    .with_subject("fra")
    .with_time(format_rfc3339_millis(1_764_442_800_042));

    let fields = event.encode_fields().unwrap();
    let map: BTreeMap<String, String> = fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect();

    assert_eq!(map["type"], "io.appwrite.edge.invalidate-rule");
    assert_eq!(map["source"], "urn:appwrite:cloud:fra");
    assert_eq!(map["subject"], "fra");
    assert_eq!(map["datacontenttype"], "application/json");
    assert_eq!(map["dataschema"], "");
    assert_eq!(map["time"], "2025-11-29T19:00:00.042Z");
    assert_eq!(map["extensions"], "[]");

    let decoded = CloudEvent::decode_fields("1764442800042-0".to_owned(), &map).unwrap();
    assert_eq!(decoded.specversion, "1.0");
    assert_eq!(decoded.id, "1764442800042-0");
    assert_eq!(decoded.event_type, event.event_type);
    assert_eq!(decoded.source, event.source);
    assert_eq!(decoded.subject, Some("fra".to_owned()));
    assert_eq!(decoded.datacontenttype, Some("application/json".to_owned()));
    assert_eq!(decoded.data, event.data);
    assert!(decoded.extensions.is_empty());

    // Extension filtering drops reserved, uppercase, and non-scalar keys while keeping valid ones.
    let mut poisoned = map;
    poisoned.insert(
        "extensions".to_owned(),
        r#"{"region":"fra","retries":2,"active":true,"BadKey":"drop","id":"drop","nested":{"a":1}}"#.to_owned(),
    );
    let restored = CloudEvent::decode_fields("1764442800042-1".to_owned(), &poisoned).unwrap();
    assert_eq!(restored.extensions.get("region"), Some(&ExtensionValue::String("fra".to_owned())));
    assert_eq!(restored.extensions.get("retries"), Some(&ExtensionValue::Int(2)));
    assert_eq!(restored.extensions.get("active"), Some(&ExtensionValue::Bool(true)));
    assert!(!restored.extensions.contains_key("BadKey"));
    assert!(!restored.extensions.contains_key("id"));
    assert!(!restored.extensions.contains_key("nested"));
}

#[tokio::test]
async fn producer_memory_store_server_and_batch_cache_control() {
    assert!(Producer::new(MemoryStore::new("edge").unwrap(), "").is_err());

    let store = Arc::new(MemoryStore::with_options("edge", 2, Duration::from_millis(10)).unwrap());
    let producer = Producer::new(store.clone(), "urn:appwrite:cloud:fra").unwrap();

    // publish() overwrites source and fills time when missing.
    let foreign = CloudEvent::new("io.appwrite.edge.invalidate", "urn:other", json!({"tags": {"a": "1"}}));
    let id1 = producer.publish(&foreign).await.unwrap();
    let id2 = producer
        .produce("io.appwrite.edge.invalidate-runtime", json!({"deploymentId": "d2"}), Some("syd"))
        .await
        .unwrap();
    let id3 =
        producer.produce("io.appwrite.edge.invalidate-rule", json!({"domain": "a.com"}), Some("fra")).await.unwrap();

    // Retention max_size = 2 keeps only id2 and id3.
    let server = Server::new(store.clone());
    assert_eq!(server.tip().await.unwrap().as_deref(), Some(id3.as_str()));

    let full = server.serve(None, Some(2), Some(0)).await.unwrap();
    assert_eq!(full.len(), 2);
    assert_eq!(full.events()[0].id, id2);
    assert_eq!(full.events()[0].source, "urn:appwrite:cloud:fra");
    assert!(full.events()[0].time.is_some());
    assert_eq!(full.last_id(), Some(id3.as_str()));
    assert_eq!(full.cache_control(false), "private, max-age=31536000");
    assert_eq!(full.cache_control(true), "public, max-age=31536000");

    // Partial or empty batches must never be cached.
    let partial = server.serve(Some(&id2), Some(10), Some(0)).await.unwrap();
    assert_eq!(partial.len(), 1);
    assert_eq!(partial.cache_control(true), "no-store");

    let empty = server.serve(Some(TIP), Some(10), Some(0)).await.unwrap();
    assert!(empty.is_empty());
    assert_eq!(empty.cache_control(true), "no-store");
    assert_eq!(empty.to_json_value(), json!([]));

    // Invalid lastEventId is rejected.
    assert!(matches!(server.serve(Some("not-an-id"), Some(10), Some(0)).await, Err(Error::Invalid(_))));
    let _ = id1;

    // Long poll returns promptly once a new event arrives.
    let writer = producer;
    let poll_store = store.clone();
    let poller = tokio::spawn(async move {
        let server = Server::new(poll_store);
        server.serve(Some(TIP), Some(10), Some(1_000)).await
    });
    tokio::time::sleep(Duration::from_millis(25)).await;
    let id4 = writer
        .produce("io.appwrite.edge.invalidate-runtime", json!({"deploymentId": "d4"}), Some("fra"))
        .await
        .unwrap();
    let polled: Batch = poller.await.unwrap().unwrap();
    assert_eq!(polled.len(), 1);
    assert_eq!(polled.last_id(), Some(id4.as_str()));
}

#[tokio::test]
async fn consumer_advances_stops_on_false_and_respects_external_cursor_moves() {
    let store = Arc::new(MemoryStore::new("edge").unwrap());
    let cursor = Arc::new(MemoryCursor::new());
    let producer = Producer::new(store.clone(), "urn:appwrite:cloud:fra").unwrap();

    let id1 = producer.produce("evt.one", json!({}), None).await.unwrap();
    let id2 = producer.produce("evt.two", json!({}), None).await.unwrap();
    let id3 = producer.produce("evt.three", json!({}), None).await.unwrap();

    // Start::Tip sees nothing until new events arrive.
    let mut tip_consumer = Consumer::new(store.clone(), NoneCursor, "tip-reader").unwrap().with_start(Start::Tip);
    let handled = tip_consumer.consume(|_| async { Ok::<bool, Error>(true) }).await.unwrap();
    assert_eq!(handled, 0);

    // Returning Ok(false) on the 2nd event advances past the 1st and re-delivers the 2nd next run.
    let mut consumer = Consumer::new(store.clone(), cursor.clone(), "worker").unwrap();
    let mut seen = Vec::new();
    let handled = consumer
        .consume(|event| {
            let stop = event.event_type == "evt.two";
            if !stop {
                seen.push(event.id);
            }
            async move { Ok::<bool, Error>(!stop) }
        })
        .await
        .unwrap();
    assert_eq!(handled, 1);
    assert_eq!(seen, vec![id1.clone()]);
    assert_eq!(consumer.position().await.unwrap(), Some(id1.as_str()));

    // consume_chunk with Ok(false) leaves position untouched; Ok(true) advances to id3.
    let count = consumer
        .consume_chunk(|events| async move {
            assert_eq!(events.len(), 2);
            Ok::<bool, Error>(false)
        })
        .await
        .unwrap();
    assert_eq!(count, 0);
    assert_eq!(consumer.position().await.unwrap(), Some(id1.as_str()));

    let count = consumer
        .consume_chunk(|events| async move {
            assert_eq!(events.len(), 2);
            Ok::<bool, Error>(true)
        })
        .await
        .unwrap();
    assert_eq!(count, 2);
    assert_eq!(consumer.position().await.unwrap(), Some(id3.as_str()));

    // Seek validates IDs and refuses `$`, then resets cleanly.
    assert!(consumer.seek(TIP).await.is_err());
    consumer.seek(&id2).await.unwrap();
    assert_eq!(consumer.position().await.unwrap(), Some(id2.as_str()));

    // Another instance advancing the cursor prevents our stale advance from clobbering it.
    let external = cursor.clone();
    let id3_clone = id3.clone();
    let _ = consumer
        .consume(|_| {
            let external = external.clone();
            let id3_clone = id3_clone.clone();
            async move {
                external.save("edge", "worker", &id3_clone).await?;
                Ok::<bool, Error>(true)
            }
        })
        .await
        .unwrap();
    assert_eq!(cursor.load("edge", "worker").await.unwrap(), Some(id3));

    consumer.reset().await.unwrap();
    assert_eq!(consumer.position().await.unwrap(), None);

    // NoneStore is readable (empty) and refuses append.
    let none = NoneStore::new("disabled").unwrap();
    assert!(none.read(None, 10).await.unwrap().is_empty());
    assert!(none.tip().await.unwrap().is_none());
    assert!(matches!(none.append(&CloudEvent::new("t", "s", json!({}))).await, Err(Error::Unsupported(_))));

    // Zero limit returns no events rather than one, while still validating lastEventId.
    assert!(store.read(None, 0).await.unwrap().is_empty());
    assert!(matches!(store.read(Some("not-an-id"), 0).await, Err(Error::Invalid(_))));
}

struct FlakyCursor {
    inner: MemoryCursor,
    fail_advance: AtomicBool,
}

#[async_trait]
impl Cursor for FlakyCursor {
    async fn load(&self, feed: &str, consumer: &str) -> utopia_feed::Result<Option<String>> {
        self.inner.load(feed, consumer).await
    }

    async fn save(&self, feed: &str, consumer: &str, event_id: &str) -> utopia_feed::Result<()> {
        self.inner.save(feed, consumer, event_id).await
    }

    async fn advance(
        &self,
        feed: &str,
        consumer: &str,
        event_id: &str,
        expected: Option<&str>,
    ) -> utopia_feed::Result<bool> {
        if self.fail_advance.load(Ordering::Relaxed) {
            return Err(Error::transport("redis unreachable"));
        }
        self.inner.advance(feed, consumer, event_id, expected).await
    }

    async fn reset(&self, feed: &str, consumer: &str) -> utopia_feed::Result<()> {
        self.inner.reset(feed, consumer).await
    }
}

#[tokio::test]
async fn cursor_advance_error_does_not_skip_event_on_retry() {
    let store = Arc::new(MemoryStore::new("edge").unwrap());
    let producer = Producer::new(store.clone(), "urn:appwrite:cloud:fra").unwrap();
    let id1 = producer.produce("evt.one", json!({}), None).await.unwrap();

    let cursor = Arc::new(FlakyCursor { inner: MemoryCursor::new(), fail_advance: AtomicBool::new(true) });
    let mut consumer = Consumer::new(store, cursor.clone(), "worker").unwrap();

    // First run processes evt.one but fails writing the cursor.
    let err = consumer.consume(|_| async { Ok::<bool, Error>(true) }).await.unwrap_err();
    assert!(matches!(err, Error::Transport { .. }));
    assert_eq!(consumer.position().await.unwrap(), None);

    // Once the cursor recovers, retrying re-delivers evt.one and advances durably.
    cursor.fail_advance.store(false, Ordering::Relaxed);
    let mut seen = Vec::new();
    let handled = consumer
        .consume(|event| {
            seen.push(event.id);
            async { Ok::<bool, Error>(true) }
        })
        .await
        .unwrap();
    assert_eq!(handled, 1);
    assert_eq!(seen, vec![id1.clone()]);
    assert_eq!(consumer.position().await.unwrap(), Some(id1.as_str()));
}

#[tokio::test]
async fn remote_reads_http_feeds_and_handles_errors_and_partial_batches() {
    let seen_paths = Arc::new(Mutex::new(Vec::<(String, Option<String>)>::new()));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let recorded = seen_paths.clone();

    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let recorded = recorded.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let Ok(n) = stream.read(&mut buf).await else {
                    return;
                };
                let head = String::from_utf8_lossy(&buf[..n]);
                let first_line = head.lines().next().unwrap_or("");
                let target = first_line.split_whitespace().nth(1).unwrap_or("").to_owned();
                let accept = head.lines().find_map(|line| {
                    let (k, v) = line.split_once(':')?;
                    k.eq_ignore_ascii_case("accept").then(|| v.trim().to_owned())
                });
                recorded.lock().unwrap().push((target.clone(), accept));

                let (status, body) = if target.starts_with("/edge") {
                    (
                        200,
                        json!([
                            {
                                "specversion": "1.0",
                                "id": "1760000000000-0",
                                "type": "io.appwrite.edge.invalidate-rule",
                                "source": "urn:appwrite:cloud:fra",
                                "subject": "fra",
                                "data": { "domain": "example.com" }
                            },
                            {
                                "specversion": "1.0",
                                "id": "",
                                "type": "broken",
                                "source": "urn:appwrite:cloud:fra"
                            }
                        ])
                        .to_string(),
                    )
                } else if target.starts_with("/object") {
                    (200, "{}".to_owned())
                } else {
                    (503, "unavailable".to_owned())
                };

                let reply = format!(
                    "HTTP/1.1 {status} OK\r\nContent-Type: {MEDIA_TYPE}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(reply.as_bytes()).await;
            });
        }
    });

    let base = format!("http://{addr}");
    let remote = Remote::new(HttpClient::new(), &base, "edge").unwrap();
    assert!(matches!(remote.tip().await, Err(Error::Unsupported(_))));

    // Trailing malformed entry after a valid one truncates the batch rather than failing it.
    let events = remote.read(Some("1760000000000-0"), 25).await.unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].id, "1760000000000-0");
    assert_eq!(events[0].subject.as_deref(), Some("fra"));

    // An empty JSON object `{}` is rejected as a non-batch.
    let obj_remote = Remote::new(HttpClient::new(), &base, "object").unwrap();
    assert!(matches!(obj_remote.read(None, 10).await, Err(Error::Invalid(_))));

    // HTTP >= 400 surfaces Transport with status code.
    let err_remote = Remote::new(HttpClient::new(), &base, "boom").unwrap();
    match err_remote.read(None, 10).await {
        Err(Error::Transport { status, .. }) => assert_eq!(status, Some(503)),
        other => panic!("expected transport 503, got {other:?}"),
    }

    let paths = seen_paths.lock().unwrap();
    assert_eq!(paths[0], ("/edge?lastEventId=1760000000000-0&limit=25".to_owned(), Some(MEDIA_TYPE.to_owned())));
}

#[cfg(feature = "redis")]
#[tokio::test]
#[ignore = "needs REDIS_URL pointing at a Redis/Dragonfly server"]
async fn redis_store_and_cursor_round_trip() {
    use utopia_feed::{RedisCursor, RedisStore};

    let dsn = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".to_owned());
    let feed_name = format!(
        "utopia-feed-test-{}",
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    );

    let store = RedisStore::connect(&dsn, &feed_name).await.unwrap();
    let producer = Producer::new(store, "urn:appwrite:cloud:fra").unwrap();
    let id1 =
        producer.produce("io.appwrite.edge.invalidate-rule", json!({ "domain": "a.test" }), Some("fra")).await.unwrap();
    let id2 = producer
        .produce("io.appwrite.edge.invalidate-runtime", json!({ "deploymentId": "dep-1" }), Some("fra"))
        .await
        .unwrap();

    let server = Server::new(producer.store());
    assert_eq!(server.tip().await.unwrap().as_deref(), Some(id2.as_str()));

    let all = server.read(None, 10).await.unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all.events()[0].id, id1);
    assert_eq!(all.events()[1].id, id2);

    let after_first = server.read(Some(&id1), 10).await.unwrap();
    assert_eq!(after_first.len(), 1);
    assert_eq!(after_first.events()[0].id, id2);

    let cursor = RedisCursor::connect(&dsn).await.unwrap();
    assert_eq!(cursor.load(&feed_name, "c1").await.unwrap(), None);
    cursor.save(&feed_name, "c1", &id1).await.unwrap();
    assert_eq!(cursor.load(&feed_name, "c1").await.unwrap(), Some(id1.clone()));
    assert!(cursor.advance(&feed_name, "c1", &id2, Some(&id1)).await.unwrap());
    assert!(!cursor.advance(&feed_name, "c1", &id1, Some(&id1)).await.unwrap());
    cursor.reset(&feed_name, "c1").await.unwrap();
    assert_eq!(cursor.load(&feed_name, "c1").await.unwrap(), None);
}
