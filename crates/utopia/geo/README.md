# Utopia Geo

IP geolocation: the country and continent of an address from a database embedded in the crate, and an optional HTTP client for a geo service.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-geo = { git = "https://github.com/appwrite/appwrite" }
```

`lookup` reads the embedded database. It needs no service, no file and no I/O:

```rust
let country = utopia_geo::lookup("8.8.8.8".parse().unwrap()).unwrap();

assert_eq!(country.code, "US");
assert_eq!(country.continent, "NA");

// A private, reserved or unallocated address has no country.
assert_eq!(utopia_geo::lookup("10.0.0.1".parse().unwrap()), None);
```

### The embedded database

`data/country.bin` is [DB-IP](https://db-ip.com)'s IP to Country Lite database, which DB-IP publishes monthly under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). It adds about 5 MB to a binary. `utopia_geo::edition()` is its month, and `utopia_geo::ATTRIBUTION` the credit the licence asks for wherever its answers are shown or used:

> IP Geolocation by DB-IP (https://db-ip.com)

To update it, download the month's CSV from <https://db-ip.com/db/download/ip-to-country-lite> and export it:

```bash
curl -O https://download.db-ip.com/free/dbip-country-lite-2026-12.csv.gz
gunzip dbip-country-lite-2026-12.csv.gz
cargo run -p utopia-geo --example export -- dbip-country-lite-2026-12.csv 2026-12
```

A country the database has never had needs its continent in `data/continents.txt` first; the export names it.

### A geo service

A database of cities, ISPs and autonomous systems is too large to embed. With the `client` feature, `Client` asks a service for it over HTTP (`GET {endpoint}/ips/{ip}`, with optional bearer authentication) and keeps what it finds in a bounded LRU cache:

```toml
[dependencies]
utopia-geo = { git = "https://github.com/appwrite/appwrite", features = ["client"] }
```

```rust,ignore
use utopia_geo::Client;

let client = Client::new("http://geo/v1")?.with_token("secret");

if let Some(record) = client.lookup("1.1.1.1").await {
    println!("{:?} {:?}", record.country_code, record.city);
}

let located = client.locate(["1.1.1.1", "8.8.8.8"]).await;
```

`Record::lookup` answers the same `Record` from the embedded database, with its country and continent alone.

## Contributing

Development happens in [appwrite/appwrite](https://github.com/appwrite/appwrite), where this crate lives at [`crates/utopia/geo`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/geo).

```bash
cargo test -p utopia-geo --features client
cargo clippy -p utopia-geo --all-targets --features client -- -D warnings
cargo fmt --all --check
```

## License

The code is BSD-3-Clause, see [LICENSE](LICENSE). The embedded database is DB-IP's, under CC BY 4.0.
