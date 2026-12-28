# Utopia ClickHouse

Async ClickHouse HTTP client for bulk inserts, built on `utopia-client`, `utopia-dsn`, and `utopia-query`.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-clickhouse = { git = "https://github.com/appwrite/appwrite" }
```

Connect from a `clickhouse://`, `http://`, or `https://` DSN (with optional `?secure=true`), configure any ClickHouse HTTP settings and retry delays, and insert batches through `utopia-query`:

```rust,no_run
use std::time::Duration;
use utopia_clickhouse::Client;
use utopia_query::{Array, Value};

# async fn example() -> utopia_clickhouse::Result<()> {
let client = Client::from_dsn("clickhouse://default:secret@localhost:8123/analytics")?
    .with_deduplicate()
    .with_retries([Duration::from_secs(1), Duration::from_secs(3)]);

// Fixed-schema batch (columns inferred from first row or passed explicitly)
let mut row = Array::default();
row.set("id".into(), Value::Int(1));
client.insert("events", [Value::Array(row)], Vec::new()).await?;

// Sparse/heterogeneous JSONEachRow batch (no column list, omitted keys take ClickHouse defaults)
let mut sparse = Array::default();
sparse.set("id".into(), Value::Int(2));
client.insert_sparse("events", [Value::Array(sparse)]).await?;

// Pre-serialized NDJSON body with a utopia-query-quoted envelope
client.insert_json_each_row("events", "{\"id\":3}\n").await?;
# Ok(())
# }
```

## Contributing

Development happens in [appwrite/appwrite](https://github.com/appwrite/appwrite), where this crate lives at [`crates/utopia/clickhouse`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/clickhouse).

```bash
cargo test -p utopia-clickhouse
cargo clippy -p utopia-clickhouse --all-targets -- -D warnings
cargo fmt --all --check
```

## License

BSD-3-Clause. See [LICENSE](LICENSE).
