//! The attribute formats of `app/init/database/formats.php`: the validators `Structure` runs on
//! an attribute that names one in its `format` (`Structure::addFormat()`).

use std::sync::{Arc, Once};

use php_std::value::Number;
use utopia_database::validator::datetime::Datetime;
use utopia_database::validator::structure::formats::{self, Factory};
use utopia_database::value::{Array, Ext, Value, to_plain};
use utopia_emails::EmailValidator;
use utopia_query::schema::ColumnType;
use utopia_validators::object::{Ip, Range, Type, Url, Validator, WhiteList};

/// `APP_DATABASE_ATTRIBUTE_EMAIL`.
pub const EMAIL: &str = "email";
/// `APP_DATABASE_ATTRIBUTE_ENUM`.
pub const ENUM: &str = "enum";
/// `APP_DATABASE_ATTRIBUTE_IP`.
pub const IP: &str = "ip";
/// `APP_DATABASE_ATTRIBUTE_DATETIME`.
pub const DATETIME: &str = "datetime";
/// `APP_DATABASE_ATTRIBUTE_URL`.
pub const URL: &str = "url";
/// `APP_DATABASE_ATTRIBUTE_INT_RANGE`.
pub const INT_RANGE: &str = "intRange";
/// `APP_DATABASE_ATTRIBUTE_BIGINT_RANGE`.
pub const BIGINT_RANGE: &str = "bigintRange";
/// `APP_DATABASE_ATTRIBUTE_FLOAT_RANGE`.
pub const FLOAT_RANGE: &str = "floatRange";

/// Registers every format of `formats.php`, once for the process (PHP's static `$formats`).
pub fn register() {
    static REGISTERED: Once = Once::new();
    REGISTERED.call_once(|| {
        for (name, factory, kind) in all() {
            formats::add(name, factory, kind);
        }
    });
}

fn boxed(validator: impl Validator + 'static) -> Box<dyn Validator> {
    Box::new(validator)
}

/// The formats, in PHP's registration order.
fn all() -> Vec<(&'static str, Factory, ColumnType)> {
    vec![
        (EMAIL, Arc::new(|_: &Array| boxed(EmailValidator::new(false))), ColumnType::String),
        (DATETIME, Arc::new(|_: &Array| boxed(Datetime::default())), ColumnType::Datetime),
        (ENUM, Arc::new(|attribute: &Array| boxed(enumeration(attribute))), ColumnType::String),
        (IP, Arc::new(|_: &Array| boxed(Ip::default())), ColumnType::String),
        (URL, Arc::new(|_: &Array| boxed(Url::default())), ColumnType::String),
        (INT_RANGE, Arc::new(|attribute: &Array| boxed(integer_range(attribute))), ColumnType::Integer),
        (BIGINT_RANGE, Arc::new(|attribute: &Array| boxed(integer_range(attribute))), ColumnType::BigInteger),
        (FLOAT_RANGE, Arc::new(|attribute: &Array| boxed(float_range(attribute))), ColumnType::Double),
    ]
}

/// `$attribute['formatOptions'][$key] ?? null`, with `formatOptions` an array or a document.
fn option(attribute: &Array, key: &str) -> Option<Value> {
    let found = match attribute.get_str("formatOptions")? {
        Value::Array(options) | Value::Object(options) => options.get_str(key).cloned(),
        Value::Ext(Ext::Document(options)) => options.get(key).cloned(),
        _ => None,
    };
    found.filter(|value| !matches!(value, Value::Null))
}

/// `$attribute[$key] ?? null`.
fn attribute_value(attribute: &Array, key: &str) -> Option<Value> {
    attribute.get_str(key).cloned().filter(|value| !matches!(value, Value::Null))
}

/// `new WhiteList($attribute['formatOptions']['elements'] ?? [], true)`: a value identical to
/// one of the elements, type included.
fn enumeration(attribute: &Array) -> WhiteList {
    let elements = match option(attribute, "elements") {
        Some(Value::Array(elements) | Value::Object(elements)) => elements.values().map(to_plain).collect(),
        _ => Vec::new(),
    };
    // A strict list is never converted, so it cannot fail.
    WhiteList::with(elements, true, Type::String).unwrap_or_else(|_| WhiteList::strict(&[]))
}

/// A bound of an integer range as PHP's `int|float` parameter takes it: an integer or a float
/// as it is, a number in a string as the number it holds, and the infinity given when the
/// option is missing.
fn bound(value: Option<Value>, unbounded: f64) -> Number {
    let Some(value) = value else { return Number::Float(unbounded) };
    match value {
        Value::Int(i) => Number::Int(i),
        Value::Float(f) => Number::Float(f),
        Value::Bool(b) => Number::Int(i64::from(b)),
        Value::Str(text) => {
            php_std::value::numeric_bytes_ex(text.as_bytes()).map_or(Number::Float(unbounded), |(number, _)| number)
        }
        _ => Number::Float(unbounded),
    }
}

/// `new Range($formatOptions['min'] ?? -INF, $formatOptions['max'] ?? INF, Range::TYPE_INTEGER)`.
fn integer_range(attribute: &Array) -> Range {
    Range::with_format(
        bound(option(attribute, "min"), f64::NEG_INFINITY),
        bound(option(attribute, "max"), f64::INFINITY),
        Type::Integer,
    )
}

/// `new Range(\floatval($formatOptions['min'] ?? $attribute['min'] ?? -INF), ..., Range::TYPE_FLOAT)`.
fn float_range(attribute: &Array) -> Range {
    let floatval = |key: &str, unbounded: f64| {
        option(attribute, key)
            .or_else(|| attribute_value(attribute, key))
            .map_or(unbounded, |value| to_plain(&value).to_double())
    };
    Range::with_format(
        Number::Float(floatval("min", f64::NEG_INFINITY)),
        Number::Float(floatval("max", f64::INFINITY)),
        Type::Float,
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn attribute(definition: serde_json::Value) -> Array {
        match Value::from_json(&definition) {
            Value::Array(array) | Value::Object(array) => array,
            _ => Array::new(),
        }
    }

    fn description(name: &str, kind: ColumnType, definition: serde_json::Value) -> String {
        register();
        (formats::get(name, kind).unwrap().factory)(&attribute(definition)).description()
    }

    fn accepts(name: &str, kind: ColumnType, definition: serde_json::Value, value: serde_json::Value) -> bool {
        register();
        (formats::get(name, kind).unwrap().factory)(&attribute(definition)).is_valid(&value)
    }

    #[test]
    fn every_format_of_formats_php_is_registered_for_its_type() {
        register();
        for (name, kind) in [
            (EMAIL, ColumnType::String),
            (DATETIME, ColumnType::Datetime),
            (ENUM, ColumnType::String),
            (IP, ColumnType::String),
            (URL, ColumnType::String),
            (INT_RANGE, ColumnType::Integer),
            (BIGINT_RANGE, ColumnType::BigInteger),
            (FLOAT_RANGE, ColumnType::Double),
        ] {
            assert!(formats::has(name, kind), "{name}");
        }
        assert_eq!(
            formats::get(INT_RANGE, ColumnType::Double).err().unwrap().message(),
            "Format \"intRange\" not available for attribute type \"double\""
        );
    }

    #[test]
    fn an_enum_holds_its_elements_strictly() {
        let definition = json!({"formatOptions": {"elements": ["draft", "published", "1"]}});
        assert!(accepts(ENUM, ColumnType::String, definition.clone(), json!("draft")));
        assert!(!accepts(ENUM, ColumnType::String, definition.clone(), json!("Draft")));
        assert!(!accepts(ENUM, ColumnType::String, definition.clone(), json!(1)));
        assert!(accepts(ENUM, ColumnType::String, definition.clone(), json!("1")));
        assert_eq!(description(ENUM, ColumnType::String, definition), "Value must be one of (draft, published, 1)");
        assert!(!accepts(ENUM, ColumnType::String, json!({}), json!("draft")));
    }

    #[test]
    fn an_integer_range_keeps_its_bounds_and_is_unbounded_without_them() {
        let definition = json!({"formatOptions": {"min": 1, "max": 10}});
        assert!(accepts(INT_RANGE, ColumnType::Integer, definition.clone(), json!(10)));
        assert!(!accepts(INT_RANGE, ColumnType::Integer, definition.clone(), json!(11)));
        assert!(!accepts(INT_RANGE, ColumnType::Integer, definition.clone(), json!(5.5)));
        assert_eq!(
            description(INT_RANGE, ColumnType::Integer, definition),
            "Value must be a valid range between 1 and 10"
        );
        assert!(accepts(INT_RANGE, ColumnType::Integer, json!({"formatOptions": {"max": null}}), json!(i64::MAX)));
        assert!(accepts(BIGINT_RANGE, ColumnType::BigInteger, json!({"formatOptions": {"min": 0}}), json!(7)));
        assert!(!accepts(BIGINT_RANGE, ColumnType::BigInteger, json!({"formatOptions": {"min": 0}}), json!(-7)));
    }

    #[test]
    fn a_float_range_takes_its_bounds_as_floats_and_falls_back_to_the_attribute() {
        let definition = json!({"formatOptions": {"min": 0, "max": 1.5}});
        assert!(accepts(FLOAT_RANGE, ColumnType::Double, definition.clone(), json!(1.5)));
        assert!(accepts(FLOAT_RANGE, ColumnType::Double, definition.clone(), json!(1)));
        assert!(!accepts(FLOAT_RANGE, ColumnType::Double, definition.clone(), json!(1.6)));
        assert_eq!(
            // `number_format()` of each bound, as PHP's `Range` describes it.
            description(FLOAT_RANGE, ColumnType::Double, definition),
            "Value must be a valid range between 0 and 2"
        );
        let fallback = json!({"min": "2", "max": 3, "formatOptions": {}});
        assert!(!accepts(FLOAT_RANGE, ColumnType::Double, fallback.clone(), json!(1.9)));
        assert!(accepts(FLOAT_RANGE, ColumnType::Double, fallback, json!(2.5)));
    }

    #[test]
    fn email_ip_url_and_datetime_check_their_values() {
        assert!(accepts(EMAIL, ColumnType::String, json!({}), json!("ada@example.com")));
        assert!(!accepts(EMAIL, ColumnType::String, json!({}), json!("ada")));
        assert!(accepts(IP, ColumnType::String, json!({}), json!("10.0.0.1")));
        assert!(!accepts(IP, ColumnType::String, json!({}), json!("10.0.0")));
        assert!(accepts(URL, ColumnType::String, json!({}), json!("https://example.com/a")));
        assert!(!accepts(URL, ColumnType::String, json!({}), json!("example")));
        assert!(accepts(DATETIME, ColumnType::Datetime, json!({}), json!("2026-12-10T00:00:00.000+00:00")));
        assert!(!accepts(DATETIME, ColumnType::Datetime, json!({}), json!("yesterday-ish")));
    }
}
