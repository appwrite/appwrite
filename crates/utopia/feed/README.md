# Utopia Feed

CloudEvents v1.0 pull-based event feeds ([http-feeds.org](https://www.http-feeds.org/)) over Redis Streams, memory, and HTTP, wire-compatible with `utopia-php/feed`.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-feed = { git = "https://github.com/appwrite/appwrite" }
```

```rust
use serde_json::json;
use utopia_feed::{MemoryStore, Producer, Server};

# tokio::runtime::Runtime::new().unwrap().block_on(async {
let store = MemoryStore::new("edge")?;
let producer = Producer::new(store, "urn:appwrite:cloud:fra")?;
let id = producer
    .produce(
        "io.appwrite.edge.invalidate-rule",
        json!({ "domain": "example.com", "isAppwriteNetwork": false }),
        Some("fra"),
    )
    .await?;

let server = Server::new(producer.store());
let batch = server.read(None, 100).await?;
assert_eq!(batch.last_id(), Some(id.as_str()));
# Ok::<(), utopia_feed::Error>(())
# }).unwrap();
```

See [guide.md](guide.md) for Redis Streams, consumers, cursors, and remote HTTP feeds.

## Contributing

Development happens in [appwrite/appwrite](https://github.com/appwrite/appwrite), where this crate lives at [`crates/utopia/feed`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/feed).

```bash
cargo test -p utopia-feed
cargo clippy -p utopia-feed --all-targets -- -D warnings
cargo fmt --all --check
```

## License

BSD-3-Clause. See [LICENSE](LICENSE).
