//! Shape checks on a decoded document. Every failure names the JSON Pointer it
//! was reading.
//!
//! The document is decoded as PHP does, so an empty object is an empty list.

use std::sync::LazyLock;

use php_std::value;
use serde_json::{Map, Number, Value};

use crate::{Result, error::invalid, model::Extensions};

static EMPTY: LazyLock<Map<String, Value>> = LazyLock::new(Map::new);

pub(super) fn object<'a>(value: Option<&'a Value>, location: &str) -> Result<&'a Map<String, Value>> {
    match value {
        Some(Value::Object(object)) => Ok(object),
        Some(Value::Array(list)) if list.is_empty() => Ok(&EMPTY),
        _ => invalid(format!("Expected an object at {location}")),
    }
}

/// An object that may be left out.
pub(super) fn optional_object<'a>(
    data: &'a Map<String, Value>,
    key: &str,
    location: &str,
) -> Result<&'a Map<String, Value>> {
    present(data, key).map_or(Ok(&EMPTY), |value| object(Some(value), location))
}

pub(super) fn list<'a>(value: &'a Value, location: &str) -> Result<&'a [Value]> {
    match value {
        Value::Array(list) => Ok(list),
        _ => invalid(format!("Expected a list at {location}")),
    }
}

/// A list that may be left out.
pub(super) fn optional_list<'a>(data: &'a Map<String, Value>, key: &str, location: &str) -> Result<&'a [Value]> {
    present(data, key).map_or(Ok(&[]), |value| list(value, location))
}

/// A list of scalars, as strings.
pub(super) fn strings(values: &[Value]) -> Vec<String> {
    values.iter().map(string).collect()
}

pub(super) fn string(value: &Value) -> String {
    value::to_string(value).unwrap_or_else(|| "Array".to_owned())
}

pub(super) fn required_string(data: &Map<String, Value>, key: &str, location: &str) -> Result<String> {
    match data.get(key) {
        Some(Value::String(string)) => Ok(string.clone()),
        _ => invalid(format!("Expected string {location}/{key}")),
    }
}

pub(super) fn optional_string(data: &Map<String, Value>, key: &str) -> Result<Option<String>> {
    match present(data, key) {
        None => Ok(None),
        Some(Value::String(string)) => Ok(Some(string.clone())),
        Some(_) => invalid(format!("Expected '{key}' to be a string")),
    }
}

/// A string that is empty when left out.
pub(super) fn text(data: &Map<String, Value>, key: &str) -> Result<String> {
    Ok(optional_string(data, key)?.unwrap_or_default())
}

pub(super) fn integer(data: &Map<String, Value>, key: &str, location: &str) -> Result<Option<i64>> {
    match present(data, key) {
        None => Ok(None),
        Some(value) => match value.as_i64() {
            Some(integer) => Ok(Some(integer)),
            None => invalid(format!("Expected integer at {location}/{key}")),
        },
    }
}

pub(super) fn number(data: &Map<String, Value>, key: &str, location: &str) -> Result<Option<Number>> {
    match present(data, key) {
        None => Ok(None),
        Some(Value::Number(number)) => Ok(Some(number.clone())),
        Some(_) => invalid(format!("Expected number at {location}/{key}")),
    }
}

/// A flag that is off when left out.
pub(super) fn flag(data: &Map<String, Value>, key: &str) -> bool {
    data.get(key).is_some_and(value::truthy)
}

pub(super) fn optional_flag(data: &Map<String, Value>, key: &str) -> Option<bool> {
    data.get(key).map(value::truthy)
}

/// A value that is null when left out.
pub(super) fn any(data: &Map<String, Value>, key: &str) -> Value {
    data.get(key).cloned().unwrap_or_default()
}

/// A value that is neither left out nor null.
pub(super) fn present<'a>(data: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    data.get(key).filter(|value| !value.is_null())
}

pub(super) fn extensions(data: &Map<String, Value>) -> Extensions {
    data.iter()
        .filter(|(key, _)| {
            key.as_bytes().first_chunk().is_some_and(|prefix: &[u8; 2]| prefix.eq_ignore_ascii_case(b"x-"))
        })
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}
