# Getting started with `utopia-feed`

`utopia-feed` implements pull-based CloudEvents v1.0 event feeds ([http-feeds.org](https://www.http-feeds.org/)). A producer appends events to a store, a server hands them out in batches, and a consumer reads them and keeps its position in a cursor. In Redis, a feed lives in a stream under `feed:<name>` and each consumer's cursor under `feed:<name>:cursor:<consumer>`.

## Producing and serving events

```rust
use serde_json::json;
use utopia_feed::{MemoryStore, Producer, Server};

# tokio::runtime::Runtime::new().unwrap().block_on(async {
let store = MemoryStore::new("edge")?;
let producer = Producer::new(store, "urn:appwrite:cloud:fra")?;

let first_id = producer
    .produce(
        "io.appwrite.edge.invalidate-rule",
        json!({ "domain": "site.appwrite.network", "isAppwriteNetwork": true }),
        Some("fra"),
    )
    .await?;

let server = Server::new(producer.store());
let batch = server.serve(None, Some(10), Some(0)).await?;
assert_eq!(batch.len(), 1);
assert_eq!(batch.last_id(), Some(first_id.as_str()));
assert_eq!(batch.cache_control(false), "no-store");
# Ok::<(), utopia_feed::Error>(())
# }).unwrap();
```

## Consuming with a durable cursor

```rust
use std::sync::Arc;
use serde_json::json;
use utopia_feed::{Consumer, MemoryCursor, MemoryStore, Producer};

# tokio::runtime::Runtime::new().unwrap().block_on(async {
let store = Arc::new(MemoryStore::new("edge")?);
let producer = Producer::new(store.clone(), "urn:appwrite:cloud:fra")?;
producer
    .produce("io.appwrite.edge.invalidate-runtime", json!({ "deploymentId": "dep-1" }), Some("fra"))
    .await?;

let mut consumer = Consumer::new(store, MemoryCursor::new(), "edge-fra")?;
let mut seen = Vec::new();
let handled = consumer
    .consume(|event| {
        seen.push(event.event_type);
        async { Ok::<bool, utopia_feed::Error>(true) }
    })
    .await?;

assert_eq!(handled, 1);
assert_eq!(seen, vec!["io.appwrite.edge.invalidate-runtime"]);
# Ok::<(), utopia_feed::Error>(())
# }).unwrap();
```

## Redis Streams

```rust,no_run
use serde_json::json;
use utopia_feed::{Producer, RedisStore};

# async fn example() -> utopia_feed::Result<()> {
let store = RedisStore::connect("redis://queue-dragonfly:6379", "edge").await?;
let producer = Producer::new(store, "urn:appwrite:cloud:fra")?;
producer
    .produce("io.appwrite.edge.invalidate", json!({ "tags": { "project": "p1" } }), Some("fra"))
    .await?;
# Ok(())
# }
```
