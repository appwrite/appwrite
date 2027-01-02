use php_std::encoding::rawurldecode;
use serde_json::{Map, Value};

use super::value::object;
use crate::{Error, Result};

/// The name a reference to a component schema gives.
pub(crate) fn schema_name(reference: &str) -> Option<String> {
    let pointer = decode(reference)?;
    let name = ["/components/schemas/", "/definitions/"].iter().find_map(|prefix| pointer.strip_prefix(prefix))?;
    Some(unescape(name))
}

/// Follows a `$ref` to an object of the document, and the ones it leads to.
/// Schemas are not followed this way: they may be recursive.
pub(super) fn resolve<'a>(document: &'a Map<String, Value>, reference: &str) -> Result<&'a Map<String, Value>> {
    let mut trail: Vec<&str> = Vec::new();
    let mut current = reference;
    loop {
        if trail.contains(&current) {
            trail.push(current);
            return Err(Error::CircularReference(trail.join(" -> ")));
        }
        let data = match find(document, current)? {
            Some(value) => object(Some(value), reference)?,
            None => document,
        };
        let Some(Value::String(next)) = data.get("$ref") else { return Ok(data) };
        trail.push(current);
        current = next;
    }
}

/// The value a reference points to, or none for the document itself.
fn find<'a>(document: &'a Map<String, Value>, reference: &str) -> Result<Option<&'a Value>> {
    let error = |message: &str| Error::ReferenceNotFound(format!("{message}: {reference}"));
    if !reference.starts_with('#') {
        return Err(error("External reference is not configured"));
    }
    let pointer = decode(reference).ok_or_else(|| error("Reference not found"))?;
    if pointer.is_empty() {
        return Ok(None);
    }
    let pointer = pointer.strip_prefix('/').ok_or_else(|| error("Invalid local JSON Pointer"))?;

    let mut value: Option<&'a Value> = None;
    for token in pointer.split('/') {
        if token.split('~').skip(1).any(|escape| !escape.starts_with(['0', '1'])) {
            return Err(error("Invalid JSON Pointer escape in reference"));
        }
        let token = unescape(token);
        let next = match value {
            None => document.get(&token),
            Some(Value::Object(object)) => object.get(&token),
            Some(Value::Array(list)) => {
                token.parse().ok().filter(|index: &usize| index.to_string() == token).and_then(|index| list.get(index))
            }
            Some(_) => None,
        };
        value = Some(next.ok_or_else(|| error("Reference not found"))?);
    }
    Ok(value)
}

fn decode(reference: &str) -> Option<String> {
    String::from_utf8(rawurldecode(reference.strip_prefix('#')?.as_bytes())).ok()
}

fn unescape(token: &str) -> String {
    token.replace("~1", "/").replace("~0", "~")
}
