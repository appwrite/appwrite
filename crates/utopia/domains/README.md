# Utopia Domains

[![Discord](https://img.shields.io/discord/564160730845151244?label=discord)](https://discord.gg/GSeTUeA)

Domain names split against the Public Suffix List.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-domains = { git = "https://github.com/appwrite/appwrite" }
```

## Split a domain into its parts

`Domain::new` lower-cases the name and finds its public suffix. `registerable` is what someone actually owns: empty when the suffix is unknown.

```rust
use utopia_domains::Domain;

let domain = Domain::new("Shop.Example.CO.UK")?;

assert_eq!(domain.get(), "shop.example.co.uk");
assert_eq!(domain.tld(), "uk");
assert_eq!(domain.suffix(), "co.uk");
assert_eq!(domain.name(), "example");
assert_eq!(domain.sub(), "shop");
assert_eq!(domain.registerable(), "example.co.uk");
assert!(domain.is_known() && domain.is_icann());
```

## Tell private platforms and test domains apart

The list also has a private section for platforms that hand out subdomains (`github.io`, cloud providers): each user's site is then its own registrable domain. Test and local names have no suffix at all.

```rust
use utopia_domains::Domain;

let site = Domain::new("my-site.github.io")?;
assert!(site.is_private());
assert_eq!(site.registerable(), "my-site.github.io");

let local = Domain::new("api.localhost")?;
assert!(local.is_test() && !local.is_known());
assert_eq!(local.registerable(), "");
```

## Contributing

### Test

```bash
cargo test -p utopia-domains
cargo clippy -p utopia-domains --all-targets -- -D warnings
cargo fmt --all --check
```

### Compare with PHP

The utopia PHP extension serves this crate as `Utopia\Domains\Domain`, which no longer has a PHP implementation. `crates/extension/tests/run.sh` runs `packages/domains/tests` on it in the development image.

### Public Suffix List

`data/public-suffix-list.txt` is the embedded Public Suffix List in the crate's format. Refresh it from the repository root with:

```bash
php packages/domains/data/import.php
```

## Optional features

Enable `validators` for `validator::registrable_domain` (lowercase host under a known suffix) and `validator::public_domain` (known suffix or explicitly allowed host, including URLs). Enable `registrar` for the async registrar interface. Both are off by default.

```rust
use utopia_domains::registrar::{Mock, Registrar, Registration};

let registrar = Mock::default();
let quote = registrar.get_price("example.com", 1, Registration::New, 3600).await?;
assert_eq!(quote.price, 12.99);
```

Treat `Error::Unconfirmed` as a change that may already have happened. Check provider records before trying again. An empty order ID in that error means the response lacked an order number. Use a separate cache per registrar. Like PHP, the mock caches by domain alone, so purge it before changing the term or registration type.

### Name.com

With `registrar`, construct `NameCom::new(username, token)`. Use `with_client` for a single-attempt transport and `with_timeout` for the total deadline (default ten seconds). Availability primes the price cache for the minimum term. Each term records separate prices for new registrations, renewals and transfers. Cancellation returns false without sending a request. PHP reports success for this no-op. Purchases and transfers request WHOIS privacy. Changes require explicit confirmation, including the returned nameservers or changed domain fields. `get_delegation_signers`, `add_delegation_signer` and `remove_delegation_signer` manage the DS records that turn on DNSSEC. Provider diagnostics are filtered to avoid exposing contact details.

### OpenSRS

`OpenSrs::new(key, username, password)` uses Horizon by default. It signs the complete XCP envelope. Use `with_endpoint` to select an HTTPS origin and `with_client` for a single-attempt transport. Privacy changes are unsupported. Cancellation applies to the account's pending and declined orders. PHP caches by domain alone. Rust deliberately keys each quote by domain, term and order type to prevent a renewal or multi-year lookup from reusing a one-year registration price. Purge individual quotes with keys such as `example.net_5_renewal`.

PHP sends 2022 for every renewal. Rust first looks up the domain and sends the year from `registry_expiredate` as `currentexpirationyear`. A failed lookup or a missing or invalid date stops the renewal before any paid request. A successful order requires a complete response with a positive acknowledgement and an ID.

## License

BSD-3-Clause. See [LICENSE](LICENSE).
