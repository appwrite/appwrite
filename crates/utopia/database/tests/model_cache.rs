#![cfg(feature = "memory")]
//! Process-wide in-memory model cache opt-out (`set_model_cache_enabled`).
//!
//! Runs in its own test binary so toggling the process-wide flag cannot race
//! with unit tests that assert model sharing when caching is enabled.

use std::sync::Arc;

use utopia_cache::{Cache, Memory as MemoryCache};
use utopia_database::adapter::memory::Memory;
use utopia_database::{
    Array, Attribute, Collection, Database, Document, Permission, Role, Value, set_model_cache_enabled,
};

#[utopia_async::test]
async fn disabling_model_cache_serves_reads_without_sharing_retained_models() {
    let adapter = Arc::new(Memory::new());
    let cache = Arc::new(Cache::from_dyn(Arc::new(MemoryCache::new())));
    let db = Database::new(adapter, cache);
    db.set_namespace("model_cache_test");
    db.create(None).await.unwrap();

    let any = Role::any();
    let collection = Collection::create(
        "items",
        "Items",
        vec![Attribute::string("title", 256)],
        vec![],
        Some(vec![Permission::read(&any).to_string(), Permission::create(&any).to_string()]),
        false,
        Array::new(),
    )
    .unwrap();
    db.create_collection(collection).await.unwrap();

    let mut doc = Document::default();
    doc.put("$id", Value::from("item-1"));
    doc.put("title", Value::from("alpha"));
    db.create_document("items", doc).await.unwrap();

    // Warm the external cache and in-memory memos with model caching enabled.
    let col_a = db.get_collection("items").await.unwrap();
    let col_b = db.get_collection("items").await.unwrap();
    assert!(
        col_a.as_array().shares(col_b.as_array()),
        "collection reads share memoized models when model caching is enabled"
    );

    // Disable both decoded and model in-process caches.
    utopia_cache::set_decoded_cache_enabled(false);
    set_model_cache_enabled(false);

    let col_c = db.get_collection("items").await.unwrap();
    let col_d = db.get_collection("items").await.unwrap();
    assert_eq!(col_c.id(), "items");
    assert_eq!(col_d.id(), "items");
    assert!(
        !col_c.as_array().shares(col_d.as_array()),
        "collection reads must not retain or share memoized models when disabled"
    );

    let doc_a = db.get_document("items", "item-1", vec![], false).await.unwrap();
    let doc_b = db.get_document("items", "item-1", vec![], false).await.unwrap();
    assert_eq!(doc_a.get("title"), Some(&Value::from("alpha")));
    assert_eq!(doc_b.get("title"), Some(&Value::from("alpha")));
    assert!(
        !doc_a.as_array().shares(doc_b.as_array()),
        "document reads must not retain or share memoized models when disabled"
    );

    // Re-enabling restores normal memoization.
    utopia_cache::set_decoded_cache_enabled(true);
    set_model_cache_enabled(true);
    let col_e = db.get_collection("items").await.unwrap();
    let col_f = db.get_collection("items").await.unwrap();
    assert!(col_e.as_array().shares(col_f.as_array()));
}
