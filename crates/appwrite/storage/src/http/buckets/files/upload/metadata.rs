//! Upload metadata conversion, chunked-part merging, and MD5 digest signatures.

use std::collections::BTreeMap;

use indexmap::IndexMap;
use md5::{Digest, Md5};
use serde_json::{Map, Value as Json};
use utopia_database::Document;
use utopia_storage::{Metadata, Part};

use appwrite_core::database::documents::Attributes;

use crate::schema::file as file_attr;

pub(crate) fn md5_hex(data: &[u8]) -> String {
    hex::encode(Md5::digest(data))
}

pub(crate) fn doc_metadata(doc: &Document) -> Map<String, Json> {
    match doc.json(file_attr::METADATA) {
        Some(Json::Object(map)) => map,
        Some(Json::String(text)) => serde_json::from_str(&text).unwrap_or_default(),
        _ => Map::new(),
    }
}

pub(crate) fn to_device_metadata(meta: &Map<String, Json>) -> Metadata {
    let parts = meta.get("parts").and_then(Json::as_object).map(|map| {
        let mut out = IndexMap::new();
        for (k, v) in map {
            if let Ok(num) = k.parse::<i64>() {
                let part = match v {
                    Json::String(etag) => Part::Etag(etag.clone()),
                    _ => Part::Received,
                };
                out.insert(num, part);
            }
        }
        out
    });
    Metadata {
        parts,
        chunks: meta.get("chunks").and_then(Json::as_i64),
        content_type: meta.get("content_type").and_then(Json::as_str).map(str::to_owned),
        upload_id: meta.get("uploadId").and_then(Json::as_str).map(str::to_owned),
        whole: meta.get("whole").and_then(Json::as_bool),
    }
}

pub(crate) fn apply_device_metadata(meta: &mut Map<String, Json>, device_meta: &Metadata) {
    if let Some(parts) = &device_meta.parts {
        let mut map = Map::new();
        for (num, part) in parts {
            let val = match part {
                Part::Received => Json::Bool(true),
                Part::Etag(etag) => Json::String(etag.clone()),
            };
            map.insert(num.to_string(), val);
        }
        meta.insert("parts".to_owned(), Json::Object(map));
    }
    if let Some(chunks) = device_meta.chunks {
        meta.insert("chunks".to_owned(), Json::from(chunks));
    }
    if let Some(ct) = &device_meta.content_type {
        meta.insert("content_type".to_owned(), Json::String(ct.clone()));
    }
    if let Some(upload_id) = &device_meta.upload_id {
        meta.insert("uploadId".to_owned(), Json::String(upload_id.clone()));
    }
    if let Some(whole) = device_meta.whole {
        meta.insert("whole".to_owned(), Json::Bool(whole));
    }
}

pub(crate) fn merge(stored: &Map<String, Json>, current: &Map<String, Json>) -> Map<String, Json> {
    let mut merged = stored.clone();
    for (k, v) in current {
        merged.insert(k.clone(), v.clone());
    }

    if stored.contains_key("parts") || current.contains_key("parts") {
        let sorted = merge_numeric_map(stored, current, "parts");
        let count = sorted.len() as i64;
        merged.insert("parts".to_owned(), Json::Object(sorted));
        merged.insert("chunks".to_owned(), Json::from(count));
    }

    if stored.contains_key("digests") || current.contains_key("digests") {
        // PHP: `($current['digests'] ?? []) + ($stored['digests'] ?? [])` (current wins on collision).
        let sorted = merge_numeric_map(stored, current, "digests");
        merged.insert("digests".to_owned(), Json::Object(sorted));
    }

    merged
}

fn merge_numeric_map(stored: &Map<String, Json>, current: &Map<String, Json>, key: &str) -> Map<String, Json> {
    let mut sorted: BTreeMap<i64, Json> = BTreeMap::new();
    for src in [stored, current] {
        if let Some(entries) = src.get(key).and_then(Json::as_object) {
            for (k, v) in entries {
                if let Ok(num) = k.parse::<i64>() {
                    sorted.insert(num, v.clone());
                }
            }
        }
    }
    sorted.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

pub(crate) fn digests_signature(meta: &Map<String, Json>) -> String {
    let mut sorted: BTreeMap<i64, String> = BTreeMap::new();
    if let Some(digests) = meta.get("digests").and_then(Json::as_object) {
        for (k, v) in digests {
            if let (Ok(num), Some(hex_str)) = (k.parse::<i64>(), v.as_str()) {
                sorted.insert(num, hex_str.to_owned());
            }
        }
    }
    if sorted.len() == 1 {
        return sorted.into_values().next().unwrap_or_default();
    }
    let count = sorted.len();
    let mut combined = Vec::with_capacity(count * 16);
    for digest in sorted.into_values() {
        if let Ok(raw) = hex::decode(&digest) {
            combined.extend_from_slice(&raw);
        }
    }
    format!("{}-{count}", md5_hex(&combined))
}
