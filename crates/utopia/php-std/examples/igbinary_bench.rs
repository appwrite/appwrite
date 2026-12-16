//! Decode and encode times of igbinary and JSON on cache-shaped payloads.
//!
//! `cargo run --release -p utopia-php-std --example igbinary_bench [iterations]`
//!
//! The payloads (`tests/fixtures/igbinary/`) are cache entries as Appwrite writes
//! them (`{"time", "data": {"epoch", "field", "value"}}`), dumped from PHP 8.5
//! with igbinary 3.2: a user document, and collection definitions with 20
//! and 80 attributes. Each line is the best of five runs, in nanoseconds per
//! call.

use std::hint::black_box;
use std::time::Instant;

use bytes::Bytes;
use php_std::json::{self, Flags};
use php_std::{igbinary, types::Value};

// The allocator the server runs with: decoding allocates every array.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

const PAYLOADS: [(&str, &[u8], &[u8]); 3] = [
    (
        "user document",
        include_bytes!("../tests/fixtures/igbinary/user.igb"),
        include_bytes!("../tests/fixtures/igbinary/user.json"),
    ),
    (
        "definition, 20 attributes",
        include_bytes!("../tests/fixtures/igbinary/definition-20.igb"),
        include_bytes!("../tests/fixtures/igbinary/definition-20.json"),
    ),
    (
        "definition, 80 attributes",
        include_bytes!("../tests/fixtures/igbinary/definition-80.igb"),
        include_bytes!("../tests/fixtures/igbinary/definition-80.json"),
    ),
];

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

fn main() {
    let iterations: u32 = std::env::args().nth(1).map_or(20_000, |n| n.parse().expect("iterations"));
    println!("{:<28} {:<10} {:>7} {:>10} {:>10}", "payload", "codec", "bytes", "decode ns", "encode ns");
    for (name, igb, js) in PAYLOADS {
        // Owned, as a cache read returns it (a static buffer would make sharing strings free).
        let igb = Bytes::copy_from_slice(igb);
        let from_igb = igbinary::unserialize(&igb).expect("igbinary");
        let from_json: Value = json::decode(js, Some(true), 512, Flags::NONE).expect("json");
        assert!(from_igb == from_json, "{name}: igbinary and JSON decode to different values");

        let decode = best(iterations, || {
            black_box(json::decode(black_box(js), Some(true), 512, Flags::NONE).unwrap());
        });
        let encode = best(iterations, || {
            black_box(json::encode(black_box(&from_json), Flags::NONE, 512).unwrap());
        });
        println!("{name:<28} {:<10} {:>7} {decode:>10.0} {encode:>10.0}", "json", js.len());

        let decode = best(iterations, || {
            black_box(igbinary::unserialize(black_box(&igb)).unwrap());
        });
        let encode = best(iterations, || {
            black_box(igbinary::serialize(black_box(&from_igb)));
        });
        println!("{name:<28} {:<10} {:>7} {decode:>10.0} {encode:>10.0}", "igbinary", igb.len());
    }
}
