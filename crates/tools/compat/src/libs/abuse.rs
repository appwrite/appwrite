//! Verdicts from the same counts, balances and timestamps as the PHP adapters.
use std::hint::black_box;

use serde_json::{Value, json};
use utopia_abuse::{Identity, Verdict};

use crate::adapter::{Args, Fault, OpResult, Outcome, bytes_value};
use crate::bench::Bench;

pub const OPS: &[&str] = &["result.window", "result.bucket", "identity.prefix", "identity.hash"];

pub fn call(op: &str, args: &Value) -> OpResult {
    let a = Args(args);
    let verdict = match op {
        "identity.prefix" => {
            let ip = a.bytes("ip")?;
            return Ok(match Identity::new(a.i64("v4")?, a.i64("v6")?).and_then(|id| id.ip_prefix(&ip)) {
                Ok(value) => Outcome::ok(bytes_value(&value)),
                Err(error) => Outcome::err(error.php_class(), error.to_string()),
            });
        }
        "identity.hash" => return Ok(Outcome::ok(json!(Identity::default().user_agent_hash(&a.bytes("agent")?)))),
        "result.window" => Verdict::window(a.i64("limit")?, a.i64("used")?, a.i64("window")?, a.i64("seconds")?),
        "result.bucket" => Verdict::bucket(
            a.i64("tokens")?,
            a.f64("refillRate")?,
            a.f64("available")?,
            a.f64("now")?,
            a.bool("consumed")?,
        ),
        _ => return Err(Fault::new(format!("unknown abuse operation {op}"))),
    };
    Ok(match verdict {
        Ok(v) => Outcome::ok(json!([v.limited, v.limit, v.remaining, v.reset])),
        Err(e) => Outcome::err(e.php_class(), e.to_string()),
    })
}

pub const BENCHES: &[(&str, &str)] = &[
    ("ipv4", "Compute an IPv4 prefix"),
    ("ipv6", "Compute an IPv6 prefix"),
    ("agent", "Hash a User-Agent"),
    ("fixed", "Compute a fixed window verdict below the limit"),
    ("sliding", "Compute a sliding window verdict at the limit"),
    ("bucket", "Compute a token bucket verdict after a fractional refill"),
];

pub fn bench(name: &str) -> Result<Bench, Fault> {
    let identity = Identity::default();
    match name {
        "ipv4" | "ipv6" => {
            let ip: &[u8] = if name == "ipv4" { b"203.0.113.45" } else { b"2001:db8:abcd:1234::1" };
            Ok(Bench::sync(move || {
                black_box(identity.ip_prefix(black_box(ip)).unwrap());
            }))
        }
        "agent" => Ok(Bench::sync(move || {
            black_box(identity.user_agent_hash(black_box(b"Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36")));
        })),
        "fixed" | "sliding" => {
            let used = if name == "fixed" { 1 } else { 3 };
            Ok(Bench::sync(move || {
                black_box(Verdict::window(3, black_box(used), 960, 60).unwrap());
            }))
        }
        "bucket" => Ok(Bench::sync(|| {
            black_box(Verdict::bucket(2, 0.1, black_box(1.5), 1000.0, true).unwrap());
        })),
        _ => Err(Fault::new(format!("unknown abuse benchmark {name}"))),
    }
}
