//! String columns with a format: `Attributes/{Email,Enum,IP,URL}/{Create,Update}.php`.

use appwrite_core::database::formats::{EMAIL, ENUM, IP, URL};
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, Result};
use php_std::types::ArrayKey;
use utopia_database::Value;
use utopia_database::attribute::Format as Stored;
use utopia_database::database::LENGTH_KEY;
use utopia_database::value::{Array, list};
use utopia_http::Response;

use super::columns::{Change, Column, add, change, text};
use crate::Api;
use crate::http::database_fields::Format;

/// The format's name and the size of its columns.
fn stored(format: Format) -> (&'static str, i64) {
    match format {
        Format::Email => (EMAIL, 254),
        Format::Ip => (IP, 39),
        Format::Url => (URL, 2000),
    }
}

pub(in crate::http) struct New {
    pub key: String,
    pub required: bool,
    pub default: Option<String>,
    pub array: bool,
    pub description: String,
}

pub(in crate::http) async fn create(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    group: &str,
    format: Format,
    new: New,
) -> Result<Response> {
    let (name, size) = stored(format);
    add(context, api, database_id, group, column(new, size, Stored::new(name, Array::default())?)).await
}

pub(in crate::http) async fn create_enum(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    group: &str,
    elements: Vec<String>,
    new: New,
) -> Result<Response> {
    if new.default.as_ref().is_some_and(|default| !elements.contains(default)) {
        return Err(Error::with_message(api.column_value_invalid(), "Default value not found in elements"));
    }
    add(context, api, database_id, group, column(new, LENGTH_KEY, enumeration(&elements)?)).await
}

fn column(new: New, size: i64, format: Stored) -> Column {
    let New { key, required, default, array, description } = new;
    let default = text(default);
    Column {
        key,
        kind: "string",
        size,
        required,
        default,
        array,
        format: Some(format),
        filters: Vec::new(),
        description,
    }
}

pub(in crate::http) struct Changes {
    pub required: bool,
    pub default: Option<String>,
    pub new_key: Option<String>,
    pub description: Option<String>,
}

pub(in crate::http) async fn update(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    group: &str,
    key: &str,
    format: Format,
    changes: Changes,
) -> Result<Response> {
    change(context, api, database_id, group, key, changed(changes, stored(format).0, None)).await
}

pub(in crate::http) async fn update_enum(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    group: &str,
    key: &str,
    elements: Vec<String>,
    changes: Changes,
) -> Result<Response> {
    change(context, api, database_id, group, key, changed(changes, ENUM, Some(elements))).await
}

fn changed(changes: Changes, format: &'static str, elements: Option<Vec<String>>) -> Change {
    let Changes { required, default, new_key, description } = changes;
    let default = text(default);
    Change {
        kind: "string",
        format,
        elements,
        size: None,
        required,
        default,
        min: None,
        max: None,
        new_key,
        description,
    }
}

/// The new elements of an enum column.
pub(super) fn changed_elements(api: Api, elements: Vec<String>, default: &Value) -> Result<Stored> {
    let invalid = |message: &'static str| Error::with_message(api.column_value_invalid(), message);
    if elements.is_empty() {
        return Err(invalid("Enum elements must not be empty"));
    }
    if elements.iter().any(String::is_empty) {
        return Err(invalid("Each enum element must not be empty"));
    }
    if !matches!(default, Value::Null) && !elements.iter().any(|element| Value::from(element.as_str()) == *default) {
        return Err(invalid("Default value not found in elements"));
    }
    enumeration(&elements)
}

fn enumeration(elements: &[String]) -> Result<Stored> {
    let mut options = Array::default();
    let elements = list(elements.iter().map(|element| Value::from(element.as_str())));
    options.set(ArrayKey::Str("elements".into()), elements);
    Ok(Stored::new(ENUM, options)?)
}
