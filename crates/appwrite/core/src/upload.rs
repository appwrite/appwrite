//! A file of a multipart request, which the server has written to disk.

use indexmap::IndexMap;
use serde_json::{Map, Value};
use utopia_storage::{Metadata, Part};

use crate::{Error, ErrorType};

#[derive(Debug, Clone)]
pub struct File {
    pub name: String,
    /// Where the file is until the request ends (`tmp_name`).
    pub path: String,
    /// The size the request gave.
    pub size: Option<i64>,
}

/// An entry of `$request->getFiles()`, whose fields are lists when the client named it `file[]`.
impl TryFrom<&Value> for File {
    type Error = Error;

    fn try_from(file: &Value) -> Result<Self, Error> {
        let field = |key: &str| match file.get(key)? {
            Value::Array(values) => values.first(),
            value => Some(value),
        };
        let text = |key: &str| field(key).and_then(Value::as_str).unwrap_or_default().to_owned();
        let path = text("tmp_name");
        if path.is_empty() {
            return Err(Error::new(ErrorType::StorageInvalidFile));
        }
        let size = field("size").and_then(|size| size.as_i64().or_else(|| size.as_str()?.parse().ok()));
        Ok(Self { name: text("name"), path, size })
    }
}

pub fn to_device_metadata(meta: &Map<String, Value>) -> Metadata {
    let parts = meta.get("parts").and_then(Value::as_object).map(|map| {
        let mut out = IndexMap::new();
        for (k, v) in map {
            if let Ok(num) = k.parse::<i64>() {
                let part = match v {
                    Value::String(etag) => Part::Etag(etag.clone()),
                    _ => Part::Received,
                };
                out.insert(num, part);
            }
        }
        out
    });
    Metadata {
        parts,
        chunks: meta.get("chunks").and_then(Value::as_i64),
        content_type: meta.get("content_type").and_then(Value::as_str).map(str::to_owned),
        upload_id: meta.get("uploadId").and_then(Value::as_str).map(str::to_owned),
        whole: meta.get("whole").and_then(Value::as_bool),
    }
}

pub fn apply_device_metadata(meta: &mut Map<String, Value>, device_meta: &Metadata) {
    if let Some(parts) = &device_meta.parts {
        let mut map = Map::new();
        for (num, part) in parts {
            let val = match part {
                Part::Received => Value::Bool(true),
                Part::Etag(etag) => Value::String(etag.clone()),
            };
            map.insert(num.to_string(), val);
        }
        meta.insert("parts".to_owned(), Value::Object(map));
    }
    if let Some(chunks) = device_meta.chunks {
        meta.insert("chunks".to_owned(), Value::from(chunks));
    }
    if let Some(ct) = &device_meta.content_type {
        meta.insert("content_type".to_owned(), Value::String(ct.clone()));
    }
    if let Some(upload_id) = &device_meta.upload_id {
        meta.insert("uploadId".to_owned(), Value::String(upload_id.clone()));
    }
    if let Some(whole) = device_meta.whole {
        meta.insert("whole".to_owned(), Value::Bool(whole));
    }
}
