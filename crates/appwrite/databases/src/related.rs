//! `Appwrite\Databases\RelatedCollections`: the `enabled` flag of a collection applied to the
//! requests that reach it through a relationship, as every request that names the collection
//! applies it. API keys and privileged users reach disabled collections, so nothing here runs
//! for them.

use utopia_database::value::{Ext, to_text};
use utopia_database::{Array, Document, Value};
use utopia_query::{Method, Query};

use appwrite_core::Result;
use appwrite_core::platform::BoxFuture;

use crate::Api;
use crate::api;
use crate::write::{Catalog, option, related_collection, relationships};

/// `assertQueries()`: refuses queries that select, filter, order or group by an attribute of a
/// disabled related collection.
pub(crate) fn check_queries<'x>(
    api: Api,
    collection: Document,
    queries: Vec<&'x Query>,
    catalog: &'x mut Catalog<'_>,
) -> BoxFuture<'x, Result<()>> {
    Box::pin(async move {
        let relationships = relationships(&collection);
        if relationships.is_empty() {
            return Ok(());
        }
        for query in queries {
            let nested: Vec<&Query> = query.nested().collect();
            if query.method() == Method::Relationship {
                if let Some((_, relationship)) = relationships.iter().find(|(key, _)| key == query.attribute()) {
                    let related = enabled(api, relationship, catalog).await?;
                    check_queries(api, related, nested, catalog).await?;
                }
                continue;
            }
            check_path(api, &collection, query.attribute(), catalog).await?;
            // The values of these methods are attributes. Those of any other are data, whatever they look like.
            if matches!(query.method(), Method::Select | Method::GroupBy | Method::Exists | Method::NotExists) {
                for value in query.values().values() {
                    if let php_std::Value::Str(path) = value {
                        check_path(api, &collection, &String::from_utf8_lossy(path.as_bytes()), catalog).await?;
                    }
                }
            }
            check_queries(api, collection.clone(), nested, catalog).await?;
        }
        Ok(())
    })
}

/// `assertData()`: refuses data that creates or changes a document of a disabled related
/// collection: a nested document at any depth, or a link that is stored on the related document.
/// Clearing such a link changes the documents it is stored on, except for a document being
/// created (`creates`), which has none.
pub(crate) fn check_data<'x>(
    api: Api,
    collection: Document,
    data: &'x Array,
    creates: bool,
    catalog: &'x mut Catalog<'_>,
) -> BoxFuture<'x, Result<()>> {
    Box::pin(async move {
        for (name, relationship) in relationships(&collection) {
            let Some(value) = data.get_str(&name) else { continue };
            if !value.truthy() {
                if !creates && links_on_related(&relationship) {
                    enabled(api, &relationship, catalog).await?;
                }
                continue;
            }
            let relations: Vec<&Value> = match value {
                Value::Array(items) if items.is_list() => items.values().collect(),
                other => vec![other],
            };
            for relation in relations {
                match relation {
                    Value::Array(nested) => {
                        let related = enabled(api, &relationship, catalog).await?;
                        check_data(api, related, nested, false, catalog).await?;
                    }
                    _ if links_on_related(&relationship) => {
                        enabled(api, &relationship, catalog).await?;
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    })
}

/// Whether a link is stored on the related document, so that setting it changes that document
/// (`linksOnRelated()`).
pub(crate) fn links_on_related(relationship: &Document) -> bool {
    let child = option(relationship, "side").is_some_and(|side| to_text(&side) == "child");
    match option(relationship, "relationType").map(|kind| to_text(&kind)).as_deref() {
        Some("oneToOne") => option(relationship, "twoWay").is_some_and(|two_way| two_way.truthy()),
        Some("oneToMany") => !child,
        Some("manyToOne") => child,
        _ => false,
    }
}

/// `isEnabled()`: a related collection that no longer exists is left to the database.
pub(crate) fn is_enabled(collection: &Document) -> bool {
    collection.is_empty() || api::enabled(collection)
}

/// What a disabled collection's documents leave under a relationship (`strip()`): the ID of a
/// link the document stores itself, as a read without relationships returns it, or nothing.
pub(crate) fn strip(value: &mut Value, links_on_related: bool) {
    match value {
        Value::Array(items) if items.values().any(|item| matches!(item, Value::Ext(Ext::Document(_)))) => {
            *value = Value::Array(Array::new());
        }
        Value::Ext(Ext::Document(document)) => {
            *value = if links_on_related { Value::Null } else { Value::from(document.id()) };
        }
        _ => {}
    }
}

/// `assertPath()`: each relationship `path` goes through leads to an enabled collection.
async fn check_path(api: Api, collection: &Document, path: &str, catalog: &mut Catalog<'_>) -> Result<()> {
    let mut collection = collection.clone();
    let mut path = path;
    while let Some((key, rest)) = path.split_once('.') {
        let relationships = relationships(&collection);
        let Some((_, relationship)) = relationships.iter().find(|(name, _)| name == key) else { return Ok(()) };
        collection = enabled(api, relationship, catalog).await?;
        path = rest;
    }
    Ok(())
}

/// The related collection, refused exactly as a request that names it is while it is disabled.
async fn enabled(api: Api, relationship: &Document, catalog: &mut Catalog<'_>) -> Result<Document> {
    let related = catalog.collection(&related_collection(relationship)).await?;
    if !is_enabled(&related) {
        return Err(api.parent_not_found(related.id()));
    }
    Ok(related)
}
