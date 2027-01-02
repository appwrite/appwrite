//! `Appwrite\Utopia\Database\Hook\Metadata`: stamps `$databaseId` and `$collectionId` (or
//! `$tableId`) on every document a read returns, and on the related documents nested in it,
//! and counts the operations each document is metered for (`Appwrite\Usage\Operations`).
//!
//! PHP resolves a related collection's public ID and relationships as it meets them
//! (`Metadata::resolver()`'s `discover()`, `getRelationships()`). Here they are read before the
//! read, by the same walk: from the collection read, through each relationship's
//! `relatedCollection`, over the database's collections ([`Graph::load`]). The decorator then
//! reads no database while the read holds its connection.

use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use futures_util::StreamExt;
use futures_util::future::BoxFuture;
use utopia_database::database::RELATION_MAX_DEPTH;
use utopia_database::event::Event;
use utopia_database::hook::Decorator;
use utopia_database::value::{Ext, to_text};
use utopia_database::{Collection, Database, Document, Result, Value};

use crate::api::Parents;
use crate::related;

/// A relationship attribute: its key and the internal ID of the collection it relates to.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Relationship {
    key: String,
    related: String,
    /// [`related::links_on_related`].
    links_on_related: bool,
}

/// The collections a read can reach through relationships, by their internal IDs
/// (`database_<n>_collection_<m>`): their public IDs and their relationships.
#[derive(Debug, Default)]
pub(crate) struct Graph {
    public_ids: HashMap<String, String>,
    relationships: HashMap<String, Vec<Relationship>>,
    /// The disabled ones, by their internal IDs.
    disabled: HashSet<String>,
}

impl Graph {
    /// The collection of `parents` alone, which has no relationship.
    pub(crate) fn single(parents: &Parents) -> Self {
        let mut graph = Graph::default();
        graph.public_ids.insert(parents.table.clone(), parents.collection.id().to_owned());
        graph
    }

    /// The graph from the collection of `parents`, through each relationship, as `discover()`
    /// walks it: each collection read from the database's catalog without authorization, to the
    /// depth `decorateRelationships()` stamps to. Only a read that loads relationships (`selects`)
    /// walks it.
    pub(crate) async fn load(db: &Database, parents: &Parents, selects: bool) -> Result<Self> {
        if !selects || !parents.has_relationships() {
            return Ok(Graph::single(parents));
        }
        let catalog = format!("database_{}", parents.database_sequence());
        let table = |collection: &Document| {
            format!("{catalog}_collection_{}", appwrite_core::database::documents::sequence_text(collection))
        };
        let mut graph = Graph::default();
        // Relationships by the public ID of the collection they relate to, until every
        // collection is read.
        let mut named: HashMap<String, Vec<(String, String, bool)>> = HashMap::new();
        let mut seen = vec![parents.collection.id().to_owned()];
        // One depth at a time: the collections a depth relates to are read at the same time, as
        // many as the database's fan-out allows (each holds at most one connection, on a miss).
        let mut level = vec![parents.collection.clone()];
        let mut depth = 0;
        while !level.is_empty() {
            let mut reads = Vec::new();
            for collection in &level {
                let internal = table(collection);
                graph.public_ids.insert(internal.clone(), collection.id().to_owned());
                if !related::is_enabled(collection) {
                    graph.disabled.insert(internal.clone());
                }
                let mut relationships = Vec::new();
                for attribute in collection.documents("attributes").unwrap_or_default() {
                    if !matches!(attribute.get("type"), Some(Value::Str(kind)) if kind.as_bytes() == b"relationship") {
                        continue;
                    }
                    let related = option(&attribute, "relatedCollection");
                    if related.is_empty() {
                        continue;
                    }
                    if depth + 1 < RELATION_MAX_DEPTH && !seen.contains(&related) {
                        seen.push(related.clone());
                        reads.push(related.clone());
                    }
                    let links_on_related = related::links_on_related(&attribute);
                    relationships.push((
                        attribute.get("key").map(to_text).unwrap_or_default(),
                        related,
                        links_on_related,
                    ));
                }
                named.insert(internal, relationships);
            }
            let branches = db.fan_out(reads.len().saturating_sub(1));
            let width = 1 + branches.as_ref().map_or(0, |branches| branches.num_permits());
            let mut pending: Vec<BoxFuture<'_, Result<Document>>> = Vec::with_capacity(reads.len());
            for related in &reads {
                let read = db.get_document(&catalog, related, Vec::new(), false);
                let authorization = db.authorization();
                pending.push(Box::pin(async move { authorization.skip(db.silent(read)).await }));
            }
            let read: Vec<Result<Document>> = futures_util::stream::iter(pending).buffered(width).collect().await;
            drop(branches);
            level = Vec::with_capacity(read.len());
            for document in read {
                let document = document?;
                if !document.is_empty() {
                    level.push(document);
                }
            }
            depth += 1;
        }
        let tables: HashMap<&str, &str> =
            graph.public_ids.iter().map(|(internal, public)| (public.as_str(), internal.as_str())).collect();
        let relationships = named
            .into_iter()
            .map(|(collection, relationships)| {
                let relationships = relationships
                    .into_iter()
                    .filter_map(|(key, related, links_on_related)| {
                        tables.get(related.as_str()).map(|table| Relationship {
                            key,
                            related: (*table).to_owned(),
                            links_on_related,
                        })
                    })
                    .collect();
                (collection, relationships)
            })
            .collect();
        graph.relationships = relationships;
        Ok(graph)
    }

    /// `publicId()`: the public ID of an internal collection ID, or the internal ID when the read
    /// cannot reach that collection.
    fn public_id(&self, internal: &str) -> String {
        self.public_ids.get(internal).cloned().unwrap_or_else(|| internal.to_owned())
    }

    fn relationships(&self, collection: &str) -> &[Relationship] {
        self.relationships.get(collection).map(Vec::as_slice).unwrap_or_default()
    }
}

/// `options[$name]` of an attribute document, as text.
fn option(attribute: &Document, name: &str) -> String {
    match attribute.get("options") {
        Some(Value::Array(options) | Value::Object(options)) => options.get_str(name).map(to_text).unwrap_or_default(),
        Some(Value::Ext(Ext::Document(options))) => options.get(name).map(to_text).unwrap_or_default(),
        _ => String::new(),
    }
}

/// The decorator of one request's database (`getDatabasesDB`).
pub(crate) struct Metadata {
    database_id: String,
    /// `$collectionId` or `$tableId`.
    attribute: &'static str,
    graph: Graph,
}

impl Metadata {
    /// The decorator of reads in database `database_id`, over the collections of `graph`;
    /// `attribute` is `$collectionId` or `$tableId`.
    pub(crate) fn new(database_id: &str, attribute: &'static str, graph: Graph) -> Self {
        Metadata { database_id: database_id.to_owned(), attribute, graph }
    }

    /// `Operations::reads()`: the operations `documents` of collection `table` are metered for:
    /// one each, and one more for each related document, or empty list of them, nested in it
    /// (what `decorate()` records for each).
    pub(crate) fn reads<'a>(&self, table: &str, documents: impl IntoIterator<Item = &'a Document>) -> i64 {
        self.counts(table, documents).into_iter().sum()
    }

    /// The operations each document is metered for, in order (`Operations::counts()`).
    pub(crate) fn counts<'a>(&self, table: &str, documents: impl IntoIterator<Item = &'a Document>) -> Vec<i64> {
        documents.into_iter().map(|document| 1 + self.count(table, document, 0)).collect()
    }

    /// The operations `decorateRelationships()` counts for the related documents of `document`,
    /// a document of `collection`. A relationship PHP's `empty()` holds empty counts one when it
    /// is a list: an object never is empty there.
    fn count(&self, collection: &str, document: &Document, depth: i64) -> i64 {
        if depth >= RELATION_MAX_DEPTH - 1 {
            return 0;
        }
        let mut operations = 0;
        for relationship in self.graph.relationships(collection) {
            let Some(related) = document.get(&relationship.key) else {
                continue;
            };
            if !related.truthy() {
                operations += i64::from(matches!(related, Value::Array(_)));
                continue;
            }
            let mut tally = |relation: &Value| {
                if let Value::Ext(Ext::Document(relation)) = relation {
                    operations += 1 + self.count(&relationship.related, relation, depth + 1);
                }
            };
            match related {
                Value::Array(relations) => relations.values().for_each(&mut tally),
                relation => tally(relation),
            }
        }
        operations
    }

    /// `RelatedCollections::strip()`: leaves the documents of disabled related collections out of
    /// `document`, a document of `table` a write answers with. It reads nothing, so it cannot
    /// fail once the write is stored.
    pub(crate) fn strip(&self, table: &str, document: &mut Document) {
        for relationship in self.graph.relationships(table) {
            let Some(value) = document.get_mut(&relationship.key) else {
                continue;
            };
            if self.graph.disabled.contains(&relationship.related) {
                related::strip(value, relationship.links_on_related);
                continue;
            }
            let mut nested = |relation: &mut Value| {
                if let Value::Ext(Ext::Document(relation)) = relation {
                    self.strip(&relationship.related, relation);
                }
            };
            match value {
                Value::Array(relations) => relations.for_each_value_mut(&mut nested),
                relation => nested(relation),
            }
        }
    }

    /// `decorateRelationships()`: stamps the related documents of `document`, a document of
    /// `collection`.
    fn decorate_relationships(&self, collection: &str, document: &mut Document, depth: i64) {
        if depth >= RELATION_MAX_DEPTH - 1 {
            return;
        }
        let parent = self.graph.public_id(collection);
        for relationship in self.graph.relationships(collection) {
            let Some(related) = document.get_mut(&relationship.key) else {
                continue;
            };
            if !related.truthy() {
                continue;
            }
            let mut stamp = |relation: &mut Value| {
                if let Value::Ext(Ext::Document(relation)) = relation {
                    relation.put("$databaseId", Value::from(self.database_id.as_str()));
                    let internal = relation.collection().to_owned();
                    let id = if internal.is_empty() { parent.clone() } else { self.graph.public_id(&internal) };
                    relation.put(self.attribute, Value::from(id.as_str()));
                    self.decorate_relationships(&relationship.related, relation, depth + 1);
                }
            };
            match related {
                Value::Array(relations) => relations.for_each_value_mut(&mut stamp),
                relation => stamp(relation),
            }
        }
    }
}

#[async_trait]
impl Decorator for Metadata {
    async fn decorate(&self, _event: Event, collection: &Collection, mut document: Document) -> Result<Document> {
        if document.is_empty() || collection.id() == "_metadata" {
            return Ok(document);
        }
        let collection_id = self.graph.public_id(collection.id());
        document.put("$databaseId", Value::from(self.database_id.as_str()));
        document.put(self.attribute, Value::from(collection_id.as_str()));
        self.decorate_relationships(collection.id(), &mut document, 0);
        Ok(document)
    }
}
