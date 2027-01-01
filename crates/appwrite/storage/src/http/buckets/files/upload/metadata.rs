//! Upload metadata conversion, chunked-part merging, and MD5 digest signatures.

use std::collections::BTreeMap;

use md5::{Digest, Md5};
use serde_json::{Map, Value as Json};
use utopia_database::Document;

use appwrite_core::database::documents::Attributes;

use crate::schema::file as file_attr;

pub fn md5_hex(data: &[u8]) -> String {
    hex::encode(Md5::digest(data))
}

pub(crate) fn doc_metadata(doc: &Document) -> Map<String, Json> {
    match doc.json(file_attr::METADATA) {
        Some(Json::Object(map)) => map,
        Some(Json::String(text)) => serde_json::from_str(&text).unwrap_or_default(),
        _ => Map::new(),
    }
}

pub use appwrite_core::upload::{apply_device_metadata, to_device_metadata};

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
