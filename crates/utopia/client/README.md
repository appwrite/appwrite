# Utopia Client

> [!IMPORTANT]
> This repository is a read-only mirror of [`crates/utopia/client`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/client) in [appwrite/appwrite](https://github.com/appwrite/appwrite). Development happens there — please open issues and pull requests against appwrite/appwrite.

[![Discord](https://img.shields.io/discord/564160730845151244?label=discord)](https://discord.gg/GSeTUeA)

An async HTTP/1.1 + TLS client over `hyper`, `hyper-rustls` and `utopia-async` with SSRF destination enforcement, custom TLS configuration, RFC 3986 redirects, response streaming, retries and W3C `traceparent` propagation.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-client = { git = "https://github.com/utopia-rs/client" }
```

See [`guide.md`](guide.md) for usage examples covering pooled requests, SSRF destination policies (`PublicInternet`), streaming with byte caps, TLS configuration and retries.

## Contributing

Development happens in [appwrite/appwrite](https://github.com/appwrite/appwrite), where this crate lives at [`crates/utopia/client`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/client).

```bash
cargo test -p utopia-client
cargo clippy -p utopia-client --all-targets --all-features -- -D warnings
cargo fmt --all --check
```

## License

BSD-3-Clause. See [LICENSE](LICENSE).
