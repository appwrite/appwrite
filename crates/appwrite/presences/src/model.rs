use appwrite_core::database::documents::Attributes;
use appwrite_core::response::dt;
use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};
use serde_json::{Map, Value};
use utopia_database::Document;
use utopia_database::datetime::{Timestamp, now};

/// A user's presence.
pub struct Presence {
    id: String,
    created: Option<Timestamp>,
    updated: Option<Timestamp>,
    permissions: Vec<String>,
    user: String,
    status: Option<String>,
    source: String,
    expiry: Option<Timestamp>,
    metadata: Option<Value>,
}

impl Presence {
    /// A presence without an expiry never expires.
    pub fn is_expired(&self) -> bool {
        self.expiry
            .as_ref()
            .is_some_and(|expiry| Some(expiry.format_tz()) < utopia_database::datetime::format_tz(Some(&now())))
    }
}

impl From<&Document> for Presence {
    fn from(document: &Document) -> Self {
        Self {
            id: document.id().to_owned(),
            created: document.datetime("$createdAt"),
            updated: document.datetime("$updatedAt"),
            permissions: document.strings("$permissions"),
            user: document.string_or_empty("userId"),
            status: document.string("status"),
            source: document.string_or_empty("source"),
            expiry: document.datetime("expiresAt"),
            metadata: document.json("metadata").map(object),
        }
    }
}

/// PHP decodes an empty object to an empty array, and its model turns that back.
fn object(metadata: Value) -> Value {
    match metadata {
        Value::Array(items) if items.is_empty() => Value::Object(Map::new()),
        metadata => metadata,
    }
}

impl Serialize for Presence {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(9))?;
        map.serialize_entry("$id", &self.id)?;
        map.serialize_entry("$createdAt", &dt(&self.created))?;
        map.serialize_entry("$updatedAt", &dt(&self.updated))?;
        map.serialize_entry("$permissions", &self.permissions)?;
        map.serialize_entry("userId", &self.user)?;
        map.serialize_entry("status", &self.status)?;
        map.serialize_entry("source", &self.source)?;
        map.serialize_entry("expiresAt", &self.expiry.as_ref().map(Timestamp::format_tz))?;
        map.serialize_entry("metadata", &self.metadata)?;
        map.end()
    }
}

#[derive(Serialize)]
pub struct PresenceList {
    pub total: i64,
    pub presences: Vec<Presence>,
}
