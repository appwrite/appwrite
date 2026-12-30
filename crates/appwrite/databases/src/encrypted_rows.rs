//! `Appwrite\Databases\EncryptedRows`: a list's rows whose encrypted values stay as they are
//! stored until [`EncryptedRows::decrypt`], in the rows of the collection listed and in the related
//! rows nested in them. The list cache, which PHP shares, holds the rows in that form.
//!
//! Which values are encrypted comes from each collection's schema, never from the rows: a
//! customer's JSON can hold any key.

use std::collections::BTreeMap;
use std::future::Future;

use appwrite_core::database::list_cache::{json, md5};
use futures_util::future::BoxFuture;
use utopia_database::database::RELATION_MAX_DEPTH;
use utopia_database::query::ParsedQuery;
use utopia_database::value::{Array, ArrayKey, Ext, to_text};
use utopia_database::{Attribute, Collection, Database, Document, Error, Kind, Result, Value};

const FILTER: &str = "encrypt";

pub struct EncryptedRows {
    database: Database,
    collection: String,
    /// The collections the rows can come from, by ID.
    collections: BTreeMap<String, Collection>,
}

impl EncryptedRows {
    /// `of()`: `None` when no collection the rows come from has an encrypted attribute.
    /// `collection` is the catalog's, which tells one that needs no further read, and `id` the one
    /// its rows are stored under. `related` tells whether the list nests related rows.
    pub async fn of(database: &Database, collection: &Document, id: &str, related: bool) -> Result<Option<Self>> {
        let attributes = collection.documents("attributes").unwrap_or_default();
        let related =
            related && attributes.iter().any(|a| a.get("type").is_some_and(|kind| to_text(kind) == "relationship"));
        let encrypted = attributes.iter().any(|a| match a.get("filters") {
            Some(Value::Array(filters)) => filters.values().any(|filter| to_text(filter) == FILTER),
            _ => false,
        });
        if !related && !encrypted {
            return Ok(None);
        }

        let mut collections = BTreeMap::new();
        let mut level = vec![id.to_owned()];
        let mut depth = 0;
        while !level.is_empty() && depth <= if related { RELATION_MAX_DEPTH } else { 0 } {
            let mut next = Vec::new();
            for id in level {
                if collections.contains_key(&id) {
                    continue;
                }
                let Some(definition) = database.find_collection(&id).await? else { continue };
                next.extend(relationships(&definition)?.into_iter().map(|(_, related)| related));
                collections.insert(id, definition);
            }
            level = next;
            depth += 1;
        }

        for definition in collections.values() {
            if !encrypted_attributes(definition)?.is_empty() {
                let rows = EncryptedRows { database: database.clone(), collection: id.to_owned(), collections };
                return Ok(Some(rows));
            }
        }
        Ok(None)
    }

    /// `isCacheable()`: whether the rows can be decrypted after they were read. Another filter on
    /// an encrypted attribute would have decoded the stored value. PHP refuses to group by or
    /// aggregate an encrypted attribute; here such a list is read and not cached.
    pub fn is_cacheable(&self, parsed: &ParsedQuery) -> Result<bool> {
        for collection in self.collections.values() {
            for attribute in encrypted_attributes(collection)? {
                if attribute.filters != [FILTER] {
                    return Ok(false);
                }
                let grouped = parsed
                    .group_by
                    .iter()
                    .any(|by| matches!(by, utopia_query::Value::Str(by) if by.as_bytes() == attribute.key.as_bytes()));
                if grouped || parsed.aggregations.iter().any(|query| query.attribute() == attribute.key) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// `getSchema()`: a hash of each collection's attributes, which are encrypted and where rows nest,
    /// so rows read under another schema of any of the collections are never served by this one.
    pub fn schema(&self) -> Result<String> {
        let text = |text: &str| Value::from(text);
        let mut schema = Array::new();
        for (id, collection) in &self.collections {
            let keys = encrypted_attributes(collection)?.into_iter().map(|a| text(&a.key)).collect();
            let related = relationships(collection)?
                .into_iter()
                .map(|(key, related)| Value::Array(Array::from_list(vec![text(&key), text(&related)])))
                .collect();
            let attributes = collection.attributes()?.iter().map(|a| text(&a.key)).collect();
            let entry = [keys, related, attributes].map(|list| Value::Array(Array::from_list(list))).to_vec();
            schema.set(ArrayKey::from(id.as_str()), Value::Array(Array::from_list(entry)));
        }
        Ok(md5(&json(&Value::Array(schema))))
    }

    /// `find()`: the rows `find` reads, their encrypted values as stored.
    pub async fn find<F: Future>(&self, find: F) -> F::Output {
        self.database.skip_filters(Some(&[FILTER]), find).await
    }

    /// `decrypt()`: rows of [`EncryptedRows::find`], or their copies from the cache, decrypted.
    pub async fn decrypt(&self, rows: Vec<Document>) -> Result<Vec<Document>> {
        let mut decrypted = Vec::with_capacity(rows.len());
        for row in rows {
            decrypted.push(self.decrypt_row(&self.collection, row).await?);
        }
        Ok(decrypted)
    }

    fn decrypt_row<'a>(&'a self, id: &'a str, mut row: Document) -> BoxFuture<'a, Result<Document>> {
        Box::pin(async move {
            let collection = self.collections.get(id).ok_or_else(|| {
                let message = format!("The schema of '{id}' was not read, so its rows cannot be decrypted.");
                Error::new(Kind::Runtime, message)
            })?;

            // Only the encrypted values the row has: `decode()` would add the attributes a select left
            // out and move others.
            let mut keys = Vec::new();
            let mut values = Document::default();
            for key in ["$id", "$sequence", "$tenant"] {
                if let Some(value) = row.get(key) {
                    values.put(key, value.clone());
                }
            }
            for attribute in encrypted_attributes(collection)? {
                if let Some(value) = row.get(&attribute.key).filter(|value| !matches!(value, Value::Null)) {
                    values.put(attribute.key.as_str(), value.clone());
                    keys.push(attribute.key.clone());
                }
            }
            if !keys.is_empty() {
                values = self.database.decode(collection, values, &keys).await?;
            }
            for key in &keys {
                row.put(key.as_str(), values.get(key).cloned().unwrap_or(Value::Null));
            }

            for (key, related) in relationships(collection)? {
                let Some(value) = row.get_mut(&key) else { continue };
                match std::mem::replace(value, Value::Null) {
                    Value::Array(nested) => {
                        let nested: Vec<(ArrayKey, Value)> = nested.into_iter().collect();
                        let mut rows = Array::with_capacity(nested.len());
                        for (key, nested) in nested {
                            rows.set(key, self.decrypt_nested(&related, nested).await?);
                        }
                        row.put(key.as_str(), Value::Array(rows));
                    }
                    nested => {
                        let nested = self.decrypt_nested(&related, nested).await?;
                        row.put(key.as_str(), nested);
                    }
                }
            }
            Ok(row)
        })
    }

    async fn decrypt_nested(&self, id: &str, value: Value) -> Result<Value> {
        match value {
            Value::Ext(Ext::Document(row)) => Ok(Value::from(self.decrypt_row(id, *row).await?)),
            value => Ok(value),
        }
    }
}

fn encrypted_attributes(collection: &Collection) -> Result<Vec<&Attribute>> {
    Ok(collection.attributes()?.iter().filter(|a| a.filters.iter().any(|filter| filter == FILTER)).collect())
}

/// Each relationship's key and the ID of the collection it relates to.
fn relationships(collection: &Collection) -> Result<Vec<(String, String)>> {
    let relationships = collection.attributes()?.iter().filter_map(|attribute| {
        let related = &attribute.relationship.as_ref()?.related_collection;
        Some((attribute.key.clone(), related.clone()))
    });
    Ok(relationships.collect())
}
