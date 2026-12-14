//! CloudEvents v1.0 representation and flat Redis Stream / JSON wire codecs.
//!
//! Matches `Utopia\CloudEvents\CloudEvent`, `Utopia\Feed\Extensions`, and
//! `Utopia\Feed\Store::{encode, decode}`.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value};

use crate::{Error, Result};

/// Core CloudEvents v1.0 context attributes that extension attributes may not shadow.
const RESERVED_ATTRIBUTES: &[&str] =
    &["specversion", "type", "source", "id", "subject", "time", "datacontenttype", "dataschema", "data"];

/// Scalar value carried by a CloudEvents v1.0 extension attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtensionValue {
    /// Boolean attribute value.
    Bool(bool),
    /// Signed 64-bit integer attribute value.
    Int(i64),
    /// String attribute value.
    String(String),
}

impl ExtensionValue {
    /// Converts the extension value into its JSON representation.
    pub fn to_json(&self) -> Value {
        match self {
            Self::Bool(b) => Value::Bool(*b),
            Self::Int(i) => Value::Number((*i).into()),
            Self::String(s) => Value::String(s.clone()),
        }
    }

    /// Parses a JSON scalar into an [`ExtensionValue`], returning `None` for unsupported types.
    pub fn from_json(value: &Value) -> Option<Self> {
        match value {
            Value::Bool(b) => Some(Self::Bool(*b)),
            Value::Number(n) => n.as_i64().map(Self::Int),
            Value::String(s) => Some(Self::String(s.clone())),
            _ => None,
        }
    }
}

/// A CloudEvents v1.0 event stored on or read from a feed.
#[derive(Debug, Clone, PartialEq)]
pub struct CloudEvent {
    /// CloudEvents specification version (always `"1.0"` for produced events).
    pub specversion: String,
    /// Event identifier (assigned by the store on append).
    pub id: String,
    /// Event type (e.g. `"io.appwrite.edge.invalidate-rule"`).
    pub event_type: String,
    /// URI-reference identifying the producer context (e.g. `"urn:appwrite:cloud:fra"`).
    pub source: String,
    /// Optional subject of the event in the context of the source.
    pub subject: Option<String>,
    /// Optional RFC 3339 UTC timestamp with millisecond precision (`YYYY-MM-DDTHH:MM:SS.fffZ`).
    pub time: Option<String>,
    /// Optional content type of `data` (defaults to `Some("application/json")`).
    pub datacontenttype: Option<String>,
    /// Optional URI identifying the schema `data` adheres to.
    pub dataschema: Option<String>,
    /// Optional event payload.
    pub data: Option<Value>,
    /// CloudEvents extension attributes (lowercase alphanumeric names, bool/int/string values).
    pub extensions: BTreeMap<String, ExtensionValue>,
}

impl CloudEvent {
    /// Constructs a CloudEvent v1.0 with `datacontenttype = Some("application/json")` and empty
    /// optional attributes, matching `new CloudEvent(type:, source:, id: '', data:)`.
    pub fn new(event_type: impl Into<String>, source: impl Into<String>, data: Value) -> Self {
        Self {
            specversion: "1.0".to_owned(),
            id: String::new(),
            event_type: event_type.into(),
            source: source.into(),
            subject: None,
            time: None,
            datacontenttype: Some("application/json".to_owned()),
            dataschema: None,
            data: Some(data),
            extensions: BTreeMap::new(),
        }
    }

    /// Sets the optional subject, treating an empty string as `None`.
    pub fn with_subject(mut self, subject: impl Into<String>) -> Self {
        let subject = subject.into();
        self.subject = if subject.is_empty() { None } else { Some(subject) };
        self
    }

    /// Sets the optional RFC 3339 timestamp, treating an empty string as `None`.
    pub fn with_time(mut self, time: impl Into<String>) -> Self {
        let time = time.into();
        self.time = if time.is_empty() { None } else { Some(time) };
        self
    }

    /// Sets the optional `datacontenttype`.
    pub fn with_datacontenttype(mut self, content_type: Option<String>) -> Self {
        self.datacontenttype = content_type.filter(|value| !value.is_empty());
        self
    }

    /// Sets the optional `dataschema`.
    pub fn with_dataschema(mut self, schema: Option<String>) -> Self {
        self.dataschema = schema.filter(|value| !value.is_empty());
        self
    }

    /// Adds a validated CloudEvents extension attribute (`^[a-z0-9]+$`, not reserved).
    pub fn with_extension(mut self, name: impl Into<String>, value: ExtensionValue) -> Result<Self> {
        let name = name.into();
        if !is_valid_extension_name(&name) {
            return Err(Error::Invalid(format!("Invalid CloudEvent extension attribute name: '{name}'")));
        }
        self.extensions.insert(name, value);
        Ok(self)
    }

    /// Serializes this event into the CloudEvents v1.0 JSON object format (`CloudEvent::toArray()`).
    pub fn to_json_value(&self) -> Value {
        let mut map = Map::new();
        map.insert("specversion".to_owned(), Value::String(self.specversion.clone()));
        map.insert("type".to_owned(), Value::String(self.event_type.clone()));
        map.insert("source".to_owned(), Value::String(self.source.clone()));
        map.insert("id".to_owned(), Value::String(self.id.clone()));

        if let Some(subject) = &self.subject {
            map.insert("subject".to_owned(), Value::String(subject.clone()));
        }
        if let Some(time) = &self.time {
            map.insert("time".to_owned(), Value::String(time.clone()));
        }
        if let Some(content_type) = &self.datacontenttype {
            map.insert("datacontenttype".to_owned(), Value::String(content_type.clone()));
        }
        if let Some(dataschema) = &self.dataschema {
            map.insert("dataschema".to_owned(), Value::String(dataschema.clone()));
        }
        if let Some(data) = &self.data {
            map.insert("data".to_owned(), data.clone());
        }
        for (name, value) in &self.extensions {
            map.insert(name.clone(), value.to_json());
        }
        Value::Object(map)
    }

    /// Decodes a CloudEvents v1.0 JSON object, filtering unknown extension attributes the way
    /// `Utopia\Feed\Remote::event()` and `Extensions::filter()` do.
    pub fn from_json_value(raw: &Value) -> Result<Self> {
        let Some(map) = raw.as_object() else {
            return Err(Error::Invalid("Feed batch contains an entry that is not an event".to_owned()));
        };

        let required = |name: &str| -> Result<String> {
            match map.get(name).and_then(Value::as_str) {
                Some(value) if !value.is_empty() => Ok(value.to_owned()),
                _ => {
                    let article = if name == "id" { "an id" } else { name };
                    let prefix = if name == "id" { "" } else { "a " };
                    Err(Error::Invalid(format!("Feed event is missing {prefix}{article}")))
                }
            }
        };

        let specversion = required("specversion")?;
        let id = required("id")?;
        let event_type = required("type")?;
        let source = required("source")?;

        let optional = |name: &str| -> Option<String> {
            map.get(name).and_then(Value::as_str).filter(|value| !value.is_empty()).map(str::to_owned)
        };

        Ok(Self {
            specversion,
            id,
            event_type,
            source,
            subject: optional("subject"),
            time: optional("time"),
            datacontenttype: optional("datacontenttype"),
            dataschema: optional("dataschema"),
            data: map.get("data").cloned(),
            extensions: filter_extensions(map),
        })
    }

    /// Flattens this event into the 8 string fields `Utopia\Feed\Store::encode()` writes to Redis
    /// Streams (`type`, `source`, `subject`, `datacontenttype`, `dataschema`, `time`, `data`,
    /// `extensions`).
    pub fn encode_fields(&self) -> Result<[(&'static str, String); 8]> {
        let data_json = match &self.data {
            Some(value) => serde_json::to_string(value)
                .map_err(|error| Error::Invalid(format!("Feed event data must be JSON encodable: {error}")))?,
            None => "null".to_owned(),
        };
        // PHP encodes an empty extensions array `[]` as `"[]"`, and a non-empty associative map as `{...}`.
        let extensions_json = if self.extensions.is_empty() {
            "[]".to_owned()
        } else {
            let mut map = Map::new();
            for (k, v) in &self.extensions {
                map.insert(k.clone(), v.to_json());
            }
            serde_json::to_string(&Value::Object(map))
                .map_err(|error| Error::Invalid(format!("Feed event extensions must be JSON encodable: {error}")))?
        };

        Ok([
            ("type", self.event_type.clone()),
            ("source", self.source.clone()),
            ("subject", self.subject.clone().unwrap_or_default()),
            ("datacontenttype", self.datacontenttype.clone().unwrap_or_default()),
            ("dataschema", self.dataschema.clone().unwrap_or_default()),
            ("time", self.time.clone().unwrap_or_default()),
            ("data", data_json),
            ("extensions", extensions_json),
        ])
    }

    /// Restores a [`CloudEvent`] from an assigned `id` and the flat field map written by
    /// `Utopia\Feed\Store::encode()` (or [`CloudEvent::encode_fields`]).
    pub fn decode_fields(id: String, fields: &BTreeMap<String, String>) -> Result<Self> {
        let field = |key: &str| -> String { fields.get(key).cloned().unwrap_or_default() };
        let event_type = field("type");
        let source = field("source");
        if event_type.is_empty() || source.is_empty() {
            return Err(Error::Invalid(format!(
                "Feed entry {id} could not be read as an event: missing required type or source"
            )));
        }

        let optional = |key: &str| -> Option<String> {
            let value = field(key);
            if value.is_empty() { None } else { Some(value) }
        };

        let raw_data = field("data");
        let data = if raw_data.is_empty() { None } else { serde_json::from_str::<Value>(&raw_data).ok() };

        let extensions = serde_json::from_str::<Value>(&field("extensions"))
            .ok()
            .and_then(|value| value.as_object().cloned())
            .map(|map| filter_extensions(&map))
            .unwrap_or_default();

        Ok(Self {
            specversion: "1.0".to_owned(),
            id,
            event_type,
            source,
            subject: optional("subject"),
            time: optional("time"),
            datacontenttype: optional("datacontenttype"),
            dataschema: optional("dataschema"),
            data,
            extensions,
        })
    }
}

/// Filters candidate extension attributes identically to `Utopia\Feed\Extensions::filter()`.
pub fn filter_extensions(candidates: &Map<String, Value>) -> BTreeMap<String, ExtensionValue> {
    let mut extensions = BTreeMap::new();
    for (name, value) in candidates {
        if !is_valid_extension_name(name) {
            continue;
        }
        if let Some(ext) = ExtensionValue::from_json(value) {
            extensions.insert(name.clone(), ext);
        }
    }
    extensions
}

/// Returns `true` if `name` is a valid CloudEvents extension attribute name (`^[a-z0-9]+$`) and
/// not one of the 9 reserved core context attributes.
pub fn is_valid_extension_name(name: &str) -> bool {
    !name.is_empty()
        && !RESERVED_ATTRIBUTES.contains(&name)
        && name.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
}

/// Formats the current UTC instant as `Y-m-d\TH:i:s.v\Z`, matching `Utopia\Feed\Producer::now()`.
pub fn now_rfc3339() -> String {
    let millis = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
    format_rfc3339_millis(millis)
}

/// Formats a UTC Unix timestamp in milliseconds as `YYYY-MM-DDTHH:MM:SS.fffZ`.
pub fn format_rfc3339_millis(millis: i64) -> String {
    let seconds = php_std::datetime::gmdate(b"Y-m-d\\TH:i:s", millis.div_euclid(1_000));
    format!("{}.{:03}Z", String::from_utf8_lossy(&seconds), millis.rem_euclid(1_000))
}
