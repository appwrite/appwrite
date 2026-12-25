use appwrite_core::database::documents::Attributes;
use appwrite_core::response::{Render, dt};
use php_std::ArrayKey;
use php_std::json::{self, Flags};
use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};
use serde_json::{Map, Value};
use utopia_database::Document;
use utopia_database::datetime::Timestamp;

const EXPORT_LINK: &str = "downloadUrl";

/// A migration as the API shows it. The stored `credentials` are not part of it.
pub struct Migration {
    id: String,
    created: Option<Timestamp>,
    updated: Option<Timestamp>,
    status: String,
    stage: String,
    source: String,
    destination: String,
    resources: Vec<String>,
    resource_id: String,
    resource_internal_id: String,
    resource_type: String,
    parent_resource_id: String,
    parent_resource_internal_id: String,
    parent_resource_type: String,
    destination_resource_id: String,
    destination_resource_internal_id: String,
    destination_resource_type: String,
    status_counters: Value,
    resource_data: Value,
    errors: Vec<String>,
    options: Value,
    render: Render,
}

impl Migration {
    /// The scopes that read the data of the database family the migration belongs to. Any one
    /// of them is enough.
    pub fn data_read_scopes(&self) -> &'static [&'static str] {
        match self.parent_resource_type.as_str() {
            "documentsdb" => &["documentsdb.documents.read"],
            "vectorsdb" => &["vectorsdb.documents.read"],
            _ => &["rows.read", "documents.read"],
        }
    }

    /// Drop the download link of an export, which streams the whole collection.
    pub fn remove_export_link(&mut self) {
        if let Value::Object(options) = &mut self.options
            && options.get(EXPORT_LINK).is_some_and(|link| !link.is_null())
        {
            options.shift_remove(EXPORT_LINK);
        }
    }

    /// Answer in the response format of the client.
    pub fn render(&mut self, render: Render) {
        self.render = render;
    }
}

impl From<&Document> for Migration {
    fn from(document: &Document) -> Self {
        Self {
            id: document.id().to_owned(),
            created: document.datetime("$createdAt"),
            updated: document.datetime("$updatedAt"),
            status: document.string_or_empty("status"),
            stage: document.string_or_empty("stage"),
            source: document.string_or_empty("source"),
            destination: document.string("destination").unwrap_or_else(|| "Appwrite".to_owned()),
            resources: document.strings("resources"),
            resource_id: document.string_or_empty("resourceId"),
            resource_internal_id: document.string_or_empty("resourceInternalId"),
            resource_type: document.string_or_empty("resourceType"),
            parent_resource_id: document.string_or_empty("parentResourceId"),
            parent_resource_internal_id: document.string_or_empty("parentResourceInternalId"),
            parent_resource_type: document.string_or_empty("parentResourceType"),
            destination_resource_id: document.string_or_empty("destinationResourceId"),
            destination_resource_internal_id: document.string_or_empty("destinationResourceInternalId"),
            destination_resource_type: document.string_or_empty("destinationResourceType"),
            status_counters: object(document.json("statusCounters")),
            resource_data: document.json("resourceData").unwrap_or_else(|| Value::Array(Vec::new())),
            errors: document.strings("errors").into_iter().map(without_trace).collect(),
            options: object(document.json("options")),
            render: Render::default(),
        }
    }
}

/// PHP decodes an empty object to an empty array, and the model turns that back.
fn object(value: Option<Value>) -> Value {
    match value {
        None => Value::Object(Map::new()),
        Some(Value::Array(items)) if items.is_empty() => Value::Object(Map::new()),
        Some(value) => value,
    }
}

/// An error that is a JSON object or array is encoded again without its `trace`, as PHP's
/// `json_encode()` writes it. Any other text stays as it is.
fn without_trace(error: String) -> String {
    let Ok(php_std::Value::Array(mut decoded)) =
        json::decode(error.as_bytes(), Some(true), json::DEFAULT_DEPTH, Flags::NONE)
    else {
        return error;
    };
    let trace = ArrayKey::from("trace");
    if decoded.get(&trace).is_some_and(|value| !matches!(value, php_std::Value::Null)) {
        decoded.remove(&trace);
    }
    json::encode(&php_std::Value::Array(decoded), Flags::NONE, json::DEFAULT_DEPTH).unwrap_or(error)
}

impl Serialize for Migration {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Response formats before 2.0.0 name the database and the collection in one
        // `resourceId`, and those before 1.7.0 have no `resourceId`.
        let joined = self.render.before(2, 0, 0);
        let unnamed = self.render.before(1, 7, 0);

        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("$id", &self.id)?;
        map.serialize_entry("$createdAt", &dt(&self.created))?;
        map.serialize_entry("$updatedAt", &dt(&self.updated))?;
        map.serialize_entry("status", &self.status)?;
        map.serialize_entry("stage", &self.stage)?;
        map.serialize_entry("source", &self.source)?;
        map.serialize_entry("destination", &self.destination)?;
        map.serialize_entry("resources", &self.resources)?;
        if joined {
            if !unnamed {
                if self.parent_resource_id.is_empty() || self.resource_id.is_empty() {
                    map.serialize_entry("resourceId", &self.resource_id)?;
                } else {
                    map.serialize_entry("resourceId", &format!("{}:{}", self.parent_resource_id, self.resource_id))?;
                }
            }
            let resource_type =
                if self.parent_resource_type.is_empty() { &self.resource_type } else { &self.parent_resource_type };
            map.serialize_entry("resourceType", resource_type)?;
        } else {
            map.serialize_entry("resourceId", &self.resource_id)?;
            map.serialize_entry("resourceInternalId", &self.resource_internal_id)?;
            map.serialize_entry("resourceType", &self.resource_type)?;
            map.serialize_entry("parentResourceId", &self.parent_resource_id)?;
            map.serialize_entry("parentResourceInternalId", &self.parent_resource_internal_id)?;
            map.serialize_entry("parentResourceType", &self.parent_resource_type)?;
            map.serialize_entry("destinationResourceId", &self.destination_resource_id)?;
            map.serialize_entry("destinationResourceInternalId", &self.destination_resource_internal_id)?;
            map.serialize_entry("destinationResourceType", &self.destination_resource_type)?;
        }
        map.serialize_entry("statusCounters", &self.status_counters)?;
        map.serialize_entry("resourceData", &self.resource_data)?;
        map.serialize_entry("errors", &self.errors)?;
        map.serialize_entry("options", &self.options)?;
        map.end()
    }
}

#[derive(Serialize)]
pub struct MigrationList {
    pub total: i64,
    pub migrations: Vec<Migration>,
}
