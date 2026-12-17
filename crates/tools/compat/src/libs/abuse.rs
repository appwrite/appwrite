//! Verdicts from the same counts, balances and timestamps as the PHP adapters.
use std::hint::black_box;

use serde_json::{Value, json};
use utopia_abuse::Verdict;

use crate::adapter::{Args, Fault, OpResult, Outcome};
use crate::bench::Bench;

pub const OPS: &[&str] = &["result.window", "result.bucket"];

pub fn call(op: &str, args: &Value) -> OpResult {
    let a = Args(args);
    let verdict = match op {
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
    ("fixed", "Compute a fixed window verdict below the limit"),
    ("sliding", "Compute a sliding window verdict at the limit"),
    ("bucket", "Compute a token bucket verdict after a fractional refill"),
];

pub fn bench(name: &str) -> Result<Bench, Fault> {
    match name {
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
