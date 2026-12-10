//! The schema area's PHP unit tests that run on `Adapter\Memory`, on the
//! Rust Memory adapter (through [`Intercepted`] where PHP subclasses
//! Memory to override a method).

mod attributes;
mod cache;
mod collections;
mod definitions;
mod indexes;
mod relationships;
mod types;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::attribute::Attribute;
use crate::collection::Collection;
use crate::database::Database;
use crate::database::testing_intercepted::{Intercepted, memory_database};
use crate::document::Document;
use crate::error::{Error, Kind};
use crate::index::Index;
use crate::value::Array;

/// A fresh Memory database under a namespace of its own.
pub(super) async fn memory() -> (Arc<Intercepted>, Database) {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let adapter = Intercepted::new();
    let namespace = format!("schema_{}", NEXT.fetch_add(1, Ordering::SeqCst));
    let database = memory_database(adapter.clone(), &namespace).await;
    (adapter, database)
}

/// `Collection::create($id, attributes: ..., indexes: ...)`.
pub(super) fn collection(id: &str, attributes: Vec<Attribute>, indexes: Vec<Index>) -> Collection {
    Collection::create(id, "", attributes, indexes, None, true, Array::new()).expect("a collection")
}

/// The keys of the collection's attributes.
pub(super) async fn attribute_keys(database: &Database, collection: &str) -> Vec<String> {
    let definition = database.get_collection(collection).await.unwrap();
    definition.attributes().unwrap().iter().map(|attribute| attribute.key.clone()).collect()
}

/// The keys of the collection's indexes.
pub(super) async fn index_keys(database: &Database, collection: &str) -> Vec<String> {
    database
        .get_collection(collection)
        .await
        .unwrap()
        .indexes()
        .unwrap()
        .iter()
        .map(|index| index.key.clone())
        .collect()
}

/// A unique index over `attributes`.
pub(super) fn unique(key: &str, attributes: &[&str]) -> Index {
    Index::unique(key, attributes.iter().copied(), Vec::new(), Vec::new()).unwrap()
}

/// Whether a metadata write lists the attribute `key`.
pub(super) fn lists(document: &Document, key: &str) -> bool {
    Collection::from_document(document)
        .ok()
        .and_then(|definition| {
            definition.attributes().ok().map(|attributes| attributes.iter().any(|attribute| attribute.key == key))
        })
        .unwrap_or(false)
}

pub(super) fn runtime(message: &str) -> Error {
    Error::new(Kind::Runtime, message)
}
