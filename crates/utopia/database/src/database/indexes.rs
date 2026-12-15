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
    /// this call created it, `false` when the schema already held it. Only
    /// when `adopt` is an index the schema already holds kept as this one.
    ///
    /// Fails ([`crate::Kind::Unique`]) when the stored documents violate a
    /// unique index, ([`crate::Kind::Duplicate`]) when the schema holds the
    /// key and `adopt` is not set, and ([`crate::Kind::Refused`]) when the
    /// adapter does not create it.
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
            Err(error) if error.is_a(Kind::Duplicate) && adopt => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Takes the attributes `removals` names out of the indexes of each of
    /// its collections, by collection, and applies the result to the engine
    /// (`shrinkIndexes()`); see [`Database::without_attributes`] and
    /// [`Database::apply_indexes`]. Returns each collection's index list
    /// and what [`Database::restore_indexes`] puts back.
    ///
    /// Fails as the step that failed does, after restoring what it changed,
    /// and ([`crate::Kind::Database`]) when that restore fails too.
    pub(crate) async fn shrink_indexes(
        &self,
        removals: &[(String, Vec<String>)],
        shrink: Shrink<'_>,
    ) -> Result<Shrunk> {
        let mut shrunk = Shrunk { store: shrink.store, retained: shrink.retained, ..Shrunk::default() };
        if let Err(error) = self.shrink_each(removals, shrink, &mut shrunk).await {
            self.restore_indexes(&shrunk, Some(&error)).await?;
            return Err(error);
        }
        Ok(shrunk)
    }

    async fn shrink_each(
        &self,
        removals: &[(String, Vec<String>)],
        shrink: Shrink<'_>,
        shrunk: &mut Shrunk,
    ) -> Result<()> {
        let apply = Apply { adopt: false, store: shrink.store, retained: shrink.retained };
        for (collection, keys) in removals {
            let definition = self.silent(self.get_collection(collection)).await?;
            let id = definition.id().to_owned();
            let original = definition.indexes()?.to_vec();
            let indexes = self.without_attributes(
                &definition,
                &original,
                keys,
                shrink.deleting == Some(id.as_str()),
                shrink.keep,
            )?;
            shrunk.indexes.insert(id.clone(), indexes.clone());
            if indexes == original {
                continue;
            }
            shrunk.changed.push(Changed { collection: id.clone(), original: original.clone(), applied: original });
            if let Some(changed) = shrunk.changed.last_mut() {
                self.apply_indexes(&id, &mut changed.applied, &indexes, apply).await?;
            }
        }
        Ok(())
    }

    /// Puts back the indexes [`Database::shrink_indexes`] changed, the last
    /// collection first, as the engine held them before
    /// (`shrinkIndexes()`'s restore step).
    ///
    /// Fails ([`crate::Kind::Database`]) with `Failed to restore the indexes
    /// of '<collection>', ... (rollback incomplete): <message>`, followed by
    /// ` | Cause: <message>` of `cause` when there is one, with `cause` (or
    /// else the first failure) as its previous error.
    pub(crate) async fn restore_indexes(&self, shrunk: &Shrunk, cause: Option<&Error>) -> Result<()> {
        let apply = Apply { adopt: true, store: shrunk.store, retained: shrunk.retained };
        let mut failed: Vec<&str> = Vec::new();
        let mut failure: Option<Error> = None;
        for changed in shrunk.changed.iter().rev() {
            let mut applied = changed.applied.clone();
            if let Err(error) = self.apply_indexes(&changed.collection, &mut applied, &changed.original, apply).await {
                failed.push(&changed.collection);
                failure.get_or_insert(error);
            }
        }

        let Some(failure) = failure else {
            return Ok(());
        };

        let cause_message = cause.map(|cause| format!(" | Cause: {}", cause.message())).unwrap_or_default();
        Err(Error::database(format!(
            "Failed to restore the indexes of '{}' (rollback incomplete): {}{cause_message}",
            failed.join("', '"),
            failure.message()
        ))
        .with_previous(cause.cloned().unwrap_or(failure)))
    }

    /// `indexes` without the attributes `keys` names, or a path under one of
    /// them that is a declared object attribute, whatever their case
    /// (`withoutAttributes()`). An index that is unique, left on no
    /// attribute, or of the collection being `deleted` is dropped; any other
    /// keeps the lengths and orders of the rest, fitted to the attributes,
    /// and is dropped when it is then identical to another. An index whose
    /// key `keep` lists stays as it is.
    ///
    /// Fails ([`crate::Kind::Index`]) as [`Index::with_orders`] does.
    pub(crate) fn without_attributes(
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
                let narrowed = index
                    .with_attributes(kept.iter().map(|&at| index.attributes[at].clone()))
                    .with_lengths(at_positions(&index.lengths, &kept))?
                    .with_orders(at_positions(&index.orders, &kept))?;
                Some(self.fit_index_to_attributes(&narrowed, attributes)?)
            };

            shrunk[position] =
                rebuilt.filter(|rebuilt| !has_identical_index(shrunk.iter().flatten(), rebuilt, compares_lengths));
        }

        Ok(shrunk.into_iter().flatten().collect())
    }

    /// Turns the indexes the engine holds, `indexes`, into `target`,
    /// keeping `indexes` current with each change: every index is dropped
    /// before any is created, so a dropped index never takes an engine
    /// object its replacement shares (`applyIndexes()`). When `retained`,
    /// the columns stay in the engine, so the engine index of a key another
    /// tenant's definition lists serves that tenant too, and is neither
    /// dropped nor replaced. When `store`, `target` is written as the
    /// collection's index list.
    ///
    /// Fails as [`Database::delete_index_from_schema`],
    /// [`Database::create_index_in_schema`] and the metadata write do.
    pub(crate) async fn apply_indexes(
        &self,
        collection: &str,
        indexes: &mut Vec<Index>,
        target: &[Index],
        apply: Apply,
    ) -> Result<()> {
        let mut definition = self.silent(self.get_collection(collection)).await?;
        let shared = if apply.retained {
            self.inner.adapter.shared_indexes(collection, definition.tenant()).await?
        } else {
            Vec::new()
        };
        let attributes = definition.attributes()?.to_vec();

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

        for index in target {
            if indexes.contains(index) {
                continue;
            }
            if !shared.contains(&index.key.to_ascii_lowercase()) {
                self.create_index_in_schema(collection, index, &attributes, apply.adopt).await?;
            }
            indexes.push(index.clone());
        }

        if apply.store {
            write_indexes(&mut definition, target)?;
            self.update_metadata(&definition, Rollback::None, false, &format!("index list of '{collection}'")).await?;
            self.purge_committed_collection(collection).await?;
        }

        Ok(())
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

/// What [`Database::shrink_indexes`] removes and how.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Shrink<'a> {
    /// The collection being deleted, whose indexes are dropped and none
    /// rebuilt.
    pub(crate) deleting: Option<&'a str>,
    /// Keys of indexes left as they are.
    pub(crate) keep: &'a [String],
    /// Whether the index lists are stored here, for a caller whose adapter
    /// reads them before it writes its definition.
    pub(crate) store: bool,
    /// Whether the removed columns stay in the engine, so an index another
    /// tenant's definition lists in a shared table still serves that
    /// tenant.
    pub(crate) retained: bool,
}

/// How [`Database::apply_indexes`] changes the engine's indexes.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Apply {
    /// Whether an index the schema already holds is kept as the one asked
    /// for.
    pub(crate) adopt: bool,
    /// Whether the target is written as the collection's index list.
    pub(crate) store: bool,
    /// Whether the engine index of a key another tenant's definition lists
    /// is left as it is.
    pub(crate) retained: bool,
}

/// The index lists [`Database::shrink_indexes`] left, and what
/// [`Database::restore_indexes`] puts back.
#[derive(Debug, Clone, Default)]
pub(crate) struct Shrunk {
    indexes: HashMap<String, Vec<Index>>,
    changed: Vec<Changed>,
    store: bool,
    retained: bool,
}

impl Shrunk {
    /// The index list of `collection`, one of the shrunk collections by its
    /// id; empty for any other.
    pub(crate) fn indexes(&self, collection: &str) -> &[Index] {
        self.indexes.get(collection).map_or(&[], Vec::as_slice)
    }
}

/// A collection whose engine indexes a shrink changed: the ones it held
/// before, and the ones it holds now.
#[derive(Debug, Clone)]
struct Changed {
    collection: String,
    original: Vec<Index>,
    applied: Vec<Index>,
}

/// Whether the lowercased index attribute `indexed` is removed: named by
/// `removed`, or not itself declared and a path under a declared object
/// attribute `removed` names (`isRemoved()`).
fn is_removed(indexed: &str, removed: &HashSet<String>, declared: &HashMap<String, ColumnType>) -> bool {
    if removed.contains(indexed) {
        return true;
    }
    if declared.contains_key(indexed) {
        return false;
    }
    let base = indexed.split('.').next().unwrap_or(indexed);
    base != indexed && declared.get(base) == Some(&ColumnType::Object) && removed.contains(base)
}

/// The entries of `values` at `positions`, those past its end skipped.
fn at_positions<T: Copy>(values: &[T], positions: &[usize]) -> Vec<T> {
    positions.iter().filter_map(|&position| values.get(position).copied()).collect()
}

/// Whether another index of the same type covers the same attributes in
/// the same orders (a missing order is ascending) and, when
/// `compares_lengths`, the same prefix lengths (`hasIdenticalIndex()`).
fn has_identical_index<'a>(
    indexes: impl IntoIterator<Item = &'a Index>,
    index: &Index,
    compares_lengths: bool,
) -> bool {
    let orders = |index: &Index| -> Vec<OrderDirection> {
        (0..index.attributes.len())
            .map(|position| index.orders.get(position).copied().flatten().unwrap_or(OrderDirection::Asc))
            .collect()
    };
    let prefixes = |index: &Index| -> Vec<Option<i64>> {
        if !compares_lengths {
            return Vec::new();
        }
        (0..index.attributes.len())
            .map(|position| index.lengths.get(position).copied().flatten().filter(|&length| length != 0))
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
