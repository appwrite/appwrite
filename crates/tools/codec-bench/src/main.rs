//! Sizes and encode/decode times of cache formats on the documents
//! Appwrite caches, against igbinary (the format of the shared PHP/Rust
//! cache today).
//!
//! `cargo run --release -p codec-bench [iterations]`
//! `cargo run --release -p codec-bench user-path [iterations]`: see [`user_path`].
//!
//! Payloads: the cache entries of `php-std/tests/fixtures/igbinary/` (a user
//! document and collection definitions with 20 and 80 attributes, written by
//! PHP's igbinary), and two built from them: the user with 300 sessions, two
//! tokens, two memberships and the empty-object `prefs` a new user has (the
//! large documents the cache keeps decoded), and a list of 25 such users
//! without sessions (a list cache entry). Every format must decode to the
//! value igbinary decodes to, `stdClass` included.
//! Each time is the best of five runs, in nanoseconds per call.
#![forbid(unsafe_code)]

mod cbor;
mod msgpack;
mod tree;
mod typed;
mod user_path;

use std::hint::black_box;
use std::time::Instant;

use bytes::Bytes;
use php_std::igbinary;
use php_std::json::{self, Flags};
use php_std::types::{Array, ArrayKey, Value};
use utopia_cache::Codec;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn best(iterations: u32, mut f: impl FnMut()) -> f64 {
    (0..5)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..iterations {
                f();
            }
            start.elapsed().as_nanos() as f64 / f64::from(iterations)
        })
        .fold(f64::MAX, f64::min)
}

fn key(s: &str) -> ArrayKey {
    ArrayKey::from(s)
}

/// The cached document inside an entry (`data.value`).
fn document(entry: &Value) -> &Array {
    let Value::Array(entry) = entry else { panic!("entry") };
    let Some(Value::Array(data)) = entry.get(&key("data")) else { panic!("data") };
    let Some(Value::Array(value)) = data.get(&key("value")) else { panic!("value") };
    value
}

/// `entry` with its document replaced by `value`.
fn with_document(entry: &Value, value: Value) -> Value {
    let Value::Array(mut entry) = entry.clone() else { unreachable!() };
    let Some(Value::Array(mut data)) = entry.get(&key("data")).cloned() else { unreachable!() };
    data.set(key("value"), value);
    entry.set(key("data"), Value::Array(data));
    Value::Array(entry)
}

fn s(v: &str) -> Value {
    Value::from(v)
}

/// A session document as the sessions collection stores it.
fn session(user: &Array, n: usize) -> Value {
    let id = format!("{:020x}", 0x6570_85a3_6071_0000u64 + n as u64);
    let perms = Array::from_list(vec![s("read(\"user:abc\")"), s("update(\"user:abc\")"), s("delete(\"user:abc\")")]);
    let fields: Vec<(&str, Value)> = vec![
        ("$id", s(&id)),
        ("$sequence", s(&(1_000_000 + n).to_string())),
        ("$createdAt", s("2026-11-02T08:11:12.000+00:00")),
        ("$updatedAt", s("2026-11-02T08:11:12.000+00:00")),
        ("$permissions", Value::Array(perms)),
        ("userInternalId", user.get(&key("$sequence")).cloned().unwrap()),
        ("userId", user.get(&key("$id")).cloned().unwrap()),
        ("provider", s("email")),
        ("providerUid", s("jane@example.com")),
        ("providerAccessToken", s("")),
        ("providerAccessTokenExpiry", Value::Null),
        ("providerRefreshToken", s("")),
        (
            "secret",
            s(
                "{\"data\":\"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\",\"method\":\"aes-128-gcm\",\"iv\":\"xxxxxxxxxxxxxxxx\",\"tag\":\"xxxxxxxxxxxxxxxxxxxxxx==\",\"version\":\"1\"}",
            ),
        ),
        (
            "userAgent",
            s(
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.1 Safari/605.1.15",
            ),
        ),
        ("ip", s(&format!("203.0.113.{}", n % 250))),
        ("countryCode", s("de")),
        ("osCode", s("MAC")),
        ("osName", s("Mac")),
        ("osVersion", s("10.15")),
        ("clientType", s("browser")),
        ("clientCode", s("SF")),
        ("clientName", s("Safari")),
        ("clientVersion", s("17.1")),
        ("clientEngine", s("WebKit")),
        ("clientEngineVersion", s("605.1.15")),
        ("deviceName", s("desktop")),
        ("deviceBrand", s("Apple")),
        ("deviceModel", s("")),
        ("factors", Value::Array(Array::from_list(vec![s("password")]))),
        ("mfaUpdatedAt", Value::Null),
        ("expire", s("2027-11-02T08:11:12.000+00:00")),
    ];
    Value::Array(Array::from_entries(fields.into_iter().map(|(k, v)| (key(k), v)), None))
}

fn document_of(fields: Vec<(&str, Value)>) -> Value {
    Value::Array(Array::from_entries(fields.into_iter().map(|(k, v)| (key(k), v)), None))
}

fn owner_fields(user: &Array, n: usize) -> Vec<(&'static str, Value)> {
    vec![
        ("$id", s(&format!("{:020x}", 0x7000 + n))),
        ("$sequence", s(&(2_000_000 + n).to_string())),
        ("$createdAt", s("2026-11-02T08:11:12.000+00:00")),
        ("$updatedAt", s("2026-11-02T08:11:12.000+00:00")),
        ("$permissions", Value::Array(Array::from_list(vec![s("read(\"user:abc\")")]))),
        ("userInternalId", user.get(&key("$sequence")).cloned().unwrap()),
        ("userId", user.get(&key("$id")).cloned().unwrap()),
    ]
}

/// A token document as the tokens collection stores it.
fn token(user: &Array, n: usize) -> Value {
    let mut fields = owner_fields(user, n);
    fields.extend([
        ("type", Value::Int(2)),
        ("secret", s("{\"data\":\"xxxxxxxxxxxxxxxxxxxxxxxx\",\"method\":\"aes-128-gcm\"}")),
        ("expire", s("2026-11-02T09:11:12.000+00:00")),
        ("userAgent", s("Mozilla/5.0")),
        ("ip", s("203.0.113.7")),
    ]);
    document_of(fields)
}

/// A membership document as the memberships collection stores it.
fn membership(user: &Array, n: usize) -> Value {
    let mut fields = owner_fields(user, n + 10);
    fields.extend([
        ("teamInternalId", s(&(300 + n).to_string())),
        ("teamId", s(&format!("team{n}"))),
        ("roles", Value::Array(Array::from_list(vec![s("owner")]))),
        ("invited", s("2026-11-02T08:11:12.000+00:00")),
        ("joined", s("2026-11-02T08:11:12.000+00:00")),
        ("confirm", Value::Bool(true)),
        ("secret", s("")),
        ("search", s("team0 jane")),
    ]);
    document_of(fields)
}

struct Payload {
    name: &'static str,
    value: Value,
    igbinary: Bytes,
}

fn payloads() -> Vec<Payload> {
    let fixture = |name, igb: &'static [u8], js: &'static [u8]| {
        let igb = Bytes::from_static(igb);
        let value = igbinary::unserialize(&igb).expect("igbinary");
        let from_json: Value = json::decode(js, Some(true), 512, Flags::NONE).expect("json");
        assert!(value == from_json, "{name}: igbinary and JSON differ");
        Payload { name, value, igbinary: igb }
    };
    let user = fixture(
        "user",
        include_bytes!("../../../utopia/php-std/tests/fixtures/igbinary/user.igb"),
        include_bytes!("../../../utopia/php-std/tests/fixtures/igbinary/user.json"),
    );
    let def20 = fixture(
        "definition, 20 attributes",
        include_bytes!("../../../utopia/php-std/tests/fixtures/igbinary/definition-20.igb"),
        include_bytes!("../../../utopia/php-std/tests/fixtures/igbinary/definition-20.json"),
    );
    let def80 = fixture(
        "definition, 80 attributes",
        include_bytes!("../../../utopia/php-std/tests/fixtures/igbinary/definition-80.igb"),
        include_bytes!("../../../utopia/php-std/tests/fixtures/igbinary/definition-80.json"),
    );

    // A new user's `prefs` is an empty `stdClass`: every format must keep it an object.
    let mut doc = document(&user.value).clone();
    doc.set(key("prefs"), Value::Object(Array::new()));
    doc.set(key("tokens"), Value::Array(Array::from_list((0..2).map(|n| token(&doc, n)).collect())));
    doc.set(key("memberships"), Value::Array(Array::from_list((0..2).map(|n| membership(&doc, n)).collect())));
    let mut big = doc.clone();
    big.set(key("sessions"), Value::Array(Array::from_list((0..300).map(|n| session(&doc, n)).collect())));
    let large = with_document(&user.value, Value::Array(big));

    let list = Value::Array(Array::from_list(
        (0..25)
            .map(|n| {
                let mut d = doc.clone();
                d.set(key("$id"), s(&format!("{:020x}", n)));
                d.set(key("$sequence"), s(&(99_812 + n).to_string()));
                Value::Array(d)
            })
            .collect(),
    ));
    let list = with_document(&user.value, list);

    let built = |name, value: Value| {
        let igbinary = Bytes::from(igbinary::serialize(&value));
        Payload { name, value, igbinary }
    };
    vec![user, def20, def80, built("user, 300 sessions", large), built("list of 25 users", list)]
}

fn row(payload: &str, codec: &str, bytes: usize, igb: usize, decode: f64, encode: f64) {
    println!("{payload:<26} {codec:<22} {bytes:>8} {:>6.2}x {decode:>11.0} {encode:>11.0}", bytes as f64 / igb as f64);
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("user-path") {
        let iterations: u32 = std::env::args().nth(2).map_or(5_000, |n| n.parse().expect("iterations"));
        let user = payloads().into_iter().next().expect("the user payload");
        // The user as the main table has it: empty-object prefs, two tokens and two memberships.
        let mut doc = document(&user.value).clone();
        doc.set(key("prefs"), Value::Object(Array::new()));
        doc.set(key("tokens"), Value::Array(Array::from_list((0..2).map(|n| token(&doc, n)).collect())));
        doc.set(key("memberships"), Value::Array(Array::from_list((0..2).map(|n| membership(&doc, n)).collect())));
        user_path::run(&with_document(&user.value, Value::Array(doc)), iterations);
        return;
    }
    let iterations: u32 = std::env::args().nth(1).map_or(5_000, |n| n.parse().expect("iterations"));
    println!(
        "{:<26} {:<22} {:>8} {:>7} {:>11} {:>11}",
        "payload", "format", "bytes", "vs igb", "decode ns", "encode ns"
    );
    for p in payloads() {
        let n = p.igbinary.len();
        let v = &p.value;

        let d = best(iterations, || {
            black_box(igbinary::unserialize(black_box(&p.igbinary)).unwrap());
        });
        let e = best(iterations, || {
            black_box(igbinary::serialize(black_box(v)));
        });
        row(p.name, "igbinary", n, n, d, e);

        // The cache's own JSON codec: it keeps empty objects as `stdClass`.
        let js = utopia_cache::Json.encode(v).unwrap();
        assert!(utopia_cache::Json.decode(&js).unwrap() == *v, "{}: json", p.name);
        let d = best(iterations, || {
            black_box(utopia_cache::Json.decode(black_box(&js)).unwrap());
        });
        let e = best(iterations, || {
            black_box(utopia_cache::Json.encode(black_box(v)).unwrap());
        });
        row(p.name, "json (cache codec)", js.len(), n, d, e);

        let mp = Bytes::from(msgpack::encode(v));
        assert!(msgpack::decode(&mp).unwrap() == *v, "{}: msgpack", p.name);
        let d = best(iterations, || {
            black_box(msgpack::decode(black_box(&mp)).unwrap());
        });
        let e = best(iterations, || {
            black_box(msgpack::encode(black_box(v)));
        });
        row(p.name, "msgpack", mp.len(), n, d, e);

        // Compressed: the size Redis would hold, and what (de)compression adds.
        let deflate = |raw: &[u8]| {
            use std::io::Write;
            let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(1));
            z.write_all(raw).unwrap();
            z.finish().unwrap()
        };
        let inflate = |z: &[u8]| {
            use std::io::Read;
            let mut out = Vec::new();
            flate2::read::ZlibDecoder::new(z).read_to_end(&mut out).unwrap();
            Bytes::from(out)
        };
        let zd = deflate(&mp);
        assert!(msgpack::decode(&inflate(&zd)).unwrap() == *v);
        let d = best(iterations, || {
            black_box(msgpack::decode(&inflate(black_box(&zd))).unwrap());
        });
        let e = best(iterations, || {
            black_box(deflate(&msgpack::encode(black_box(v))));
        });
        row(p.name, "msgpack + zlib 1", zd.len(), n, d, e);
        for level in [1, 3] {
            let zs = zstd::bulk::compress(&mp, level).unwrap();
            let cap = mp.len();
            let unz = |z: &[u8]| Bytes::from(zstd::bulk::decompress(z, cap).unwrap());
            assert!(msgpack::decode(&unz(&zs)).unwrap() == *v);
            let d = best(iterations, || {
                black_box(msgpack::decode(&unz(black_box(&zs))).unwrap());
            });
            let e = best(iterations, || {
                black_box(zstd::bulk::compress(&msgpack::encode(black_box(v)), level).unwrap());
            });
            row(p.name, if level == 1 { "msgpack + zstd 1" } else { "msgpack + zstd 3" }, zs.len(), n, d, e);
        }
        let zi = zstd::bulk::compress(&p.igbinary, 1).unwrap();
        let cap = p.igbinary.len();
        let d = best(iterations, || {
            black_box(
                igbinary::unserialize(&Bytes::from(zstd::bulk::decompress(black_box(&zi), cap).unwrap())).unwrap(),
            );
        });
        let e = best(iterations, || {
            black_box(zstd::bulk::compress(&igbinary::serialize(black_box(v)), 1).unwrap());
        });
        row(p.name, "igbinary + zstd 1", zi.len(), n, d, e);

        let cb = Bytes::from(cbor::encode(v));
        assert!(cbor::decode(&cb).unwrap() == *v, "{}: cbor", p.name);
        let d = best(iterations, || {
            black_box(cbor::decode(black_box(&cb)).unwrap());
        });
        let e = best(iterations, || {
            black_box(cbor::encode(black_box(v)));
        });
        row(p.name, "cbor", cb.len(), n, d, e);

        // Rust-only formats of the dynamic tree; times include building the
        // PHP value back, which is what Rust's readers consume.
        let t = tree::Tree::from(v);
        let pc = postcard::to_allocvec(&t).unwrap();
        assert!(Value::from(postcard::from_bytes::<tree::Tree>(&pc).unwrap()) == *v, "{}: postcard", p.name);
        let d = best(iterations, || {
            black_box(Value::from(postcard::from_bytes::<tree::Tree>(black_box(&pc)).unwrap()));
        });
        let e = best(iterations, || {
            black_box(postcard::to_allocvec(&tree::Tree::from(black_box(v))).unwrap());
        });
        row(p.name, "postcard (tree)", pc.len(), n, d, e);

        let bc = bitcode::serialize(&t).unwrap();
        assert!(Value::from(bitcode::deserialize::<tree::Tree>(&bc).unwrap()) == *v, "{}: bitcode", p.name);
        let d = best(iterations, || {
            black_box(Value::from(bitcode::deserialize::<tree::Tree>(black_box(&bc)).unwrap()));
        });
        let e = best(iterations, || {
            black_box(bitcode::serialize(&tree::Tree::from(black_box(v))).unwrap());
        });
        row(p.name, "bitcode (tree)", bc.len(), n, d, e);

        // Typed structs, for the user documents only.
        if p.name.starts_with("user") {
            let text = json::encode(&Value::Array(document(v).clone()), Flags::NONE, 512).unwrap();
            let mut raw: serde_json::Value = serde_json::from_str(&text).unwrap();
            for free in ["prefs", "hashOptions"] {
                raw[free] = serde_json::Value::String(raw[free].to_string());
            }
            let user: typed::User = serde_json::from_value(raw).expect("typed user");
            let pc = postcard::to_allocvec(&user).unwrap();
            assert_eq!(postcard::from_bytes::<typed::User>(&pc).unwrap(), user);
            let d = best(iterations, || {
                black_box(postcard::from_bytes::<typed::User>(black_box(&pc)).unwrap());
            });
            let e = best(iterations, || {
                black_box(postcard::to_allocvec(black_box(&user)).unwrap());
            });
            row(p.name, "postcard (typed)", pc.len(), n, d, e);

            let bc = bitcode::encode(&user);
            assert_eq!(bitcode::decode::<typed::User>(&bc).unwrap(), user);
            let d = best(iterations, || {
                black_box(bitcode::decode::<typed::User>(black_box(&bc)).unwrap());
            });
            let e = best(iterations, || {
                black_box(bitcode::encode(black_box(&user)));
            });
            row(p.name, "bitcode (typed)", bc.len(), n, d, e);

            let rk = rkyv::to_bytes::<rkyv::rancor::Error>(&user).unwrap();
            let back: typed::User = rkyv::from_bytes::<typed::User, rkyv::rancor::Error>(&rk).unwrap();
            assert_eq!(back, user);
            let d = best(iterations, || {
                black_box(rkyv::access::<typed::ArchivedUser, rkyv::rancor::Error>(black_box(&rk)).unwrap());
            });
            let e = best(iterations, || {
                black_box(rkyv::to_bytes::<rkyv::rancor::Error>(black_box(&user)).unwrap());
            });
            row(p.name, "rkyv (typed, access)", rk.len(), n, d, e);
            let d = best(iterations, || {
                black_box(rkyv::from_bytes::<typed::User, rkyv::rancor::Error>(black_box(&rk)).unwrap());
            });
            row(p.name, "rkyv (typed, owned)", rk.len(), n, d, e);
        }
    }
}
