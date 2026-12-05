//! `Appwrite\Utopia\Database\Hook\Metadata`: stamps `$databaseId` and `$collectionId` (or
//! `$tableId`) on every document a read returns, and on the related documents nested in it,
//! and counts the operations each document is metered for (`Appwrite\Usage\Operations`).

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use utopia_database::database::RELATION_MAX_DEPTH;
use utopia_database::event::Event;
use utopia_database::hook::Decorator;
use utopia_database::value::Ext;
use utopia_database::{Collection, Document, Result, Value};

/// A relationship attribute: its key and the internal ID of the collection it relates to
/// (`options.relatedCollection`).
#[derive(Debug, Clone)]
struct Relationship {
    key: String,
    related: String,
}

/// The decorator of one request's database (`getDatabasesDB`).
pub(crate) struct Metadata {
    database_id: String,
    /// `$collectionId` or `$tableId`.
    attribute: &'static str,
    /// Internal collection IDs (`database_<n>_collection_<m>`) by their public ones.
    public_ids: Mutex<HashMap<String, String>>,
    relationships: Mutex<HashMap<String, Vec<Relationship>>>,
    /// The operations of each document decorated, by its collection's internal ID and its ID:
    /// the last decoration of a document is the one the caller receives.
    operations: Mutex<HashMap<(String, String), i64>>,
}

impl Metadata {
    /// The decorator of reads in database `database_id`, whose collection `table` (an internal
    /// ID) is `collection_id`; `attribute` is `$collectionId` or `$tableId`.
    pub(crate) fn new(database_id: &str, attribute: &'static str, table: &str, collection_id: &str) -> Self {
        Metadata {
            database_id: database_id.to_owned(),
            attribute,
            public_ids: Mutex::new(HashMap::from([(table.to_owned(), collection_id.to_owned())])),
            relationships: Mutex::default(),
            operations: Mutex::default(),
        }
    }

    /// `Operations::reads()`: the operations `documents` of collection `table` are metered for,
    /// one for a document this decorator never saw.
    pub(crate) fn reads<'a>(&self, table: &str, documents: impl IntoIterator<Item = &'a Document>) -> i64 {
        let operations = self.operations.lock().unwrap_or_else(|e| e.into_inner());
        documents
            .into_iter()
            .map(|document| operations.get(&(table.to_owned(), document.id().to_owned())).copied().unwrap_or(1))
            .sum()
    }

    /// `publicId()`: the public ID of an internal collection ID, or the internal ID when it is
    /// not one this decorator knows.
    fn public_id(&self, internal: &str) -> String {
        let ids = self.public_ids.lock().unwrap_or_else(|e| e.into_inner());
        ids.get(internal).cloned().unwrap_or_else(|| internal.to_owned())
    }

    /// `getRelationships()`: the relationship attributes of `collection`, remembered by its ID.
    fn remember(&self, collection: &Collection) -> Result<()> {
        let mut cache = self.relationships.lock().unwrap_or_else(|e| e.into_inner());
        if cache.contains_key(collection.id()) {
            return Ok(());
        }
        let relationships = collection
            .attributes()?
            .iter()
            .filter_map(|attribute| {
                attribute
                    .relationship
                    .as_ref()
                    .map(|r| Relationship { key: attribute.key.clone(), related: r.related_collection.clone() })
            })
            .collect();
        cache.insert(collection.id().to_owned(), relationships);
        Ok(())
    }

    fn relationships(&self, collection: &str) -> Vec<Relationship> {
        let cache = self.relationships.lock().unwrap_or_else(|e| e.into_inner());
        cache.get(collection).cloned().unwrap_or_default()
    }

    /// `decorateRelationships()`: stamps the related documents of `document`, a document of
    /// `collection`, and returns how many operations they count for. A relationship PHP's
    /// `empty()` holds empty counts one when it is a list: an object never is empty there.
    fn decorate_relationships(&self, collection: &str, document: &mut Document, depth: i64) -> i64 {
        if depth >= RELATION_MAX_DEPTH - 1 {
            return 0;
        }
        let mut operations = 0;
        let parent = self.public_id(collection);
        for relationship in self.relationships(collection) {
            let Some(related) = document.get_mut(&relationship.key) else {
                continue;
            };
            if !related.truthy() {
                if matches!(related, Value::Array(_)) {
                    operations += 1;
                }
                continue;
            }
            let mut stamp = |relation: &mut Value| {
                if let Value::Ext(Ext::Document(relation)) = relation {
                    operations += 1;
                    relation.put("$databaseId", Value::from(self.database_id.as_str()));
                    let internal = relation.collection().to_owned();
                    let id = if internal.is_empty() { parent.clone() } else { self.public_id(&internal) };
                    relation.put(self.attribute, Value::from(id.as_str()));
                    operations += self.decorate_relationships(&relationship.related, relation, depth + 1);
                }
            };
            match related {
                Value::Array(relations) => crate::each_mut(relations, &mut stamp),
                relation => stamp(relation),
            }
        }
        operations
    }
}

#[async_trait]
impl Decorator for Metadata {
    async fn decorate(&self, _event: Event, collection: &Collection, mut document: Document) -> Result<Document> {
        if document.is_empty() || collection.id() == "_metadata" {
            return Ok(document);
        }
        let collection_id = self.public_id(collection.id());
        document.put("$databaseId", Value::from(self.database_id.as_str()));
        document.put(self.attribute, Value::from(collection_id.as_str()));
        self.remember(collection)?;
        let operations = 1 + self.decorate_relationships(collection.id(), &mut document, 0);
        let key = (collection.id().to_owned(), document.id().to_owned());
        self.operations.lock().unwrap_or_else(|e| e.into_inner()).insert(key, operations);
        Ok(document)
    }
}
