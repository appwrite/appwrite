# Getting started

`utopia-client` is an async HTTP/1.1 + TLS client built on `hyper`, `hyper-rustls` (`aws-lc-rs`) and `utopia-async`. It gives services and workers one client for both internal endpoints (ClickHouse, internal APIs) and untrusted user URLs (webhooks, migrations).

## Send a request

Create a [`Client`] once and reuse it across requests so keep-alive connections stay pooled.

```rust,no_run
use std::time::Duration;

use utopia_client::Client;

# async fn run() -> Result<(), utopia_client::Error> {
let client = Client::new()
    .with_timeout(Duration::from_secs(30))
    .with_pool_idle_timeout(Duration::from_secs(5));

let response = client
    .post("http://clickhouse:8123/")
    .query(&[("query", "INSERT INTO `events` FORMAT JSONEachRow"), ("async_insert", "0")])
    .header("content-type", "application/x-ndjson")
    .body("{\"id\":\"1\"}\n")
    .send()
    .await?;

assert!(response.status().is_success());
# Ok(())
# }
```

## Fetch untrusted URLs safely (SSRF protection)

Attach [`PublicInternet`] via `with_destinations`. The transport checks every resolved IP address right before opening the TCP socket, on the initial request and on every redirect hop.

```rust
use std::sync::Arc;
use std::time::Duration;

use utopia_client::{Client, Destinations, IpRange, PublicInternet};

let public_only = PublicInternet::new();
assert!(!public_only.allows("169.254.169.254".parse().unwrap()));
assert!(public_only.allows("1.1.1.1".parse().unwrap()));

// Optionally admit specific private ranges alongside the public internet.
let with_internal = PublicInternet::with_allowed([IpRange::parse("10.0.0.0/8")?]);
let client = Client::new()
    .with_destinations(Arc::new(with_internal))
    .with_timeout(Duration::from_secs(15))
    .with_follow_redirects(true);
# drop(client);
# Ok::<(), utopia_client::Error>(())
```

## Stream a response with a byte limit

Use `stream` (or `stream_with` to inspect headers before reading the body). Returning an error from the callback aborts the transfer immediately.

```rust,no_run
use utopia_client::Client;

# async fn run() -> Result<(), utopia_client::Error> {
let client = Client::new();
let mut body = Vec::new();
let response = client
    .get("https://example.com/payload")
    .stream(|chunk| {
        if body.len() + chunk.len() > 5 * 1024 * 1024 {
            return Err("Maximum response size exceeded".into());
        }
        body.extend_from_slice(&chunk);
        Ok(())
    })
    .await?;
assert!(response.body().is_empty());
# Ok(())
# }
```

## Retry idempotent failures

Wrap [`HyperAdapter`] in [`Retry`] with [`Backoff`] to retry transient network failures and `429`/`502`/`503`/`504` responses with exponential backoff and full jitter.

```rust
use std::time::Duration;

use utopia_client::{Backoff, Client, HyperAdapter, Retry};

let backoff = Backoff::new()
    .with_max_attempts(3)
    .with_base_delay(Duration::from_millis(100))
    .with_max_delay(Duration::from_secs(5));
let client = Client::with_adapter(Retry::new(HyperAdapter::new(), backoff))
    .with_timeout(Duration::from_secs(10));
# drop(client);
```
