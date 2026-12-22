# Utopia DNS

> [!IMPORTANT]
> This repository is a read-only mirror of [`crates/utopia/dns`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/dns) in [appwrite/appwrite](https://github.com/appwrite/appwrite). Development happens there — please open issues and pull requests against appwrite/appwrite.

[![Discord](https://img.shields.io/discord/564160730845151244?label=discord)](https://discord.gg/GSeTUeA)

DNS messages, zones and zone files, resolvers, a server over UDP, TCP and DNS over HTTPS, a client, a recursive lookup and record validators.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-dns = { git = "https://github.com/utopia-rs/dns" }
```

A DNS server receives small binary packets, decodes a question, finds the records that answer it and sends an encoded response back, over UDP, TCP or HTTPS. This library covers each step: the message codec, zones and zone files, resolvers, a server on Network, a client, and validators for what users type into DNS settings. This guide covers the common tasks.

## Encode and decode messages

`Message::query` builds a query; `Message::decode` and `encode` convert to and from the wire format. Names and record data are bytes.

```rust
use utopia_dns::message::{Message, Question, Record};

fn main() -> Result<(), utopia_dns::Error> {
    let query = Message::query(Question::new("www.example.com", Record::TYPE_A), Some(0x1a2b), true);
    let wire = query.encode(None)?;
    assert_eq!(&wire[..2], &[0x1a, 0x2b]);

    let decoded = Message::decode(&wire)?;
    assert_eq!(decoded.questions()[0].name(), b"www.example.com");
    assert_eq!(decoded.questions()[0].ty, Record::TYPE_A);
    Ok(())
}
```

## Answer from a zone

A `Zone` holds the records of a domain and its `SOA`. `zone::lookup` answers a query with exact matches, wildcards, `CNAME`s, delegations and negative answers.

```rust
use utopia_dns::message::{Message, Question, RCODE_NXDOMAIN, Record};
use utopia_dns::{Zone, zone};

fn main() -> Result<(), utopia_dns::Error> {
    let zone = Zone::new(
        "example.com",
        vec![Record::new("*.example.com", Record::TYPE_A).with_ttl(60).with_rdata("192.0.2.1")],
        Record::new("example.com", Record::TYPE_SOA)
            .with_ttl(3600)
            .with_rdata("ns1.example.com hostmaster.example.com 1 7200 3600 1209600 300"),
    )?;

    let answer = zone::lookup(&Message::query(Question::new("app.example.com", Record::TYPE_A), Some(1), true), &zone)?;
    assert_eq!(answer.answers()[0].name(), b"app.example.com");
    assert_eq!(answer.answers()[0].rdata(), b"192.0.2.1");

    let missing = zone::lookup(&Message::query(Question::new("example.org", Record::TYPE_A), Some(2), true), &zone)?;
    assert_eq!(missing.header().response_code, RCODE_NXDOMAIN);
    Ok(())
}
```

## Sign a zone with DNSSEC

`dnssec::Signer` answers queries for a zone like `zone::lookup`, and signs each answer as it is made for clients that ask for signatures. Keys are ECDSA P-256 (algorithm 13).

```rust
use utopia_dns::dnssec::{Key, Signer};
use utopia_dns::message::{Edns, Message, Question, Record};
use utopia_dns::Zone;

fn main() -> Result<(), utopia_dns::Error> {
    let zone = Zone::new(
        "example.com",
        vec![Record::new("www.example.com", Record::TYPE_A).with_ttl(60).with_rdata("192.0.2.1")],
        Record::new("example.com", Record::TYPE_SOA)
            .with_ttl(3600)
            .with_rdata("ns1.example.com hostmaster.example.com 1 7200 3600 1209600 300"),
    )?;

    // Store this: losing it takes the zone offline. The secret is 32 random bytes, kept elsewhere.
    let secret = [7; 32];
    let stored = Key::encrypt(&Key::generate()?, &secret, "example.com")?;

    let key = Key::decrypt(&stored, &secret, "example.com")?;
    // What the parent zone publishes as the DS record
    let (tag, digest) = (key.tag(), key.digest("example.com")?);
    println!("{tag} {} {} {digest}", Key::ALGORITHM, Key::DIGEST_TYPE);

    let signer = Signer::new(key);
    let query = Message::query(Question::new("www.example.com", Record::TYPE_A), None, true)
        .with_edns(Edns { dnssec: true, ..Edns::default() });
    let response = signer.lookup(&query, &zone)?;
    assert_eq!(response.answers()[1].ty(), Record::TYPE_RRSIG);
    Ok(())
}
```

Publish the DS record only once every nameserver signs and cached unsigned answers have expired. To turn signing off, remove the DS record and keep signing until its TTL has passed. To replace a key, publish both keys, then both DS records, then sign with the new key, and only then remove the old ones (RFC 6781 section 4.1.2).

Missing names are proven with compact denial (RFC 9824), so clients that ask for signatures get `NOERROR` with a proof instead of `NXDOMAIN`.

### Keep the main key in a KMS

A key on every nameserver can be stolen there, and replacing the key a `DS` record names involves the registrar. With a `Keyset`, that main key stays in a KMS and only signs the list of keys. A working key on the nameservers signs the records, and can be replaced without the registrar.

```rust
use utopia_dns::dnssec::{Key, Keyset, PublicKey, Signer};
use utopia_dns::Error;

/// `pem` is the main key, which the `DS` record names. `kms` returns its ECDSA SHA-256 signature, DER encoded.
async fn signer(
    pem: &str,
    working: Key,
    kms: impl AsyncFnOnce(&[u8]) -> Result<Vec<u8>, Error>,
) -> Result<Signer, Error> {
    let main = PublicKey::from_pem(pem)?;
    let working = working.with_flags(Key::WORKING);
    let keys = [working.public_key().clone()];
    let keyset = Keyset::sign("example.com", &main, &keys, Keyset::TTL, Keyset::VALIDITY, kms).await?;
    // Store this for the nameservers
    let text = keyset.to_string();

    Signer::new(working).with_keyset(Keyset::parse(&text)?)
}
```

**Resolvers reject the whole zone once `Keyset::expires_at` has passed**, 7 days after signing with `Keyset::VALIDITY`. Sign a new keyset daily and alert well before. To replace a working key, publish both, wait for the keyset's TTL, sign with the new one, wait for the longest TTL in the zone, then publish only the new one.

`Keyset::verify` tells whether resolvers would accept a stored keyset now, and `Keyset::main` returns the key the `DS` record has to name. Check both before you replace a keyset.

## Import a zone file

`zone::import` reads the master file format; `zone::export` writes it back.

```rust
use utopia_dns::zone;

fn main() -> Result<(), utopia_dns::Error> {
    let zone = zone::import(b"$ORIGIN example.com.
@ IN SOA ns1 admin 2025011801 7200 3600 1209600 1800
www 300 IN A 192.0.2.10
mail IN MX 10 www", None, 3600)?;

    assert_eq!(zone.records().len(), 2);
    assert_eq!(zone.records()[1].rdata(), b"www.example.com");
    let file = zone::export(&zone, false);
    assert!(file.starts_with(b"$ORIGIN example.com.\n$TTL 3600\n"));
    Ok(())
}
```

## Read a zone from its nameservers

`zone::Reader` collects a zone's records from the nameservers serving it, for example to bring them along when a domain changes DNS provider. DNS cannot list a zone, so it asks for the names zones usually hold and the names their records point at. Records under other names need a zone file.

```rust,no_run
use utopia_dns::zone::Reader;

fn main() -> Result<(), utopia_dns::Error> {
    // The nameservers' addresses.
    let reader = Reader::new(&["203.0.113.1", "203.0.113.2"])?;
    let records = utopia_async::run(reader.read("example.com"))?;
    println!("{} records", records.len());
    Ok(())
}
```

## Serve

A `Server` answers with a resolver; the `Network` adapter listens on UDP, TCP and DNS over HTTPS. `Handler::handle` is what the adapter calls for each packet, so a server can be tried without sockets.

```rust
use utopia_dns::message::{Message, Question, Record};
use utopia_dns::resolver::Memory;
use utopia_dns::{Handler, Protocol, Server, Zone};

fn main() -> Result<(), utopia_dns::Error> {
    utopia_async::Builder::current_thread().build().unwrap().block_on(async {
        let zone = Zone::new(
            "example.test",
            vec![Record::new("www.example.test", Record::TYPE_TXT).with_ttl(60).with_rdata("hello")],
            Record::new("example.test", Record::TYPE_SOA)
                .with_ttl(60)
                .with_rdata("ns1 hostmaster 1 7200 1800 1209600 3600"),
        )?;
        let server = Server::new(Memory::new(zone));

        let query = Message::query(Question::new("www.example.test", Record::TYPE_TXT), Some(9), true);
        let packet = server.handle(&query.encode(None)?, "192.0.2.7", 53000, Protocol::Udp).await;
        assert_eq!(Message::decode(&packet)?.answers()[0].rdata(), b"hello");
        Ok(())
    })
}
```

## Validate user input

`validator::Name` checks record names (underscores are fine except for `A`/`AAAA` owners) and `validator::Caa` checks CAA values.

```rust
use serde_json::json;
use utopia_dns::message::Record;
use utopia_dns::validator::{Caa, Name};
use utopia_validators::object::Validator;

assert!(Name::new(Some(Record::TYPE_TXT)).is_valid(&json!("_dmarc.example.com")));
assert!(!Name::new(Some(Record::TYPE_A)).is_valid(&json!("_dmarc.example.com")));
assert!(Caa.is_valid(&json!("0 issue \"letsencrypt.org\"")));
assert!(!Caa.is_valid(&json!("256 issue \"letsencrypt.org\"")));
```

## Contributing

Development happens in [appwrite/appwrite](https://github.com/appwrite/appwrite), where this crate lives at [`crates/utopia/dns`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/dns). Run these commands from a checkout of it. The [contributing guide](https://utopia-docs.appwrite.network/contributing) covers each step.

### Test

```bash
cargo test -p utopia-dns
cargo clippy -p utopia-dns --all-targets -- -D warnings
cargo fmt --all --check
```

### Compare with PHP

Replay the results PHP recorded for every case against Rust, without PHP:

```bash
COMPAT_LIB=dns cargo test -p compat
```

Run every case on both runtimes, fuzz both with generated inputs, then run the whole conversion check. These need the dev stack (`docker compose up -d`):

```bash
tests/compat/dns/services.sh up
bin/compat run dns
bin/compat fuzz dns
bin/compat check dns
```

### Benchmark

```bash
bin/compat bench dns
```

This times every benchmark on PHP and on a release build of Rust, both in containers on the dev stack. It fails if Rust is slower. Add `--write` to record the run in [`tests/compat/dns/bench.json`](https://github.com/appwrite/appwrite/blob/main/tests/compat/dns/bench.json). Run it on a quiet machine, one library at a time.

## License

BSD-3-Clause. See [LICENSE](LICENSE).
