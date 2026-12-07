//! The identity last read of each document that has [`crate::database::Filter::independent`]
//! decodes: its `$id`, `$sequence` and `$tenant`, by the document's cache key (which names its
//! collection).
//!
//! Those fields and `$collection` are all such a decode reads, and a document keeps them for as long as it
//! exists. A read of the document from the database starts its independent decodes for the
//! identity remembered here while the document itself is read, instead of after, and uses them
//! only when the document read back has that identity: one round trip to the database instead
//! of two. A document deleted and created again under its id has a new `$sequence`, so its
//! decodes are made again, in their turn.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use crate::document::{self, Document};
use crate::value::Value;

/// The most identities kept. Past it the oldest half is forgotten.
const KEPT: usize = 8192;

/// One remembered identity, and when it was remembered.
struct Remembered {
    fields: [Option<Value>; 3],
    at: u64,
}

#[derive(Default)]
struct Identities {
    by_key: HashMap<String, Remembered>,
    clock: u64,
}

static IDENTITIES: LazyLock<Mutex<Identities>> = LazyLock::new(Mutex::default);

const FIELDS: [&str; 3] = [document::ID, document::SEQUENCE, document::TENANT];

fn fields(document: &Document) -> [Option<Value>; 3] {
    FIELDS.map(|field| document.get(field).filter(|v| !matches!(v, Value::Null)).cloned())
}

fn identities() -> std::sync::MutexGuard<'static, Identities> {
    IDENTITIES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Remembers `document`'s identity under its cache key `key`.
pub(crate) fn remember(key: &str, document: &Document) {
    let fields = fields(document);
    if fields[0].is_none() || fields[1].is_none() {
        return;
    }
    let mut identities = identities();
    if identities.by_key.get(key).is_some_and(|r| r.fields == fields) {
        return;
    }
    identities.clock += 1;
    let at = identities.clock;
    if identities.by_key.len() >= KEPT && !identities.by_key.contains_key(key) {
        let mut ages: Vec<u64> = identities.by_key.values().map(|r| r.at).collect();
        ages.sort_unstable();
        let oldest_kept = ages[ages.len() / 2];
        identities.by_key.retain(|_, r| r.at >= oldest_kept);
    }
    identities.by_key.insert(key.to_owned(), Remembered { fields, at });
}

/// The identity remembered under `key`, as a document of `collection` holding only those
/// fields.
pub(crate) fn recall(key: &str, collection: &str) -> Option<Document> {
    let identities = identities();
    let remembered = identities.by_key.get(key)?;
    let mut document = Document::default();
    for (field, value) in FIELDS.iter().zip(&remembered.fields) {
        if let Some(value) = value {
            document.put(*field, value.clone());
        }
    }
    document.put(document::COLLECTION, Value::from(collection));
    Some(document)
}

/// Whether `document` has `identity`'s `$id`, `$sequence`, `$tenant` and `$collection`.
pub(crate) fn matches(identity: &Document, document: &Document) -> bool {
    fields(identity) == fields(document) && identity.get(document::COLLECTION) == document.get(document::COLLECTION)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(id: &str, sequence: &str, collection: &str) -> Document {
        let mut document = Document::default();
        document.put(document::ID, Value::from(id));
        document.put(document::SEQUENCE, Value::from(sequence));
        document.put(document::COLLECTION, Value::from(collection));
        document.put("name", Value::from("ignored"));
        document
    }

    #[test]
    fn recalls_the_identity_alone_and_matches_only_the_same_one() {
        let read = document("identities-p1", "7", "projects");
        remember("identities:p1", &read);
        let identity = recall("identities:p1", "projects").unwrap();
        assert_eq!(identity.get("name"), None);
        assert!(matches(&identity, &read));
        assert!(!matches(&identity, &document("identities-p1", "8", "projects")));
        assert!(!matches(&identity, &document("identities-p2", "7", "projects")));
        let mut tenanted = read.clone();
        tenanted.put(document::TENANT, Value::from(3));
        assert!(!matches(&identity, &tenanted));
        assert!(!matches(&identity, &document("identities-p1", "7", "keys")));
        assert!(recall("identities:unknown", "projects").is_none());
    }

    #[test]
    fn a_document_without_a_sequence_is_not_remembered() {
        let mut read = Document::default();
        read.put(document::ID, Value::from("identities-bare"));
        remember("identities:bare", &read);
        assert!(recall("identities:bare", "projects").is_none());
    }
}
