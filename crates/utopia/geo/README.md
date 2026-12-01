# Utopia Geo

Async IP geolocation HTTP client with bounded LRU caching and typed records.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-geo = { git = "https://github.com/appwrite/appwrite" }
```

```rust,no_run
use utopia_geo::Client;

# async fn example() -> utopia_geo::Result<()> {
let client = Client::new("http://appwrite-geo/v1")?.with_token("secret");

if let Some(record) = client.lookup("1.1.1.1").await {
    println!("{:?} {:?}", record.country_code, record.city);
}

let located = client.locate(["1.1.1.1", "8.8.8.8"]).await;
# let _ = located;
# Ok(())
# }
```

## Contributing

Development happens in [appwrite/appwrite](https://github.com/appwrite/appwrite), where this crate lives at [`crates/utopia/geo`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/geo).

```bash
cargo test -p utopia-geo
cargo clippy -p utopia-geo --all-targets -- -D warnings
cargo fmt --all --check
```

## License

BSD-3-Clause. See [LICENSE](LICENSE).
