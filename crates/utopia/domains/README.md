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

## Optional features

Both are off by default.

| Feature | What it adds |
|---|---|
| `validators` | `validator::registrable_domain` accepts a lowercase host under a known suffix. `validator::public_domain` accepts a host or URL with a known suffix, or one you explicitly allow. |
| `registrar` | An async interface to buy, transfer and manage domains, with adapters for Name.com, OpenSRS and Openprovider and an in-memory mock. |

## Work with a registrar

Every adapter implements the `Registrar` trait. Use `Mock` in tests:

```rust
use utopia_domains::registrar::{Mock, Registrar, Registration};

let registrar = Mock::default();
let quote = registrar.get_price("example.com", 1, Registration::New, 3600).await?;
assert_eq!(quote.price, 12.99);
```

Use `NameCom`, `OpenSrs` or `Openprovider` for real domains:

```rust
use std::time::Duration;
use utopia_domains::registrar::{NameCom, OpenSrs, Openprovider};

let namecom = NameCom::new("username", "token").with_timeout(Duration::from_secs(20));
let opensrs = OpenSrs::new("key", "username", "password");
let openprovider = Openprovider::new("username", "password");
```

`NameCom` uses the live API by default. `OpenSrs` uses the Horizon test environment, so set `https://rr-n1-tor.opensrs.net:55443` for production. `Openprovider` uses the live API by default; its sandbox is `https://api.sandbox.openprovider.nl`. The Openprovider adapter is experimental. Set its `default_nameservers` before a transfer: Openprovider refuses one without nameservers, and the domain may move to them. Pass a registrant too. WHOIS privacy needs a signed contract in their control panel.

- `with_endpoint` sets the HTTPS address.
- `with_timeout` sets the total time a request may take. Openprovider needs several requests for one purchase or transfer. The default is ten seconds.
- `with_client` sets your own HTTP client. It must not retry, because a repeated request could buy a domain twice.

### What each registrar supports

| | Name.com | OpenSRS | Openprovider |
|---|---|---|---|
| Ask for WHOIS privacy on purchases and transfers | Yes | Yes | Yes, where the TLD allows it |
| Refuse a .eu registrant outside the eligible countries, with `validate_registrant` and on transfer | Yes | No, accepts everyone | No, accepts everyone |
| Change WHOIS privacy later | Yes | No, returns an error | Yes |
| Cancel pending orders | No, returns `false` | Yes, all pending and declined orders in the account | No, returns `false` |
| Turn DNSSEC off with `remove_dnssec` | Yes | Yes | Yes |
| List, add and remove single DS records | Yes | No, returns an error | No, returns an error: its API takes the full key, not a DS record |

DS records turn on DNSSEC for a domain. Manage them with `get_delegation_signers`, `add_delegation_signer` and `remove_delegation_signer`.

### Handle errors

`Error::Unconfirmed` means the change may already have happened. Check the domain or order at the registrar before you try again. If its order ID is empty, the registrar's response had no order number.

Name.com error messages leave out the registrar's own text, because it can contain contact details.

### Cache prices

Give each registrar its own cache. They store prices differently:

- **Name.com** keeps separate prices for each number of years, and for new registrations, renewals and transfers. Checking availability also caches the price for the shortest term.
- **OpenSRS** and **Openprovider** keep one price per domain, number of years and order type. To clear one, purge a key such as `example.net_5_renewal`.
- **Mock** keeps one price per domain. Purge it before you ask for another term or order type.

### Differences from PHP

- **Name.com:** cancelling returns `false`, since nothing is cancelled. PHP returns `true`.
- **OpenSRS prices:** PHP caches one price per domain, so a renewal can get the price of a new registration.
- **OpenSRS renewals:** PHP always sends 2022 as the current expiry year. Rust looks up the real year first, and stops before paying if it can't find it.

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

## License

The code is MIT, see [LICENSE](LICENSE). The embedded `data/public-suffix-list.txt` is the [Public Suffix List](https://publicsuffix.org), under the [Mozilla Public License 2.0](LICENSE-MPL).
