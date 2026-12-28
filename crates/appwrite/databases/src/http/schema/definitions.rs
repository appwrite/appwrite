//! The columns and indexes a collection is created with: `Appwrite\Utopia\Database\Attribute`,
//! `Validator\Attributes`, `Validator\Indexes`, and `Collections\Create::build*Document()`.

use appwrite_core::database::documents::sequence_text;
use appwrite_core::database::formats::{BIGINT_RANGE, FLOAT_RANGE, INT_RANGE};
use appwrite_core::platform::ActionContext;
use appwrite_core::validators::LIMIT_ARRAY_PARAMS_SIZE;
use appwrite_core::{Error, ErrorType, Result};
use php_std::types::ArrayKey;
use php_std::value::{loose_str_eq, truthy};
use serde_json::Value as Json;
use utopia_database::database::{LENGTH_KEY, MAX_ARRAY_INDEX_LENGTH};
use utopia_database::validator::datetime::Datetime;
use utopia_database::validator::key::Key;
use utopia_database::value::{Array, from_plain, to_text};
use utopia_database::{Attribute, Document, Index, Query, Value};
use utopia_emails::EmailValidator;
use utopia_validators::object::{Float, Integer, Ip, IpVersion, Text, Url, Validator};

use crate::api::Parents;
use crate::write::database_context_of;

/// `APP_DATABASE_ATTRIBUTE_STRING_MAX_LENGTH`.
const STRING_MAX_LENGTH: i64 = 1_073_741_824;

/// `Attribute::FORMAT_SIZES`: the string types named after their format.
const FORMAT_SIZES: [(&str, i64); 4] = [("email", 254), ("enum", LENGTH_KEY), ("ip", 39), ("url", 2000)];

/// `Attribute::types()`, but the formats.
const TYPES: [&str; 14] = [
    "string",
    "varchar",
    "text",
    "mediumtext",
    "longtext",
    "integer",
    "biginteger",
    "bigint",
    "double",
    "boolean",
    "datetime",
    "point",
    "linestring",
    "polygon",
];

const RESERVED: [&str; 5] = ["$id", "$createdAt", "$updatedAt", "$permissions", "$collection"];

/// `Attributes::INTERNAL_FILTERS`: what only Appwrite's own collections may use.
const INTERNAL_FILTERS: [&str; 31] = [
    "casting",
    "enum",
    "range",
    "messageSearch",
    "providerSearch",
    "subQueryAccountKeys",
    "subQueryAttributes",
    "subQueryAuthenticators",
    "subQueryCaptionSegments",
    "subQueryCaptions",
    "subQueryChallenges",
    "subQueryDevKeys",
    "subQueryDeviceSessions",
    "subQueryIndexes",
    "subQueryKeys",
    "subQueryMemberships",
    "subQueryOrganizationKeys",
    "subQueryPlatforms",
    "subQueryProjectVariables",
    "subQueryRenditionSegments",
    "subQueryRenditions",
    "subQueryReportInsights",
    "subQueryRuleRecords",
    "subQuerySessions",
    "subQueryTargets",
    "subQueryTokens",
    "subQueryTopicTargets",
    "subQueryVariables",
    "subQueryWebhooks",
    "topicSearch",
    "userSearch",
];

/// `isset($value[$name])`.
fn field<'a>(value: &'a Json, name: &str) -> Option<&'a Json> {
    value.get(name).filter(|value| !value.is_null())
}

/// The entries of a PHP array, a JSON object being one too; `None` for anything else.
fn entries(value: &Json) -> Option<Vec<(String, &Json)>> {
    match value {
        Json::Array(items) => Some(items.iter().enumerate().map(|(index, item)| (index.to_string(), item)).collect()),
        Json::Object(items) => Some(items.iter().map(|(key, item)| (key.clone(), item)).collect()),
        _ => None,
    }
}

/// The definitions of a list that passed its check.
pub(super) fn items(definitions: &Json) -> Vec<&Json> {
    entries(definitions).unwrap_or_default().into_iter().map(|(_, definition)| definition).collect()
}

fn value(json: &Json) -> Value {
    from_plain(php_std::Value::from_json(json))
}

/// The value in a message (`'...' . $value`).
fn text(json: &Json) -> String {
    to_text(&value(json))
}

/// `\is_int($value)`: a number past 64 bits is a float to PHP.
fn integer(json: &Json) -> Option<i64> {
    json.as_i64()
}

/// The stored type, format and size a definition asks for (`Attribute::resolve()`).
pub(super) struct Resolved {
    pub kind: String,
    pub format: String,
    pub size: i64,
}

impl Resolved {
    pub fn of(definition: &Json) -> Self {
        let mut kind = field(definition, "type").map(text).unwrap_or_default();
        let mut format = field(definition, "format").map(text).unwrap_or_default();
        if kind == "biginteger" {
            kind = "bigint".to_owned();
        }
        let format_size = |name: &str| FORMAT_SIZES.iter().find(|(format, _)| *format == name).map(|(_, size)| *size);
        if format_size(&kind).is_some() {
            format = std::mem::replace(&mut kind, "string".to_owned());
        }
        let size = field(definition, "size").and_then(integer).unwrap_or(0);
        let size = match kind.as_str() {
            // Fixed widths, whatever size was sent.
            "text" => 65_535,
            "mediumtext" => 16_777_215,
            "longtext" => 2_147_483_647,
            "bigint" => 8,
            "double" => 0,
            // The four byte column holds only a range that fits it.
            "integer" => {
                let bound = |name: &str, default: i64| field(definition, name).map_or(Some(default), integer);
                match (bound("min", i64::MIN), bound("max", i64::MAX)) {
                    (Some(min), Some(max)) if min >= i32::MIN.into() && max <= i32::MAX.into() => 4,
                    _ => 8,
                }
            }
            _ if size < 1 => format_size(&format).unwrap_or(size),
            _ => size,
        };
        Resolved { kind, format, size }
    }

    fn is_float(&self) -> bool {
        matches!(self.kind.as_str(), "float" | "double")
    }

    fn is_number(&self) -> bool {
        self.is_float() || matches!(self.kind.as_str(), "integer" | "bigint")
    }

    fn is_sized(&self) -> bool {
        matches!(self.kind.as_str(), "string" | "varchar")
    }
}

/// `Validator\Attributes::isValid()`: the description of the first definition it refuses.
pub(super) fn check_attributes(definitions: &Json, spatial: bool, defined: bool) -> std::result::Result<(), String> {
    let Some(definitions) = entries(definitions) else {
        return Err("Attributes must be an array".to_owned());
    };
    if !definitions.is_empty() && !defined {
        return Err("Attributes are not supported by the current database".to_owned());
    }
    if definitions.len() > LIMIT_ARRAY_PARAMS_SIZE {
        return Err(format!("Maximum of {LIMIT_ARRAY_PARAMS_SIZE} attributes allowed"));
    }
    let mut keys = Vec::with_capacity(definitions.len());
    for (index, definition) in definitions {
        keys.push(check_attribute(&index, definition, &keys, spatial)?);
    }
    Ok(())
}

fn check_attribute(
    index: &str,
    definition: &Json,
    keys: &[String],
    spatial: bool,
) -> std::result::Result<String, String> {
    if entries(definition).is_none() {
        return Err(format!("Attribute at index {index} must be an object"));
    }
    let get = |name: &str| field(definition, name);
    let Some(key) = get("key") else {
        return Err(format!("Attribute at index {index} is missing required field 'key'"));
    };
    let Some(kind) = get("type") else {
        return Err(format!("Attribute at index {index} is missing required field 'type'"));
    };
    let validator = Key::default();
    let Some(key) = key.as_str().filter(|key| validator.accepts(key.as_bytes())) else {
        return Err(format!("Invalid key for attribute at index {index}: {}", validator.description()));
    };
    if keys.iter().any(|known| loose_str_eq(known.as_bytes(), key.as_bytes())) {
        return Err(format!("Duplicate attribute key: {key}"));
    }
    if RESERVED.contains(&key) {
        return Err(format!("Attribute key '{key}' is reserved and cannot be used"));
    }
    if !kind.as_str().is_some_and(|kind| TYPES.contains(&kind) || FORMAT_SIZES.iter().any(|(name, _)| *name == kind)) {
        return Err(format!("Invalid type for attribute '{key}': {}", text(kind)));
    }

    let resolved = Resolved::of(definition);
    if matches!(resolved.kind.as_str(), "point" | "linestring" | "polygon") && !spatial {
        return Err("Spatial attributes are not supported by the current database".to_owned());
    }
    if get("size").is_some_and(|size| integer(size).is_none()) {
        return Err(format!("Invalid size for attribute '{key}': must be an integer"));
    }
    if resolved.is_sized() && !(1..=STRING_MAX_LENGTH).contains(&resolved.size) {
        return Err(format!(
            "Invalid or missing size for string attribute '{key}'. Size must be between 1 and {STRING_MAX_LENGTH}"
        ));
    }
    if !resolved.format.is_empty() {
        if !resolved.is_sized() {
            return Err(format!("Format is only allowed for string type for attribute '{key}'"));
        }
        if !FORMAT_SIZES.iter().any(|(name, _)| *name == resolved.format) {
            return Err(format!("Invalid format for attribute '{key}': {}", resolved.format));
        }
    }
    let filters = get("filters").and_then(entries).unwrap_or_default();
    if let Some(filter) = filters.iter().filter_map(|(_, f)| f.as_str()).find(|f| INTERNAL_FILTERS.contains(f)) {
        return Err(format!("Invalid filter for attribute '{key}': {filter}"));
    }
    for name in ["required", "array", "signed"] {
        if get(name).is_some_and(|value| !value.is_boolean()) {
            return Err(format!("Invalid '{name}' value for attribute '{key}': must be a boolean"));
        }
    }
    if get("signed").is_some() && !resolved.is_number() {
        return Err(format!("Attribute '{key}': 'signed' can only be used with integer, bigint or float types"));
    }
    let description = Text::with_min(1024, 0);
    if get("description").is_some_and(|value| !description.is_valid(value)) {
        return Err(format!("Invalid 'description' value for attribute '{key}': {}", description.description()));
    }
    for name in ["required", "array"] {
        if get(name) == Some(&Json::Bool(true)) && get("default").is_some() {
            return Err(format!("Attribute '{key}' cannot have a default value when {name} is true"));
        }
    }
    check_range(key, definition, &resolved)?;
    if let Some(default) = get("default") {
        check_default(key, definition, &resolved, default)?;
    }
    if resolved.format == "enum" {
        check_elements(key, definition)?;
    }
    Ok(key.to_owned())
}

fn check_range(key: &str, definition: &Json, resolved: &Resolved) -> std::result::Result<(), String> {
    let (min, max) = (field(definition, "min"), field(definition, "max"));
    if min.is_none() && max.is_none() {
        return Ok(());
    }
    if !resolved.is_number() {
        return Err(format!("Attribute '{key}': min/max can only be used with integer, bigint or float types"));
    }
    let validator: Box<dyn Validator> = if resolved.is_float() {
        Box::new(Float::default())
    } else {
        Box::new(Integer::new(false, 64, false).map_err(|error| error.to_string())?)
    };
    for (name, bound) in [("min", min), ("max", max)] {
        if bound.is_some_and(|bound| !validator.is_valid(bound)) {
            return Err(format!("Attribute '{key}': {name} is invalid. {}", validator.description()));
        }
    }
    let (Some(min), Some(max)) = (min, max) else { return Ok(()) };
    let reversed = match (integer(min), integer(max)) {
        (Some(min), Some(max)) => min > max,
        _ => min.as_f64() > max.as_f64(),
    };
    if reversed {
        return Err(format!("Attribute '{key}': minimum value must be less than or equal to maximum value"));
    }
    Ok(())
}

fn check_default(key: &str, definition: &Json, resolved: &Resolved, default: &Json) -> std::result::Result<(), String> {
    let (min, max) = (field(definition, "min"), field(definition, "max"));
    let ranged = min.is_some() || max.is_some();
    match resolved.kind.as_str() {
        "string" | "varchar" | "text" | "mediumtext" | "longtext" => {
            if !default.is_string() {
                return Err(format!("Default value for string attribute '{key}' must be a string"));
            }
            let size = resolved.size;
            if usize::try_from(size).is_ok_and(|size| size > 0 && !Text::with_min(size, 0).is_valid(default)) {
                return Err(format!("Default value for attribute '{key}' exceeds maximum size of {size} characters"));
            }
            let (valid, name, expected) = match resolved.format.as_str() {
                "email" => (EmailValidator::default().is_valid(default), "email", "email address"),
                "ip" => (Ip::new(IpVersion::All).is_valid(default), "IP", "IP address"),
                "url" => (Url::default().is_valid(default), "URL", "URL"),
                _ => return Ok(()),
            };
            if !valid {
                return Err(format!("Default value for {name} attribute '{key}' must be a valid {expected}"));
            }
        }
        kind @ ("integer" | "bigint") => {
            let Some(default) = integer(default) else {
                return Err(format!("Default value for {kind} attribute '{key}' must be an integer"));
            };
            let min = min.and_then(integer).unwrap_or(i64::MIN);
            let max = max.and_then(integer).unwrap_or(i64::MAX);
            if ranged && !(min..=max).contains(&default) {
                return Err(format!("Default value for {kind} attribute '{key}' must be between {min} and {max}"));
            }
        }
        "float" | "double" => {
            let Some(default) = default.as_f64() else {
                return Err(format!("Default value for float attribute '{key}' must be a number"));
            };
            let bound = |bound: Option<&Json>, edge: f64| match bound {
                Some(bound) => (bound.as_f64().unwrap_or(edge), text(bound)),
                None => (edge, to_text(&Value::Float(edge))),
            };
            let ((min, from), (max, to)) = (bound(min, -f64::MAX), bound(max, f64::MAX));
            if ranged && !(min..=max).contains(&default) {
                return Err(format!("Default value for float attribute '{key}' must be between {from} and {to}"));
            }
        }
        "boolean" if !default.is_boolean() => {
            return Err(format!("Default value for boolean attribute '{key}' must be a boolean"));
        }
        "datetime" => {
            if !default.is_string() {
                return Err(format!(
                    "Default value for datetime attribute '{key}' must be a string in ISO 8601 format"
                ));
            }
            if !Datetime::default().is_valid(&value(default)) {
                return Err(format!("Default value for datetime attribute '{key}' must be in valid ISO 8601 format"));
            }
        }
        _ => {}
    }
    Ok(())
}

fn check_elements(key: &str, definition: &Json) -> std::result::Result<(), String> {
    let elements = field(definition, "elements").and_then(entries).unwrap_or_default();
    if elements.is_empty() {
        return Err(format!("Attribute '{key}' with enum format must have 'elements' array"));
    }
    for (index, element) in &elements {
        let Some(element) = element.as_str().filter(|element| !element.is_empty() && *element != "0") else {
            return Err(format!("Enum element at index {index} for attribute '{key}' must be a non-empty string"));
        };
        if element.len() as i64 > LENGTH_KEY {
            return Err(format!(
                "Enum element at index {index} for attribute '{key}' exceeds maximum length of {LENGTH_KEY} characters"
            ));
        }
    }
    if let Some(default) = field(definition, "default")
        && !elements.iter().any(|(_, element)| *element == default)
    {
        return Err(format!("Default value for enum attribute '{key}' must be one of the provided elements"));
    }
    Ok(())
}

/// Whether a definition asks for encryption, in any shape its filters may have
/// (`\in_array('encrypt', (array) $filters)`).
pub(super) fn is_encrypted(definition: &Json) -> bool {
    let encrypt = |filter: &Json| filter.as_str() == Some("encrypt") || *filter == Json::Bool(true);
    match field(definition, "filters") {
        Some(filters) => match entries(filters) {
            Some(filters) => filters.iter().any(|(_, filter)| encrypt(filter)),
            None => encrypt(filters),
        },
        None => false,
    }
}

/// `Validator\Indexes::isValid()`: the description of the first definition it refuses.
pub(super) fn check_indexes(definitions: &Json, limit: i64) -> std::result::Result<(), String> {
    let Some(definitions) = entries(definitions) else {
        return Err("Indexes must be an array".to_owned());
    };
    if definitions.len() as i64 > limit {
        return Err(format!("Maximum of {limit} indexes allowed"));
    }
    let mut keys = Vec::with_capacity(definitions.len());
    for (position, definition) in definitions {
        keys.push(check_index(&position, definition, &keys)?);
    }
    Ok(())
}

fn check_index(position: &str, definition: &Json, keys: &[String]) -> std::result::Result<String, String> {
    if entries(definition).is_none() {
        return Err(format!("Index at position {position} must be an object"));
    }
    let missing = |name: &str| format!("Index at position {position} is missing required field '{name}'");
    let key = field(definition, "key").and_then(Json::as_str).ok_or_else(|| missing("key"))?;
    let kind = field(definition, "type").and_then(Json::as_str).ok_or_else(|| missing("type"))?;
    let attributes = field(definition, "attributes")
        .and_then(entries)
        .ok_or_else(|| format!("{} (must be an array)", missing("attributes")))?;
    let validator = Key::default();
    if !validator.accepts(key.as_bytes()) {
        return Err(format!("Invalid key for index at position {position}: {}", validator.description()));
    }
    if keys.iter().any(|known| loose_str_eq(known.as_bytes(), key.as_bytes())) {
        return Err(format!("Duplicate index key: {key}"));
    }
    if !["key", "fulltext", "unique", "spatial", "trigram"].contains(&kind) {
        return Err(format!("Invalid type for index '{key}': {kind}"));
    }
    let description = Text::with_min(1024, 0);
    if field(definition, "description").is_some_and(|value| !description.is_valid(value)) {
        return Err(format!("Invalid 'description' value for index '{key}': {}", description.description()));
    }
    if attributes.is_empty() {
        return Err(format!("Index '{key}' must have at least one attribute"));
    }
    if attributes.len() > LIMIT_ARRAY_PARAMS_SIZE {
        return Err(format!("Index '{key}' cannot have more than {LIMIT_ARRAY_PARAMS_SIZE} attributes"));
    }
    for (position, attribute) in &attributes {
        let Some(attribute) = attribute.as_str() else {
            return Err(format!("Invalid attribute at position {position} in index '{key}': must be a string"));
        };
        if !validator.accepts(attribute.as_bytes()) && !["$id", "$createdAt", "$updatedAt"].contains(&attribute) {
            return Err(format!("Invalid attribute name '{attribute}' in index '{key}'"));
        }
    }
    let list = |name: &str| {
        let Some(items) = field(definition, name) else { return Ok(Vec::new()) };
        let Some(items) = entries(items) else { return Err(format!("Index '{key}' {name} must be an array")) };
        if items.len() != attributes.len() {
            return Err(format!(
                "Index '{key}': {name} array length ({}) must match attributes array length ({})",
                items.len(),
                attributes.len()
            ));
        }
        Ok(items)
    };
    for (_, order) in list("orders")? {
        if !order.is_null() && !matches!(order.as_str(), Some("" | "ASC" | "DESC")) {
            return Err(format!("Invalid order '{}' in index '{key}'. Must be 'ASC' or 'DESC'", text(order)));
        }
    }
    for (_, length) in list("lengths")? {
        if !length.is_null() && !integer(length).is_some_and(|length| length >= 0) {
            return Err(format!("Invalid length in index '{key}': must be a non-negative integer or null"));
        }
    }
    Ok(key.to_owned())
}

/// The collection a column or index belongs to.
#[derive(Clone, Copy)]
pub(super) struct Owner<'a> {
    pub database: &'a Document,
    pub collection: &'a Document,
}

impl Owner<'_> {
    /// `<database sequence>_<collection sequence>_<key>`: the id of a column's or index's document.
    pub fn id(&self, key: &str) -> String {
        format!("{}_{}_{key}", sequence_text(self.database), sequence_text(self.collection))
    }

    /// `database_<sequence>`: what holds the database's collections.
    pub fn catalog(&self) -> String {
        format!("database_{}", sequence_text(self.database))
    }

    /// The collection's own table.
    pub fn table(&self) -> String {
        format!("{}_collection_{}", self.catalog(), sequence_text(self.collection))
    }

    /// The columns or indexes of the collection.
    pub fn queries(&self) -> Vec<Query> {
        vec![
            Query::equal("collectionInternalId", [sequence_text(self.collection)]),
            Query::equal("databaseInternalId", [sequence_text(self.database)]),
        ]
    }

    /// The contexts and params every event about the collection's schema has.
    pub fn event(&self, context: &mut ActionContext<'_>, database_id: &str) {
        let parents =
            Parents { database: self.database.clone(), collection: self.collection.clone(), table: String::new() };
        context.events().database = Some(Box::new(database_context_of(&parents, self.collection)));
        context.event_param("databaseId", database_id);
        context.event_param("collectionId", self.collection.id());
        context.event_param("tableId", self.collection.id());
    }

    /// What the document of a column and of an index share.
    pub fn document(&self, key: &str, description: &str, status: &str) -> Document {
        let mut document = Document::empty();
        for (name, value) in [
            ("$id", self.id(key).as_str()),
            ("key", key),
            ("description", description),
            ("status", status),
            ("databaseInternalId", sequence_text(self.database).as_str()),
            ("databaseId", self.database.id()),
            ("collectionInternalId", sequence_text(self.collection).as_str()),
            ("collectionId", self.collection.id()),
        ] {
            document.put(name, Value::from(value));
        }
        document
    }
}

/// `buildAttributeDocument()` of a definition [`check_attributes`] let through.
pub(super) fn attribute(owner: Owner<'_>, definition: &Json) -> Result<(Attribute, Document)> {
    let get = |name: &str| field(definition, name);
    let resolved = Resolved::of(definition);
    let key = get("key").and_then(Json::as_str).unwrap_or_default();
    let mut options = Array::default();
    let mut format = resolved.format.as_str();
    if format == "enum"
        && let Some(elements) = get("elements")
    {
        options.set(ArrayKey::Str("elements".into()), value(elements));
    }
    // A bound left out is stored as the edge of its type, as the dedicated routes store it.
    if resolved.is_number() {
        format = match resolved.kind.as_str() {
            "integer" => INT_RANGE,
            "bigint" => BIGINT_RANGE,
            _ => FLOAT_RANGE,
        };
        for (name, whole, edge) in [("min", i64::MIN, -f64::MAX), ("max", i64::MAX, f64::MAX)] {
            let bound = if resolved.is_float() {
                Value::Float(get(name).and_then(Json::as_f64).unwrap_or(edge))
            } else {
                get(name).map_or(Value::Int(whole), value)
            };
            options.set(ArrayKey::Str(name.into()), bound);
        }
    }

    let mut document = owner.document(key, get("description").and_then(Json::as_str).unwrap_or_default(), "available");
    let flag = |name: &str, default: bool| Value::Bool(get(name).map_or(default, truthy));
    let shared = [
        ("type", Value::from(resolved.kind.as_str())),
        ("size", Value::Int(resolved.size)),
        ("required", flag("required", false)),
        ("signed", flag("signed", true)),
        ("default", get("default").map_or(Value::Null, value)),
        ("array", flag("array", false)),
        ("format", Value::from(format)),
        ("formatOptions", Value::Array(options)),
        ("filters", get("filters").map_or_else(|| Value::Array(Array::default()), value)),
    ];
    let mut column = Array::default();
    column.set(ArrayKey::Str("key".into()), Value::from(key));
    for (name, value) in shared {
        column.set(ArrayKey::Str(name.into()), value.clone());
        document.put(name, value);
    }
    Ok((Attribute::from_array(&column)?, document))
}

/// `buildIndexDocument()` of a definition [`check_indexes`] let through, over the collection's
/// `columns`. `defined` is whether the database keeps columns, which no index on a list takes.
pub(super) fn index(
    owner: Owner<'_>,
    definition: &Json,
    columns: &[Attribute],
    defined: bool,
) -> Result<(Index, Document)> {
    let get = |name: &str| field(definition, name);
    let array = |name: &str| match get(name).map(value) {
        Some(Value::Array(items)) => items,
        _ => Array::default(),
    };
    let key = get("key").and_then(Json::as_str).unwrap_or_default();
    let (attributes, mut lengths, mut orders) = (array("attributes"), array("lengths"), array("orders"));
    for (position, attribute) in attributes.iter() {
        let position = position.to_owned();
        if !lengths.get(&position).is_some_and(Value::truthy) {
            lengths.set(position.clone(), Value::Null);
        }
        let name = to_text(attribute);
        if !columns.iter().any(|column| column.key == name && column.array) {
            continue;
        }
        lengths.set(position.clone(), Value::Int(MAX_ARRAY_INDEX_LENGTH));
        orders.set(position, Value::Null);
        if defined {
            return Err(Error::with_message(
                ErrorType::IndexInvalid,
                "Creating indexes on array attributes is not currently supported.",
            ));
        }
    }

    let mut document = owner.document(key, get("description").and_then(Json::as_str).unwrap_or_default(), "available");
    let mut index = Array::default();
    index.set(ArrayKey::Str("key".into()), Value::from(key));
    for (name, value) in [
        ("type", get("type").map_or(Value::Null, value)),
        ("attributes", Value::Array(attributes)),
        ("lengths", Value::Array(lengths)),
        ("orders", Value::Array(orders)),
    ] {
        index.set(ArrayKey::Str(name.into()), value.clone());
        document.put(name, value);
    }
    Ok((Index::from_array(&index)?, document))
}
