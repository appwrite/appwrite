use php_std::encoding::rawurldecode;
use serde_json::{Map, Value};

use crate::{Error, Result};

/// The tokens of a local reference, decoded. None when it is not a pointer.
pub(crate) fn tokens(reference: &str) -> Option<Vec<String>> {
    let pointer = String::from_utf8(rawurldecode(reference.strip_prefix('#')?.as_bytes())).ok()?;
    if pointer.is_empty() {
        return Some(Vec::new());
    }
    Some(pointer.strip_prefix('/')?.split('/').map(|token| token.replace("~1", "/").replace("~0", "~")).collect())
}

/// Follows a `$ref` to an object of the document, and the ones it leads to.
/// Schemas are not followed this way: they may be recursive.
pub(super) fn resolve<'a>(document: &'a Map<String, Value>, reference: &str) -> Result<&'a Value> {
    let mut trail: Vec<&str> = Vec::new();
    let mut reference = reference;
    loop {
        if !reference.starts_with('#') {
            return Err(Error::ReferenceNotFound(format!("External reference is not configured: {reference}")));
        }
        if trail.contains(&reference) {
            trail.push(reference);
            return Err(Error::CircularReference(trail.join(" -> ")));
        }
        let value = find(document, reference)
            .ok_or_else(|| Error::ReferenceNotFound(format!("Reference not found: {reference}")))?;
        let Some(Value::String(next)) = value.get("$ref") else { return Ok(value) };
        trail.push(reference);
        reference = next;
    }
}

fn find<'a>(document: &'a Map<String, Value>, reference: &str) -> Option<&'a Value> {
    let tokens = tokens(reference)?;
    let (first, rest) = tokens.split_first()?;
    rest.iter().try_fold(document.get(first)?, |value, token| match value {
        Value::Object(object) => object.get(token),
        Value::Array(list) => {
            let index: usize = token.parse().ok()?;
            list.get(index).filter(|_| index.to_string() == *token)
        }
        _ => None,
    })
}
