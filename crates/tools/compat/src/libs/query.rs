//! Matches tests/compat/query/Adapter.php.
use std::hint::black_box;

use serde_json::Value;
use utopia_query::StringLiteral;

use crate::adapter::{Args, Fault, OpResult, Outcome, bytes_value};
use crate::bench::Bench;

pub const OPS: &[&str] = &["literal.quote", "literal.unquote"];

pub fn call(op: &str, args: &Value) -> OpResult {
    let args = Args(args);
    let name = args.str("rules")?;
    let (rules, _) = StringLiteral::CASES
        .into_iter()
        .find(|(_, case)| *case == name)
        .ok_or_else(|| Fault::new(format!("unknown literal rules {name}")))?;
    let input = args.bytes("input")?;
    let result = match op {
        "literal.quote" => rules.quote_bytes(&input),
        "literal.unquote" => rules.unquote(&input),
        _ => return Err(Fault::new(format!("query: unknown operation {op}"))),
    };
    Ok(match result {
        Ok(bytes) => Outcome::ok(bytes_value(&bytes)),
        Err(error) => Outcome::err_bytes(error.php_class(), &error.message_bytes()),
    })
}

pub const BENCHES: &[(&str, &str)] = &[
    ("literal_quote", "Quote a PostgreSQL literal"),
    ("literal_unquote", "Read a PostgreSQL literal"),
    ("literal_invalid", "Reject a malformed literal"),
];

pub fn bench(name: &str) -> Result<Bench, Fault> {
    let rules = StringLiteral::Extended;
    let value = b"O'Brien\\notes";
    let quoted = b"E'O''Brien\\\\notes'";
    match name {
        "literal_quote" => {
            assert_eq!(rules.quote_bytes(value).unwrap(), quoted);
            Ok(Bench::sync(move || {
                black_box(rules.quote_bytes(black_box(value)).unwrap());
            }))
        }
        "literal_unquote" => {
            assert_eq!(rules.unquote(quoted).unwrap(), value);
            Ok(Bench::sync(move || {
                black_box(rules.unquote(black_box(quoted)).unwrap());
            }))
        }
        "literal_invalid" => {
            let input = b"'unfinished";
            assert_eq!(rules.unquote(input).unwrap_err().to_string(), "Malformed string literal");
            Ok(Bench::sync(move || {
                black_box(rules.unquote(black_box(input)).unwrap_err());
            }))
        }
        _ => Err(Fault::new(format!("query: unknown benchmark {name}"))),
    }
}
