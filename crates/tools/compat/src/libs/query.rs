//! Matches tests/compat/query/Adapter.php.
use std::hint::black_box;

use serde_json::Value;
use utopia_query::{Array, Code, Method, StringLiteral, Value as QueryValue, builder::Format, string};

use crate::adapter::{Args, Fault, OpResult, Outcome, bytes_value};
use crate::bench::Bench;

pub const OPS: &[&str] = &["exception.code", "format.serialize", "method.describe", "literal.quote", "literal.unquote"];

fn format_rows(args: Args<'_>) -> OpResult {
    let format = match Format::from_value(args.str("format")?) {
        Ok(format) => format,
        Err(error) => return Ok(Outcome::err_bytes(error.php_class(), &error.message_bytes())),
    };
    let mut rows = Vec::new();
    for input in args.array("rows")? {
        let mut row = Array::default();
        for (key, value) in input.as_object().ok_or_else(|| Fault::new("expected a row object"))? {
            let field = match value {
                Value::Null => QueryValue::Null,
                Value::Bool(flag) => QueryValue::Bool(*flag),
                Value::String(text) => string(text),
                Value::Number(n) => match n.as_i64() {
                    Some(i) => QueryValue::Int(i),
                    None => QueryValue::Float(n.as_f64().ok_or_else(|| Fault::new("invalid number"))?),
                },
                _ => return Err(Fault::new("expected a scalar field")),
            };
            row.set(key.as_str().into(), field);
        }
        rows.push(row);
    }
    let columns: Option<Vec<String>> = args
        .opt("columns")
        .map(|v| serde_json::from_value(v.clone()))
        .transpose()
        .map_err(|_| Fault::new("expected a column list"))?;
    Ok(match format.serialize(&rows, columns.as_deref()) {
        Ok(lines) => Outcome::ok(lines),
        Err(error) => Outcome::err_bytes(error.php_class(), &error.message_bytes()),
    })
}

pub fn call(op: &str, args: &Value) -> OpResult {
    let args = Args(args);
    if op == "exception.code" {
        let code = match args.value("code")? {
            Value::String(text) => Code::from(text.as_str()),
            _ => Code::from(args.i64("code")?),
        };
        return Ok(Outcome::ok(code.0));
    }
    if op == "format.serialize" {
        return format_rows(args);
    }
    if op == "method.describe" {
        let method = match Method::from_value(args.str("value")?) {
            Ok(method) => method,
            Err(error) => return Ok(Outcome::err_bytes(error.php_class(), &error.message_bytes())),
        };
        return Ok(Outcome::ok(Value::Object(
            [
                ("isFilter", Value::Bool(method.is_filter())),
                ("isSpatial", Value::Bool(method.is_spatial())),
                ("isVector", Value::Bool(method.is_vector())),
                ("isJson", Value::Bool(method.is_json())),
                ("isNested", Value::Bool(method.is_nested())),
                ("isAggregate", Value::Bool(method.is_aggregate())),
                ("isJoinCondition", Value::Bool(method.is_join_condition())),
                ("isJoin", Value::Bool(method.is_join())),
                ("sqlFunction", Value::from(method.sql_function())),
            ]
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
        )));
    }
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
    ("classify_method", "Classify every query method"),
    ("sql_function", "Look up every query SQL function"),
    ("JSONEachRow_1", "Serialize 1 row as JSONEachRow"),
    ("JSONEachRow_50", "Serialize 50 rows as JSONEachRow"),
    ("TabSeparated_1", "Serialize 1 row as TabSeparated"),
    ("TabSeparated_50", "Serialize 50 rows as TabSeparated"),
    ("literal_quote", "Quote a PostgreSQL literal"),
    ("literal_unquote", "Read a PostgreSQL literal"),
    ("literal_invalid", "Reject a malformed literal"),
];

fn serialize_rows(format: Format, size: usize) -> Bench {
    let mut row = Array::default();
    row.set("name".into(), string("a\tb"));
    row.set("n".into(), QueryValue::Int(7));
    row.set("flag".into(), QueryValue::Bool(false));
    let rows = vec![row; size];
    Bench::sync(move || {
        black_box(format.serialize(black_box(&rows), None).unwrap());
    })
}

pub fn bench(name: &str) -> Result<Bench, Fault> {
    let rules = StringLiteral::Extended;
    let value = b"O'Brien\\notes";
    let quoted = b"E'O''Brien\\\\notes'";
    match name {
        "classify_method" => Ok(Bench::sync(|| {
            for method in black_box(Method::CASES) {
                black_box((method.is_filter(), method.is_join(), method.is_aggregate()));
            }
        })),
        "sql_function" => Ok(Bench::sync(|| {
            for method in black_box(Method::CASES) {
                black_box(method.sql_function());
            }
        })),
        "JSONEachRow_1" => Ok(serialize_rows(Format::JSONEachRow, 1)),
        "JSONEachRow_50" => Ok(serialize_rows(Format::JSONEachRow, 50)),
        "TabSeparated_1" => Ok(serialize_rows(Format::TabSeparated, 1)),
        "TabSeparated_50" => Ok(serialize_rows(Format::TabSeparated, 50)),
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
