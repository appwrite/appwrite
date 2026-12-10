//! Indexes.
//!
//! PHP: `Trait\Indexes`.

use std::collections::{HashMap, HashSet};

use utopia_query::OrderDirection;
use utopia_query::schema::{ColumnType, IndexType};

use super::Database;
use super::attributes::write_indexes;
use super::retry::Rollback;
use crate::adapter;
use crate::attribute::Attribute;
use crate::capability::Capability;
use crate::collection::Collection;
use crate::error::{Error, Kind, Result};
use crate::event::{Domain, Event};
use crate::index::Index;
use crate::schema;
use crate::storage;
use crate::value::Value;

impl Database {
    /// Adds an index to a collection (`createIndex()`): returns it as
    /// stored (fitted to its attributes).
    ///
    /// Fails ([`crate::Kind::NotFound`]) for a missing collection,
    /// ([`crate::Kind::Database`]) for an index on no attribute,
    /// ([`crate::Kind::Duplicate`]) for an existing key,
    /// ([`crate::Kind::Limit`]) past the index limit,
    /// ([`crate::Kind::Index`]) for an invalid index,
    /// ([`crate::Kind::Unique`]) when the stored documents violate a unique
    /// index, and ([`crate::Kind::Refused`]) when the adapter does not
    /// create it.
    pub async fn create_index(&self, collection: &str, index: Index) -> Result<Index> {
        if let Some(parts) = self.mirror_parts() {
            return Box::pin(parts.create_index(collection, index)).await;
        }
        let mut stored = self.store_indexes(collection, vec![index]).await?;
        Ok(stored.remove(0))
    }

    /// Adds indexes to a collection at once (`createIndexes()`): every one
    /// is validated before any is created, and the metadata is written once;
    /// when the engine fails part way, the indexes this call created are
    /// dropped again. Returns them as stored.
    ///
    /// Fails as [`Database::create_index`] does.
    pub async fn create_indexes(&self, collection: &str, indexes: Vec<Index>) -> Result<Vec<Index>> {
        if let Some(parts) = self.mirror_parts() {
            return Box::pin(parts.create_indexes(collection, indexes)).await;
        }
        if indexes.is_empty() {
            return Ok(Vec::new());
        }

        let stored = self.store_indexes(collection, indexes).await?;

        self.trigger(Event::IndexesCreate, || Domain::IndexBatchCreated {
            collection: collection.to_owned(),
            indexes: stored.clone(),
        })
        .await?;

        Ok(stored)
    }

    /// Renames an index (`renameIndex()`).
    ///
    /// Fails ([`crate::Kind::NotFound`]) for a missing index,
    /// ([`crate::Kind::Duplicate`]) when `new` is taken,
    /// ([`crate::Kind::Database`]) when the adapter fails, and
    /// ([`crate::Kind::Refused`]) when it does not rename the index.
    pub async fn rename_index(&self, collection: &str, old: &str, new: &str) -> Result<()> {
        if let Some(parts) = self.mirror_parts() {
            return crate::mirror::in_order!(&*parts, "renameIndex", |db| db.rename_index(collection, old, new));
        }
        let mut definition = self.silent(self.get_collection(collection)).await?;
        let id = definition.id().to_owned();
        let mut indexes = definition.indexes()?.to_vec();

        let Some(position) = index_position(&indexes, old) else {
            return Err(Error::not_found("Index not found"));
        };

        if index_position(&indexes, new).is_some() {
            return Err(Error::duplicate("Index name already used"));
        }

        let renamed = indexes[position].with_key(new);
        indexes[position] = renamed.clone();
        write_indexes(&mut definition, &indexes)?;

        let adapter = &self.inner.adapter;
        let renamed_in_schema = match adapter.rename_index(&id, old, new).await {
            Ok(r) => r,
            Err(error) => {
                self.complete_prior_index_rename(&id, old, new, error).await?;
                true
            }
        };

        if !renamed_in_schema {
            return Err(Error::refused(format!("Failed to rename index '{old}' to '{new}'")));
        }

        self.update_metadata(
            &definition,
            Rollback::Throwing(Box::pin(async { adapter.rename_index(&id, new, old).await.map(|_| ()) })),
            true,
            &format!("index rename '{old}' to '{new}'"),
        )
        .await?;

        self.purge_committed_collection(&id).await?;

        self.trigger(Event::IndexRename, || Domain::IndexRenamed {
            collection: id.clone(),
            old: old.to_owned(),
            index: renamed.clone(),
        })
        .await?;

        Ok(())
    }

    /// Removes an index (`deleteIndex()`).
    ///
    /// Fails ([`crate::Kind::NotFound`]) for a missing index, and
    /// ([`crate::Kind::Refused`]) when the adapter does not drop it.
    pub async fn delete_index(&self, collection: &str, key: &str) -> Result<()> {
        if let Some(parts) = self.mirror_parts() {
            return Box::pin(parts.delete_index(collection, key)).await;
        }
        let mut definition = self.silent(self.get_collection(collection)).await?;
        let id = definition.id().to_owned();
        let mut indexes = definition.indexes()?.to_vec();

        let Some(position) = index_position(&indexes, key) else {
            return Err(Error::not_found("Index not found"));
        };

        let deleted = indexes[position].clone();

        let deleted_in_schema = self.delete_index_from_schema(&id, key).await?;

        indexes.remove(position);
        write_indexes(&mut definition, &indexes)?;

        let attribute_types = index_attribute_types(&deleted, definition.attributes()?);
        let adapter = &self.inner.adapter;

        self.update_metadata(
            &definition,
            Rollback::Silent(Box::pin(async {
                adapter.create_index(&id, &deleted, &attribute_types, &[]).await.map(|_| ())
            })),
            deleted_in_schema,
            &format!("index deletion '{key}'"),
        )
        .await?;

        self.purge_committed_collection(&id).await?;

        self.trigger(Event::IndexDelete, || Domain::IndexDeleted { collection: id.clone(), index: deleted.clone() })
            .await?;

        Ok(())
    }

    /// Validates, creates and stores indexes (`storeIndexes()`).
    async fn store_indexes(&self, collection: &str, indexes: Vec<Index>) -> Result<Vec<Index>> {
        let mut definition = self.silent(self.get_collection(collection)).await?;
        let id = definition.id().to_owned();
        let attributes = definition.attributes()?.to_vec();
        let existing = definition.indexes()?.to_vec();

        let prepared = self.prepare_indexes(&definition, &attributes, &existing, &indexes)?;

        let mut created: Vec<String> = Vec::new();
        for index in &prepared {
            match self.create_index_in_schema(&id, index, &attributes, true).await {
                Ok(true) => created.push(index.key.clone()),
                Ok(false) => {}
                Err(error) => {
                    if let Err(cleanup) = self.cleanup_indexes(&id, &created, 3).await {
                        super::console_error(format!(
                            "Failed to roll back indexes created before the failure: {}",
                            cleanup.message()
                        ));
                    }
                    return Err(error);
                }
            }
        }

        let all: Vec<Index> = existing.iter().chain(prepared.iter()).cloned().collect();
        write_indexes(&mut definition, &all)?;

        let keys = prepared.iter().map(|i| i.key.as_str()).collect::<Vec<_>>().join("', '");

        self.update_metadata(
            &definition,
            Rollback::Throwing(Box::pin(self.cleanup_indexes(&id, &created, 3))),
            !created.is_empty(),
            &format!("index creation '{keys}'"),
        )
        .await?;

        self.purge_committed_collection(&id).await?;

        let listeners = self.listens(Event::IndexCreate);
        if !listeners.is_empty() {
            for index in &prepared {
                self.dispatch(&Domain::IndexCreated { collection: id.clone(), index: index.clone() }, &listeners)
                    .await?;
            }
        }

        Ok(prepared)
    }

    /// Fits each index to its attributes and validates it against the
    /// stored indexes and the ones before it (`prepareIndexes()`).
    fn prepare_indexes(
        &self,
        definition: &Collection,
        attributes: &[Attribute],
        existing: &[Index],
        indexes: &[Index],
    ) -> Result<Vec<Index>> {
        let mut keys: Vec<String> = existing.iter().map(|i| i.key.to_ascii_lowercase()).collect();

        for index in indexes {
            if index.attributes.is_empty() {
                return Err(Error::database("Missing attributes"));
            }
            let key = index.key.to_ascii_lowercase();
            if keys.contains(&key) {
                return Err(Error::duplicate("Index already exists"));
            }
            keys.push(key);
        }

        let adapter = &self.inner.adapter;
        if adapter.count_of_indexes(definition)? + indexes.len() as i64 > adapter.limits().indexes {
            return Err(Error::limit("Index limit reached. Cannot create new index."));
        }

        let mut prepared: Vec<Index> = Vec::with_capacity(indexes.len());
        for index in indexes {
            let index = self.fit_index_to_attributes(index, attributes)?;

            if self.is_validating() {
                let beside: Vec<Index> = existing.iter().chain(prepared.iter()).cloned().collect();
                let validator = self.index_validator(attributes.to_vec(), beside);
                if !validator.check(&index)? {
                    return Err(Error::index(validator.description()));
                }
            }

            prepared.push(index);
        }

        Ok(prepared)
    }

    /// Creates an index in the schema (`createIndexInSchema()`): whether
    /// this call created it, `false` when the schema already held it. With
    /// `adopt`, an index the schema already holds under the key is adopted
    /// rather than refused.
    ///
    /// Fails ([`crate::Kind::Unique`]) when the stored documents violate a
    /// unique index, ([`crate::Kind::Duplicate`]) without `adopt` when the
    /// schema holds the key, and ([`crate::Kind::Refused`]) when the adapter
    /// does not create it.
    async fn create_index_in_schema(
        &self,
        collection: &str,
        index: &Index,
        attributes: &[Attribute],
        adopt: bool,
    ) -> Result<bool> {
        if adopt && self.reconcile_schema_only_index(collection, index).await? {
            return Ok(false);
        }

        match self.inner.adapter.create_index(collection, index, &index_attribute_types(index, attributes), &[]).await {
            Ok(true) => Ok(true),
            Ok(false) => Err(Error::refused("Failed to create index")),
            Err(error) if error.is_a(Kind::Unique) => Err(error),
            // The metadata holds no index under this key, so the schema's
            // copy is an orphan of a partial failure: it is kept and the
            // metadata written for it.
            Err(error) if adopt && error.is_a(Kind::Duplicate) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Drops an index from the schema (`deleteIndexFromSchema()`): whether
    /// this call dropped it, `false` when the schema no longer held it.
    ///
    /// Fails ([`crate::Kind::Refused`]) when the adapter does not drop it.
    pub(super) async fn delete_index_from_schema(&self, collection: &str, key: &str) -> Result<bool> {
        match self.inner.adapter.delete_index(collection, key).await {
            Ok(true) => Ok(true),
            Ok(false) => Err(Error::refused("Failed to delete index")),
            // Already absent from the schema; the metadata is still removed.
            Err(error) if error.is_a(Kind::NotFound) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Takes the `removals` (attribute keys by collection) out of the
    /// indexes over them (`shrinkIndexes()`): a unique index losing an
    /// attribute is dropped, as is an index left on none or identical to
    /// another; the rest shrink in place, keeping the lengths and orders of
    /// the attributes left. The indexes of the collection `deleting` are
    /// dropped and none rebuilt; those under a key in `keep` stay as they
    /// are. With `store`, each changed index list is written here, for a
    /// caller whose adapter reads it before it writes its definition. With
    /// `retained`, the removed columns stay in the engine, so an index
    /// another tenant's definition lists in a shared table is left there.
    ///
    /// Returns the index list of each collection and what to restore; a
    /// failure restores what this call changed first.
    ///
    /// Fails as the engine does, and ([`crate::Kind::Database`]) when the
    /// indexes a failure left changed cannot be restored.
    pub(super) async fn shrink_indexes(
        &self,
        removals: &[(String, Vec<String>)],
        deleting: Option<&str>,
        keep: &[String],
        store: bool,
        retained: bool,
    ) -> Result<Shrink> {
        let mut shrink = Shrink { shrunk: Vec::new(), changed: Vec::new(), store, retained };
        for (collection, keys) in removals {
            if let Err(error) = self.shrink_collection(&mut shrink, collection, keys, deleting, keep).await {
                self.restore_indexes(shrink, Some(&error)).await?;
                return Err(error);
            }
        }
        Ok(shrink)
    }

    /// Shrinks the indexes of one collection into `shrink`.
    async fn shrink_collection(
        &self,
        shrink: &mut Shrink,
        collection: &str,
        keys: &[String],
        deleting: Option<&str>,
        keep: &[String],
    ) -> Result<()> {
        let definition = self.silent(self.get_collection(collection)).await?;
        let id = definition.id().to_owned();
        let original = definition.indexes()?.to_vec();
        let shrunk = self.without_attributes(&definition, &original, keys, deleting == Some(id.as_str()), keep)?;
        if shrunk != original {
            let mut change = Change { collection: id.clone(), original: original.clone(), applied: original };
            let applied =
                self.apply_indexes(&id, &mut change.applied, &shrunk, false, shrink.store, shrink.retained).await;
            shrink.changed.push(change);
            applied?;
        }
        shrink.shrunk.push((id, shrunk));
        Ok(())
    }

    /// Puts back the indexes a shrink changed, the last changed collection
    /// first (the step `shrinkIndexes()` returns).
    ///
    /// Fails ([`crate::Kind::Database`]) with `Failed to restore the indexes
    /// of '<collections>' (rollback incomplete): <first failure>`, followed
    /// by ` | Cause: <cause>` when the restore follows a `cause`, which it
    /// then chains (the first failure otherwise).
    pub(super) async fn restore_indexes(&self, shrink: Shrink, cause: Option<&Error>) -> Result<()> {
        let Shrink { changed, store, retained, .. } = shrink;
        let mut failed: Vec<String> = Vec::new();
        let mut failure: Option<Error> = None;
        for mut change in changed.into_iter().rev() {
            let restored = self
                .apply_indexes(&change.collection, &mut change.applied, &change.original, true, store, retained)
                .await;
            if let Err(error) = restored {
                failed.push(change.collection);
                failure.get_or_insert(error);
            }
        }

        let Some(failure) = failure else {
            return Ok(());
        };
        let mut message = format!(
            "Failed to restore the indexes of '{}' (rollback incomplete): {}",
            failed.join("', '"),
            failure.message()
        );
        if let Some(cause) = cause {
            message.push_str(&format!(" | Cause: {}", cause.message()));
        }
        Err(Error::database(message).with_previous(cause.cloned().unwrap_or(failure)))
    }

    /// The indexes without the attributes under `keys`
    /// (`withoutAttributes()`): those left unchanged as they are.
    ///
    /// Fails ([`crate::Kind::Index`]) as [`Index::with_lengths`] and
    /// [`Index::with_orders`] do.
    fn without_attributes(
        &self,
        definition: &Collection,
        indexes: &[Index],
        keys: &[String],
        deleted: bool,
        keep: &[String],
    ) -> Result<Vec<Index>> {
        let removed: HashSet<String> = keys.iter().map(|key| key.to_ascii_lowercase()).collect();
        let attributes = definition.attributes()?;
        let declared: HashMap<String, ColumnType> =
            attributes.iter().map(|attribute| (attribute.key.to_ascii_lowercase(), attribute.kind)).collect();
        let compares_lengths = self.inner.adapter.supports(Capability::IndexIdentical);

        let mut shrunk: Vec<Option<Index>> = indexes.iter().cloned().map(Some).collect();
        for (position, index) in indexes.iter().enumerate() {
            let kept: Vec<usize> = (0..index.attributes.len())
                .filter(|&at| !is_removed(&index.attributes[at].to_ascii_lowercase(), &removed, &declared))
                .collect();
            if kept.len() == index.attributes.len() || keep.contains(&index.key) {
                continue;
            }

            let rebuilt = if deleted || kept.is_empty() || index.kind == IndexType::Unique {
                None
            } else {
                let lengths = kept.iter().filter_map(|&at| index.lengths.get(at).copied()).collect();
                let orders = kept.iter().filter_map(|&at| index.orders.get(at).copied()).collect();
                let narrowed = Index {
                    attributes: kept.iter().map(|&at| index.attributes[at].clone()).collect(),
                    ..index.clone()
                }
                .with_lengths(lengths)?
                .with_orders(orders)?;
                Some(self.fit_index_to_attributes(&narrowed, attributes)?)
            };

            shrunk[position] =
                rebuilt.filter(|rebuilt| !has_identical_index(shrunk.iter().flatten(), rebuilt, compares_lengths));
        }

        Ok(shrunk.into_iter().flatten().collect())
    }

    /// Brings the engine from `indexes` to `target` (`applyIndexes()`):
    /// every index is dropped before any is created, so a dropped index
    /// never takes an engine object its replacement shares. With
    /// `retained`, the engine object of a key another tenant's definition
    /// lists serves that tenant too, so it is neither dropped nor replaced.
    /// `indexes` is kept current with each change; with `store`, `target`
    /// is written as the collection's index list.
    ///
    /// Fails as [`Database::create_index`] and [`Database::delete_index`]
    /// do in the schema.
    async fn apply_indexes(
        &self,
        collection: &str,
        indexes: &mut Vec<Index>,
        target: &[Index],
        adopt: bool,
        store: bool,
        retained: bool,
    ) -> Result<()> {
        let mut definition = self.silent(self.get_collection(collection)).await?;
        let shared = if retained {
            self.inner.adapter.shared_indexes(collection, &definition.tenant().unwrap_or(Value::Null)).await?
        } else {
            Vec::new()
        };

        let mut position = 0;
        while position < indexes.len() {
            if target.contains(&indexes[position]) {
                position += 1;
                continue;
            }
            if !shared.contains(&indexes[position].key.to_ascii_lowercase()) {
                self.delete_index_from_schema(collection, &indexes[position].key).await?;
            }
            indexes.remove(position);
        }

        let attributes = definition.attributes()?.to_vec();
        for index in target {
            if indexes.contains(index) {
                continue;
            }
            if !shared.contains(&index.key.to_ascii_lowercase()) {
                self.create_index_in_schema(collection, index, &attributes, adopt).await?;
            }
            indexes.push(index.clone());
        }

        if store {
            write_indexes(&mut definition, target)?;
            self.update_metadata(&definition, Rollback::None, false, &format!("index list of '{collection}'")).await?;
            self.purge_committed_collection(collection).await?;
        }

        Ok(())
    }

    /// A failed rename may follow a prior partial failure whose rename
    /// reached the schema while its metadata update and rollback failed:
    /// renaming back and forth again proves the schema holds the index
    /// under the new name and completes the rename
    /// (`completePriorIndexRename()`).
    ///
    /// Fails with `error` when the round trip fails after a
    /// [`crate::Kind::Duplicate`] or [`crate::Kind::NotFound`], and
    /// ([`crate::Kind::Database`]) wrapping it otherwise.
    async fn complete_prior_index_rename(&self, collection: &str, old: &str, new: &str, error: Error) -> Result<()> {
        let adapter = &self.inner.adapter;
        let completed = matches!(adapter.rename_index(collection, new, old).await, Ok(true))
            && matches!(adapter.rename_index(collection, old, new).await, Ok(true));

        if completed {
            return Ok(());
        }

        if error.is_a(Kind::Duplicate) || error.is_a(Kind::NotFound) {
            return Err(error);
        }

        Err(Error::database(format!("Failed to rename index '{old}' to '{new}': {}", error.message()))
            .with_previous(error))
    }

    /// An index in the schema but not in this collection's metadata is
    /// reused when its definition matches the request, and dropped to be
    /// recreated otherwise; under shared tables it serves another tenant's
    /// collection, so a mismatch is refused instead
    /// (`reconcileSchemaOnlyIndex()`). Whether the index is reused.
    ///
    /// Fails ([`crate::Kind::Duplicate`]) for a shared index of another
    /// definition.
    async fn reconcile_schema_only_index(&self, collection: &str, index: &Index) -> Result<bool> {
        let adapter = &self.inner.adapter;
        if !adapter.supports(Capability::SchemaIntrospection) || (self.shared_tables() && self.is_migrating()) {
            return Ok(false);
        }

        let id = adapter::filter(&index.key).to_ascii_lowercase();
        if adapter
            .limits()
            .internal_index_keys
            .iter()
            .any(|internal| adapter::filter(internal).to_ascii_lowercase() == id)
        {
            return Ok(false);
        }

        for schema_index in self.schema_indexes(collection).await? {
            if schema_index.name.to_ascii_lowercase() != id {
                continue;
            }

            if self.schema_index_matches(&schema_index, index) {
                return Ok(true);
            }

            if self.shared_tables() {
                return Err(Error::duplicate("Index exists in the shared table with another definition"));
            }

            match adapter.delete_index(collection, &index.key).await {
                Ok(_) => {}
                // Already absent from the schema.
                Err(error) if error.is_a(Kind::NotFound) => {}
                Err(error) => return Err(error),
            }

            return Ok(false);
        }

        Ok(false)
    }

    /// Whether the schema's index is the requested one
    /// (`schemaIndexMatches()`): the same columns (past the tenant under
    /// shared tables), lengths and type.
    pub(crate) fn schema_index_matches(&self, schema_index: &schema::Index, index: &Index) -> bool {
        let mut columns: Vec<String> = schema_index.columns.iter().map(|c| c.to_ascii_lowercase()).collect();
        let mut lengths = schema_index.lengths.clone();

        if self.shared_tables() && columns.first().map(String::as_str) == Some(storage::TENANT) {
            columns.remove(0);
            if !lengths.is_empty() {
                lengths.remove(0);
            }
        }

        if columns.len() != index.attributes.len() {
            return false;
        }

        let adapter = &self.inner.adapter;
        for (position, attribute) in index.attributes.iter().enumerate() {
            if columns[position].is_empty() {
                continue;
            }
            if columns[position] != adapter::filter(storage::column(attribute)).to_ascii_lowercase() {
                return false;
            }
            if let Some(length) = lengths.get(position).copied().flatten()
                && length != index.lengths.get(position).copied().flatten().unwrap_or(0)
            {
                return false;
            }
        }

        schema_index.kind == adapter.schema_index_type(index.kind)
    }

    /// Drops indexes created in the adapter whose metadata could not be
    /// stored (`cleanupIndexes()`): every one, then the first failure.
    pub(crate) async fn cleanup_indexes(&self, collection: &str, keys: &[String], attempts: u32) -> Result<()> {
        let mut failure = None;
        for key in keys {
            let result = self
                .cleanup(
                    || async { self.inner.adapter.delete_index(collection, key).await.map(|_| ()) },
                    "index",
                    key,
                    attempts,
                )
                .await;
            if let Err(error) = result {
                failure.get_or_insert(error);
            }
        }
        failure.map_or(Ok(()), Err)
    }
}

/// The index lists a shrink left by collection, and the collections it
/// changed, to restore on a later failure (what `shrinkIndexes()` returns).
pub(super) struct Shrink {
    shrunk: Vec<(String, Vec<Index>)>,
    changed: Vec<Change>,
    store: bool,
    retained: bool,
}

impl Shrink {
    /// The index list the shrink left the collection `id` (none for a
    /// collection it was not given).
    pub(super) fn of(&self, id: &str) -> &[Index] {
        self.shrunk.iter().find(|(collection, _)| collection == id).map_or(&[], |(_, indexes)| indexes)
    }
}

/// The indexes of a collection a shrink changed: the list it started from,
/// and the one the engine holds.
struct Change {
    collection: String,
    original: Vec<Index>,
    applied: Vec<Index>,
}

/// Whether the indexed attribute (lowercased) is one `removed` takes away
/// (`isRemoved()`): a path into a declared object attribute goes with it,
/// a declared attribute named like a path stays.
fn is_removed(indexed: &str, removed: &HashSet<String>, declared: &HashMap<String, ColumnType>) -> bool {
    if removed.contains(indexed) {
        return true;
    }
    if declared.contains_key(indexed) {
        return false;
    }
    match indexed.split_once('.') {
        Some((base, _)) => declared.get(base) == Some(&ColumnType::Object) && removed.contains(base),
        None => false,
    }
}

/// Whether another index among `indexes` has the type, attributes and
/// orders of `index` (a missing order is ascending), and its prefix lengths
/// where the engine tells them apart (a length of 0 is none)
/// (`hasIdenticalIndex()`).
fn has_identical_index<'a>(
    indexes: impl IntoIterator<Item = &'a Index>,
    index: &Index,
    compares_lengths: bool,
) -> bool {
    let orders = |index: &Index| -> Vec<OrderDirection> {
        (0..index.attributes.len())
            .map(|at| index.orders.get(at).copied().flatten().unwrap_or(OrderDirection::Asc))
            .collect()
    };
    let prefixes = |index: &Index| -> Vec<Option<i64>> {
        if !compares_lengths {
            return Vec::new();
        }
        (0..index.attributes.len())
            .map(|at| index.lengths.get(at).copied().flatten().filter(|length| *length != 0))
            .collect()
    };

    indexes.into_iter().any(|other| {
        other.key != index.key
            && other.kind == index.kind
            && other.attributes == index.attributes
            && orders(other) == orders(index)
            && prefixes(other) == prefixes(index)
    })
}

/// The position of the index stored under `key` (`indexPosition()`).
pub(crate) fn index_position(indexes: &[Index], key: &str) -> Option<usize> {
    indexes.iter().position(|i| i.key == key)
}

/// Index attributes by the type of the attribute they index; a dotted path
/// into an object attribute takes the object attribute's type
/// (`indexAttributeTypes()`).
pub(crate) fn index_attribute_types(index: &Index, attributes: &[Attribute]) -> Vec<(String, ColumnType)> {
    let mut types: Vec<(String, ColumnType)> = Vec::new();
    for indexed in &index.attributes {
        let base = indexed.split('.').next().unwrap_or("");
        if let Some(attribute) = attributes.iter().find(|a| a.key == base) {
            match types.iter_mut().find(|(k, _)| k == indexed) {
                Some(entry) => entry.1 = attribute.kind,
                None => types.push((indexed.clone(), attribute.kind)),
            }
        }
    }
    types
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use utopia_query::OrderDirection;
    use utopia_query::schema::ColumnType;

    use super::{has_identical_index, is_removed};
    use crate::index::Index;

    fn key(name: &str, attributes: &[&str], lengths: Vec<Option<i64>>) -> Index {
        Index::key(name, attributes.iter().copied(), lengths, Vec::new()).unwrap()
    }

    #[test]
    fn a_prefix_length_tells_indexes_apart_only_where_the_engine_does() {
        let prefix = key("prefix", &["b"], vec![Some(8)]);
        let full = key("full", &["b"], Vec::new());
        assert!(!has_identical_index([&prefix], &full, true));
        assert!(has_identical_index([&prefix], &full, false));
        assert!(has_identical_index([&key("zero", &["b"], vec![Some(0)])], &full, true), "a length of 0 is none");
        assert!(has_identical_index([&key("same", &["b"], vec![Some(8)])], &prefix, true));
    }

    #[test]
    fn an_index_is_never_identical_to_itself_nor_to_another_type_or_order() {
        let pair = key("pair", &["a", "b"], Vec::new());
        assert!(!has_identical_index([&pair], &pair, true));
        let unique = Index::unique("unique", ["a", "b"], Vec::new(), Vec::new()).unwrap();
        assert!(!has_identical_index([&unique], &pair, true));
        let descending =
            Index::key("descending", ["a", "b"], Vec::new(), vec![None, Some(OrderDirection::Desc)]).unwrap();
        assert!(!has_identical_index([&descending], &pair, true));
        let ascending = Index::key("ascending", ["a", "b"], Vec::new(), vec![Some(OrderDirection::Asc), None]).unwrap();
        assert!(has_identical_index([&ascending], &pair, true), "a missing order is ascending");
    }

    #[test]
    fn a_path_goes_with_the_object_it_is_under_and_a_declared_dotted_key_stays() {
        let removed: HashSet<String> = ["profile".to_owned()].into();
        let declared: HashMap<String, ColumnType> =
            [("profile".to_owned(), ColumnType::Object), ("profile.name".to_owned(), ColumnType::String)].into();
        assert!(is_removed("profile", &removed, &declared));
        assert!(is_removed("profile.city", &removed, &declared));
        assert!(!is_removed("profile.name", &removed, &declared));
        assert!(!is_removed("name", &removed, &declared));
        let strings: HashMap<String, ColumnType> = [("profile".to_owned(), ColumnType::String)].into();
        assert!(!is_removed("profile.city", &removed, &strings), "only an object attribute has paths under it");
    }
}
