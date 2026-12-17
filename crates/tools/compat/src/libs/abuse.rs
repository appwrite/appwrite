//! Rate-limit verdicts and challenge values from the same inputs as PHP.
use std::hint::black_box;

use php_std::Array;
use serde_json::{Value, json};
use utopia_abuse::challenge::{Outcome as ChallengeResult, proof_of_work::Outcome as ProofResult};
use utopia_abuse::{Identity, Key, ProofToken, Status, Token, Verdict};

use crate::adapter::{Args, Fault, OpResult, Outcome, bytes_value};
use crate::bench::Bench;

pub const OPS: &[&str] = &[
    "key.render",
    "outcome.new",
    "proof.outcome",
    "status.lookup",
    "token.new",
    "proof.new",
    "result.window",
    "result.bucket",
    "identity.prefix",
    "identity.hash",
];

pub fn call(op: &str, args: &Value) -> OpResult {
    let a = Args(args);
    let verdict = match op {
        "key.render" => {
            let original = Key::new(a.str("pattern")?);
            let params = a.value("params")?.as_object().ok_or_else(|| Fault::new("expected parameters"))?;
            let params = params
                .iter()
                .map(|(name, value)| {
                    let value = value.as_str().ok_or_else(|| Fault::new("expected string parameter"))?;
                    Ok((name.as_str(), value))
                })
                .collect::<Result<Vec<_>, Fault>>()?;
            let first = original.with_params(params);
            let next = first.with_param(a.str("name")?, a.str("value")?);
            return Ok(Outcome::ok(json!([original.as_str(), first.as_str(), next.as_str()])));
        }
        "outcome.new" | "proof.outcome" => {
            let status = Status::from_value(a.str("status")?).ok_or_else(|| Fault::new("unknown status"))?;
            if op == "outcome.new" {
                let result = ChallengeResult::new(status, Array::new(), None);
                return Ok(Outcome::ok(json!([result.status.as_str(), result.is_valid()])));
            }
            let result = ProofResult::new(status, Array::new(), a.i64("difficulty")?, a.i64("elapsedMs")?, None);
            return Ok(Outcome::ok(json!([
                result.status.as_str(),
                result.is_valid(),
                result.difficulty,
                result.elapsed_ms
            ])));
        }
        "status.lookup" => return Ok(Outcome::ok(json!(Status::from_value(a.str("value")?).map(Status::as_str)))),
        "token.new" => return Ok(Outcome::ok(json!(Token::new(a.str("value")?.to_owned()).value))),
        "proof.new" => {
            let token = ProofToken::new(a.str("value")?.to_owned(), a.str("nonce")?.to_owned(), a.i64("difficulty")?);
            return Ok(Outcome::ok(json!([token.value, token.nonce, token.difficulty])));
        }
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
    ("outcome", "Construct and check a challenge result"),
    ("proofResult", "Construct and check a proof result"),
    ("status", "Look up a challenge status"),
    ("token", "Construct a challenge token"),
    ("proof", "Construct a proof token"),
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
        "outcome" => Ok(Bench::sync(|| {
            let result = black_box(ChallengeResult::new(black_box(Status::Valid), Array::new(), None));
            black_box(result.is_valid());
        })),
        "proofResult" => Ok(Bench::sync(|| {
            let result = black_box(ProofResult::new(black_box(Status::Replay), Array::new(), 8, 42, None));
            black_box(result.is_valid());
        })),
        "status" => Ok(Bench::sync(|| {
            black_box(Status::from_value(black_box("binding_mismatch")));
        })),
        "token" => Ok(Bench::sync(|| {
            black_box(Token::new(black_box("fixture").to_owned()));
        })),
        "proof" => Ok(Bench::sync(|| {
            black_box(ProofToken::new(black_box("fixture").to_owned(), black_box("sample").to_owned(), 9));
        })),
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
