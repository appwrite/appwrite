//! `getDocument()` and the reads writes make.

use std::collections::HashMap;
use std::sync::Arc;

use super::super::keys::json;
use super::super::{BoxFuture, Database, METADATA, TTL, collection_definition};
use super::cached::{CACHE_EMPTY_MARKER, CachedCopy, CachedDefinition, VERSION, Validity, served_document};
use super::joins::{Joined, assert_join_count, joined_by_alias, outer_join_id_selections, with_join_authorization};
use super::repeats;
use crate::capability::Capability;
use crate::collection::Collection;
use crate::document::{self, Document};
use crate::error::{Error, Mark, Result};
use crate::event::{Domain, Event};
use crate::permission::PermissionType;
use crate::query::Query;
use crate::validator::authorization::Input;
use crate::validator::queries::document::Document as DocumentValidator;
use crate::value::{Array, ArrayKey, Str, Value};

/// PHP's `empty()` of a string.
pub(crate) fn empty(s: &str) -> bool {
    s.is_empty() || s == "0"
}

/// Warns that the cache failed, except when its circuit breaker refused the call: the breaker
/// reports that once.
fn cache_warning(error: &Error, what: &str) {
    if !error.is_marked(Mark::CacheRefused) {
        super::super::warning(format!("{what}: {}", error.message()));
    }
}

/// What a read found in a cache slot: a definition's document, or a
/// document's cached copy.
enum Cached {
    Definition(Array),
    Document(CachedCopy),
}

impl Cached {
    fn is_marker(&self) -> bool {
        match self {
            Cached::Definition(d) => d.get_str(CACHE_EMPTY_MARKER).is_some(),
            Cached::Document(c) => c.document.get_str(CACHE_EMPTY_MARKER).is_some(),
        }
    }

    fn is_empty(&self) -> bool {
        match self {
            Cached::Definition(d) => d.is_empty(),
            Cached::Document(c) => c.document.is_empty(),
        }
    }
}

/// A cache slot read before the read that serves it: a document's while
/// its collection's definition loads, or a collection definition's. The
/// slot and field it was read for, and what the cache answered. A read
/// serves it only in place of loading that same slot and field itself.
pub(crate) struct Prefetched {
    document_key: String,
    field: CacheField,
    entry: Entry,
    /// When the slot's load started.
    at: std::time::Instant,
}

/// What the cache answered for a prefetched slot.
enum Entry {
    /// A document slot's entry, as loaded.
    Document(Result<Option<php_std::Value>>),
    /// A definition slot's entry, as a read may serve it.
    Definition(Result<Option<CachedDefinition>>),
}

impl Prefetched {
    /// The slot's key.
    pub(crate) fn document_key(&self) -> &str {
        &self.document_key
    }

    /// The field read.
    pub(crate) fn field(&self) -> &str {
        &self.field
    }

    /// The definition a read serves from the slot as it is: one stored,
    /// neither the absence marker nor empty.
    pub(crate) fn stored_definition(&self) -> Option<&CachedDefinition> {
        match &self.entry {
            Entry::Definition(Ok(Some(d)))
                if d.document.get_str(CACHE_EMPTY_MARKER).is_none() && !d.document.is_empty() =>
            {
                Some(d)
            }
            _ => None,
        }
    }
}

impl Database {
    /// Reads a document (`getDocument()`): an empty document when it does
    /// not exist or the caller cannot read it. `queries` select attributes,
    /// join, ...; `for_update` locks the row.
    ///
    /// Fails ([`crate::Kind::NotFound`]) for an empty collection id
    /// (`Collection not found`) or a missing collection, and
    /// ([`crate::Kind::Query`]) for invalid queries.
    pub fn get_document<'a>(
        &'a self,
        collection: &'a str,
        id: &'a str,
        queries: Vec<Query>,
        for_update: bool,
    ) -> BoxFuture<'a, Result<Document>> {
        Box::pin(async move { Ok(self.get_document_with_epoch(collection, id, queries, for_update).await?.0) })
    }

    /// Reads many documents by id, keyed by the id asked for (Rust only): one
    /// query per [`Database::max_query_values`] distinct ids. An id without
    /// a document the caller can read has no entry, as an empty one never
    /// has. Two ids the engine matches to one document each have it.
    ///
    /// It reads the database rather than the document cache, so an absent
    /// id is one the database just answered for. As one query failing fails
    /// the read, absence never stands for an error.
    ///
    /// Fails as [`Database::find`] does.
    ///
    /// ```no_run
    /// # async fn example(db: utopia_database::Database) -> utopia_database::Result<()> {
    /// let teams = db.get_documents("teams", ["design", "sales", "design"]).await?;
    /// match teams.get("design") {
    ///     Some(team) => println!("{:?}", team.get("name")),
    ///     None => println!("no such team"),
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn get_documents<'a>(
        &'a self,
        collection: &'a str,
        ids: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> BoxFuture<'a, Result<HashMap<String, Document>>> {
        // Collected here, so the future does not hold the caller's iterator.
        let mut ids: Vec<String> =
            ids.into_iter().filter(|id| !empty(id.as_ref())).map(|id| id.as_ref().to_owned()).collect();
        ids.sort_unstable();
        ids.dedup();
        Box::pin(async move {
            let mut documents = HashMap::with_capacity(ids.len());
            for chunk in ids.chunks(usize::try_from(self.max_query_values()).unwrap_or(0).max(1)) {
                let found = self.find_by_id(collection, chunk).await?;
                if found.is_empty() {
                    continue;
                }
                documents.extend(found.into_iter().map(|document| (document.id().to_owned(), document)));

                // The engine compares ids in its own collation, which can ignore case and accents:
                // `ABC` then finds the stored `abc`, keyed under the stored spelling. So the missed
                // ids are read again on their own. A row that comes back is then a variant of one
                // of them, and halving them finds which, passing over each half without a row.
                let missed: Vec<String> = chunk.iter().filter(|id| !documents.contains_key(*id)).cloned().collect();
                let mut unread = vec![missed.as_slice()];
                while let Some(ids) = unread.pop() {
                    if ids.is_empty() {
                        continue;
                    }
                    let Some(variant) = self.find_by_id(collection, ids).await?.pop() else { continue };
                    if let [id] = ids {
                        documents.insert(id.clone(), variant);
                    } else {
                        let (left, right) = ids.split_at(ids.len() / 2);
                        unread.extend([left, right]);
                    }
                }
            }
            // The stored spellings of variants, unless they were asked for too.
            documents.retain(|id, _| ids.binary_search(id).is_ok());
            Ok(documents)
        })
    }

    async fn find_by_id(&self, collection: &str, ids: &[String]) -> Result<Vec<Document>> {
        let queries = vec![Query::equal(document::ID, ids.to_vec()), Query::limit(ids.len() as i64)];
        self.find(collection, queries, PermissionType::Read).await
    }

    /// [`Database::get_document`], with the document cache epoch of the
    /// collection's documents when the document is a collection definition
    /// (PHP attaches it to the definition object).
    pub(crate) fn get_document_with_epoch<'a>(
        &'a self,
        collection: &'a str,
        id: &'a str,
        queries: Vec<Query>,
        for_update: bool,
    ) -> BoxFuture<'a, Result<(Document, Option<String>)>> {
        Box::pin(async move {
            if empty(collection) {
                return Err(Error::not_found("Collection not found"));
            }
            if empty(id) {
                return Ok((self.new_document(collection, Array::new())?, None));
            }
            let (definition, prefetched) = if collection == METADATA
                && (!self.has_decorators() || self.are_events_silenced())
            {
                (collection_definition(), None)
            } else if let Some((document_key, field)) = self.prefetchable(collection, id, &queries, for_update).await {
                let cache = self.cache();
                let at = std::time::Instant::now();
                let (definition, entry) = futures_util::future::join(
                    self.silent(self.get_collection(collection)),
                    cache.load(&document_key, TTL, &field),
                )
                .await;
                let entry = Entry::Document(entry.map_err(Error::from));
                (definition?, Some(Prefetched { document_key, field, entry, at }))
            } else {
                (self.silent(self.get_collection(collection)).await?, None)
            };
            let queries = self.rewrite_queries(Event::DocumentRead, &definition, queries).await?;
            Box::pin(self.read(&definition, id, queries, for_update, prefetched)).await
        })
    }

    /// The cache slot and field a read of document `id` without queries
    /// would load, when it may be read alongside the collection's
    /// definition: a cache that keeps versions, outside a transaction and
    /// with no pending invalidation of the collection's slots.
    async fn prefetchable(
        &self,
        collection: &str,
        id: &str,
        queries: &[Query],
        for_update: bool,
    ) -> Option<(String, CacheField)> {
        if collection == METADATA
            || !queries.is_empty()
            || for_update
            || !self.cache().supports_versioning()
            || self.inner.adapter.in_transaction()
        {
            return None;
        }
        let (collection_key, document_key, hash_key) = self.cache_keys(collection, Some(id), &[]).await.ok()?;
        let blocked = self.context().is_some_and(|c| {
            super::super::transactions::ContextState::get(&c.state().document_cache_mutations, &collection_key)
                .is_some()
        });
        (!blocked).then(|| (document_key, CacheField::new(hash_key)))
    }

    /// The slot of collection `id`'s definition, loaded as a read of the
    /// definition would load it, when that read serves it from the cache:
    /// a cache that keeps versions, outside a transaction and with no
    /// pending invalidation of the metadata's slots.
    pub(crate) async fn prefetch_definition(&self, id: &str) -> Result<Option<Prefetched>> {
        if empty(id) || !self.cache().supports_versioning() || self.inner.adapter.in_transaction() {
            return Ok(None);
        }
        let (collection_key, document_key, hash_key) = self.cache_keys(METADATA, Some(id), &[]).await?;
        let blocked = self.context().is_some_and(|c| {
            super::super::transactions::ContextState::get(&c.state().document_cache_mutations, &collection_key)
                .is_some()
        });
        if blocked {
            return Ok(None);
        }
        let field = CacheField::new(format!("{hash_key}:{}", json(&self.inner.adapter.tenant())));
        let at = std::time::Instant::now();
        let entry = match self.cache().load(&document_key, TTL, &field).await {
            Ok(entry) => Ok(self.served_definition(&document_key, &field, entry)),
            Err(e) => Err(Error::from(e)),
        };
        Ok(Some(Prefetched { document_key, field, entry: Entry::Definition(entry), at }))
    }

    /// Starts loading the cache slots a read of document `id` of `collection` without queries
    /// loads, the collection's definition and the document, for that read to serve when it
    /// runs later in the request's [`utopia_cache::ReadAhead`] scope. Run it under the same
    /// settings as the read (relationships, filters), so the slots are the same. Nothing outside
    /// a scope, in a transaction, or over a cache without versions.
    pub async fn read_ahead_document(&self, collection: &str, id: &str) {
        if empty(id) || !self.reads_ahead() {
            return;
        }
        if collection != METADATA {
            self.read_ahead_collection(collection).await;
        }
        let Ok((_, document_key, hash_key)) = self.cache_keys(collection, Some(id), &[]).await else { return };
        let field = if collection == METADATA {
            CacheField::new(format!("{hash_key}:{}", json(&self.inner.adapter.tenant())))
        } else {
            CacheField::new(hash_key)
        };
        self.cache().read_ahead(&document_key, TTL, &field);
    }

    /// [`Database::read_ahead_document`] of collection `id`'s definition alone, as a read of
    /// the collection (a find, a count) loads it.
    pub async fn read_ahead_collection(&self, id: &str) {
        if empty(id) || id == METADATA || !self.reads_ahead() {
            return;
        }
        let Ok((_, document_key, hash_key)) = self.cache_keys(METADATA, Some(id), &[]).await else { return };
        let field = CacheField::new(format!("{hash_key}:{}", json(&self.inner.adapter.tenant())));
        self.cache().read_ahead(&document_key, TTL, &field);
    }

    /// Whether loads started ahead can serve this database's reads.
    fn reads_ahead(&self) -> bool {
        utopia_cache::ReadAhead::active() && self.cache().supports_versioning() && !self.inner.adapter.in_transaction()
    }

    /// [`Database::get_document_with_epoch`] of collection `id`'s
    /// definition, serving its `prefetched` slot.
    pub(crate) fn read_definition<'a>(
        &'a self,
        id: &'a str,
        prefetched: Option<Prefetched>,
    ) -> BoxFuture<'a, Result<(Document, Option<String>)>> {
        Box::pin(async move {
            if empty(id) || (self.has_decorators() && !self.are_events_silenced()) {
                return self.get_document_with_epoch(METADATA, id, Vec::new(), false).await;
            }
            let definition = collection_definition();
            let queries = self.rewrite_queries(Event::DocumentRead, &definition, Vec::new()).await?;
            Box::pin(self.read(&definition, id, queries, false, prefetched)).await
        })
    }

    /// [`Database::get_document`] under a definition the caller already
    /// resolved (`readDocument()`), with the document cache epoch of the
    /// collection's documents when the document read is a collection
    /// definition.
    pub(crate) fn read_document<'a>(
        &'a self,
        collection: &'a Collection,
        id: &'a str,
        queries: Vec<Query>,
        for_update: bool,
    ) -> BoxFuture<'a, Result<(Document, Option<String>)>> {
        Box::pin(self.read(collection, id, queries, for_update, None))
    }

    /// The key reads of a document's row share a database read under: its cache slot and field,
    /// of one cache, as those already name the row and how it is read.
    fn shared_key(&self, document_key: &str, field: &str) -> String {
        format!("{:p}\n{}", Arc::as_ptr(&self.cache()), super::fills::slot(document_key, field))
    }

    async fn read(
        &self,
        collection: &Collection,
        id: &str,
        queries: Vec<Query>,
        for_update: bool,
        prefetched: Option<Prefetched>,
    ) -> Result<(Document, Option<String>)> {
        let collection_id = collection.id();
        if collection_id == METADATA && id == METADATA {
            return Ok((collection_definition().into(), None));
        }
        let none =
            || -> Result<(Document, Option<String>)> { Ok((self.new_document(collection_id, Array::new())?, None)) };
        if empty(id) {
            return none();
        }
        let attributes = collection.attributes()?;
        let mut queries = Database::resolve_one_to_many_joins(collection, queries)?;

        let mut joined: Option<Joined> = None;
        if self.is_validating() && !queries.is_empty() {
            let resolved = self.resolve_joined_collections(&queries).await?;
            let validator = DocumentValidator::new(attributes, &self.profile(), self.max_query_values());
            let documents: Vec<Document> = resolved.iter().map(|(_, c)| c.document().clone()).collect();
            validator.set_joined_collections(&documents)?;
            if !validator.check(&queries) {
                return Err(Error::query(validator.description()));
            }
            joined = Some(resolved);
        }

        let relationships = Database::relationship_attributes(collection)?;
        let parsed = Query::group_by_type(&queries)?;
        let selects = parsed.selections;
        let joins = parsed.joins;
        if !joins.is_empty() && !self.inner.adapter.supports(Capability::Joins) {
            return Err(Error::query("Join queries are not supported by this adapter"));
        }
        assert_join_count(joins.len())?;
        let joined = match joined {
            Some(j) => j,
            None => self.resolve_joined_collections(&joins).await?,
        };
        let mut security = Vec::new();
        let mut by_alias: Joined = Vec::new();
        if !joins.is_empty() {
            security = self.authorize_joins(&joins, PermissionType::Read, &joined)?;
            by_alias = joined_by_alias(&joins, &joined);
            queries = self.convert_queries(collection, queries, &by_alias)?;
        }
        let outer_ids = outer_join_id_selections(&selects, &joins, &by_alias);
        if !outer_ids.is_empty() {
            queries.push(Query::select(outer_ids.clone()));
        }
        let selections = self.validate_selections(collection, &selects, false)?;
        let hook = self.relationship_hook();
        let nested = match &hook {
            Some(h) => h.process_queries(&relationships, &mut queries)?,
            None => Vec::new(),
        };
        let document_security = collection.get(crate::collection::DOCUMENT_SECURITY).is_some_and(Value::truthy);

        let (collection_key, document_key, hash_key) = self.cache_keys(collection_id, Some(id), &selections).await?;
        let definition = collection_id == METADATA;
        // The cache lower-cases keys; the hash key keeps the id's case. A global
        // collection's definition has one key for every tenant, and each tenant
        // its own collection epoch.
        let field = CacheField::new(if definition {
            format!("{hash_key}:{}", json(&self.inner.adapter.tenant()))
        } else {
            hash_key
        });

        let in_transaction = self.inner.adapter.in_transaction();
        let blocked = self.context().is_some_and(|c| {
            super::super::transactions::ContextState::get(&c.state().document_cache_mutations, &collection_key)
                .is_some()
        });
        let cacheable = self.cache().supports_versioning()
            && !for_update
            && joins.is_empty()
            && (!in_transaction || self.is_cached_in_transaction(&document_key))
            && !blocked;
        let epoch: Option<String> =
            if cacheable && !definition { collection.cache_epoch().map(str::to_owned) } else { None };
        let mut fill_epoch = if in_transaction { None } else { epoch.clone() };
        let mut fill_definition = cacheable && definition && !in_transaction;
        // A read that skips some filters shares the field of a read that skips
        // none, so it may serve that document but must not fill it with one
        // its skipped filters left out. Those filters only populate, and a
        // definition has no attribute they fill, so a definition is whole.
        let decodes_fully = definition || self.document_filters_active();
        // A plain read of a document some of whose decodes are independent remembers its
        // identity, so its next read from the database can start them early.
        let decodes_ahead = !definition && joins.is_empty() && self.decodes_ahead(collection, &selections);

        let encrypted_attributes = self.encrypted_attributes(collection)?;
        let mut cached: Option<Cached> = None;
        let mut collection_epoch: Option<String> = None;
        let mut cache_failed = false;
        // When the slot's load started: a fill that ended since may hold what it missed.
        let mut loaded_at = std::time::Instant::now();
        let prefetched = prefetched.filter(|p| p.document_key == document_key && p.field == field);
        let loaded = if cacheable && definition {
            match prefetched {
                Some(Prefetched { entry: Entry::Definition(entry), .. }) => entry,
                _ => self.load_cached_definition(&document_key, &field).await,
            }
            .map(|entry| {
                entry.map(|e| {
                    collection_epoch = e.collection_epoch;
                    Cached::Definition(e.document)
                })
            })
        } else if let Some(epoch) = &epoch {
            match prefetched {
                Some(Prefetched { entry: Entry::Document(entry), at, .. }) => {
                    loaded_at = at;
                    entry.map(|entry| served_document(entry, &field, epoch, &encrypted_attributes))
                }
                _ => self.load_cached_document(&document_key, &field, epoch, &encrypted_attributes).await,
            }
            .map(|copy| copy.filter(|copy| self.has_filters_of(&copy.encrypted)).map(Cached::Document))
        } else {
            Ok(None)
        };
        match loaded {
            Ok(c) => cached = c.filter(|_| !repeats::waits(&document_key)),
            Err(e) if !e.is_engine_error() => {
                cache_failed = true;
                cache_warning(&e, "Warning: Failed to get document from cache");
            }
            Err(e) => return Err(e),
        }

        // A miss this read is to fill waits for a read of this process filling the same slot,
        // then loads the slot again: one database read for a burst of them. Held until the
        // slot is saved, or the read ends without saving it, the fill frees the slot's waiters
        // however it ends.
        let mut filling = None;
        let fills = !definition && relationships.is_empty() && decodes_fully && !in_transaction;
        if fills
            && !cache_failed
            && cached.as_ref().is_none_or(Cached::is_empty)
            && let Some(epoch) = &fill_epoch
        {
            match super::fills::claim(super::fills::slot(&document_key, &field), loaded_at) {
                super::fills::Turn::Fill(fill) => filling = Some(fill),
                super::fills::Turn::Wait(waiting) => {
                    // A leader cannot fill a recently purged slot during lease grace.
                    // On a failed probe keep the ordinary wait and lease checks.
                    if self.cache().refill_blocked(&document_key).await.unwrap_or(false) {
                        fill_epoch = None;
                    } else {
                        match waiting.done().await {
                            super::fills::Waited::Over => {
                                match self
                                    .load_cached_document(&document_key, &field, epoch, &encrypted_attributes)
                                    .await
                                {
                                    Ok(c) => {
                                        cached = c
                                            .filter(|copy| self.has_filters_of(&copy.encrypted))
                                            .map(Cached::Document)
                                            .filter(|_| !repeats::waits(&document_key));
                                    }
                                    Err(e) if !e.is_engine_error() => {
                                        cache_failed = true;
                                        cache_warning(&e, "Warning: Failed to get document from cache");
                                    }
                                    Err(e) => return Err(e),
                                }
                            }
                            super::fills::Waited::Fill(fill) => filling = Some(fill),
                            super::fills::Waited::Alone => {}
                        }
                    }
                }
                super::fills::Turn::Alone => {}
            }
        }

        let read_permissions = |document: Option<&Document>| -> Result<Input> {
            let mut permissions = collection.permissions_by_type(PermissionType::Read)?;
            if let Some(d) = document
                && document_security
            {
                permissions.extend(d.permissions_by_type(PermissionType::Read)?);
            }
            Ok(Input::new(PermissionType::Read, permissions))
        };
        let authorization = self.authorization();

        if let Some(cached) = cached {
            if cached.is_marker() {
                return none();
            }
            if !cached.is_empty() {
                let (document, places) = match cached {
                    Cached::Definition(d) => (self.create_definition_instance(&document_key, d)?, Vec::new()),
                    Cached::Document(copy) => {
                        (self.cached_document(&document_key, collection_id, &copy)?, copy.encrypted)
                    }
                };
                let document = self.casting(collection, document)?;
                if !definition && !authorization.is_valid(&read_permissions(Some(&document))?) {
                    return none();
                }
                if decodes_ahead {
                    super::identities::remember(&document_key, &document);
                }
                let document = match self.deferred_to() {
                    Some(outer) => {
                        outer.keep_at(&document, &places);
                        document
                    }
                    None => Box::pin(self.decrypt(collection_id, document, &places)).await?,
                };
                let document = self.decorate_document(Event::DocumentRead, collection, document).await?;
                self.trigger(Event::DocumentRead, || Domain::DocumentRead {
                    collection: collection_id.to_owned(),
                    document: document.clone(),
                })
                .await?;
                if self.is_ttl_expired(collection, &document)? {
                    return none();
                }
                return Ok((document, collection_epoch));
            }
        }

        let mut version = String::new();
        if fill_epoch.is_some() || fill_definition {
            match self.cache().lease(&document_key).await {
                Ok(v) => version = v,
                Err(e) => {
                    fill_epoch = None;
                    fill_definition = false;
                    cache_failed = true;
                    cache_warning(&e.into(), "Warning: Failed to get cache version");
                }
            }
        }

        let transaction_definition = cacheable && definition && in_transaction && queries.is_empty();
        let transaction_key = if transaction_definition { document_key.to_lowercase() } else { String::new() };
        if transaction_definition {
            let read_in_transaction = self.context().and_then(|c| {
                c.state().transaction_definitions.get(&transaction_key).and_then(|f| f.get::<str>(&field)).cloned()
            });
            if let Some(read) = read_in_transaction {
                let described = self.cache_base_keys(id, None).await?.0;
                let state = self.load_document_cache_state(&described).await;
                let document = self.decorate_document(Event::DocumentRead, collection, read).await?;
                self.trigger(Event::DocumentRead, || Domain::DocumentRead {
                    collection: collection_id.to_owned(),
                    document: document.clone(),
                })
                .await?;
                return Ok((document, state.value));
            }
        }

        let collection_granted = authorization.is_valid(&read_permissions(None)?);
        let skip_auth = joins.is_empty() && !definition && collection_granted;
        let adapter_collection =
            with_join_authorization(collection.clone(), &security, collection_granted || definition)?;
        let adapter_collection = Database::with_join_attributes(adapter_collection, &joins, &joined)?;
        let adapter_collection = self.with_join_indexed(adapter_collection, &joins, &joined)?;
        // A read the cache cannot serve and that fills no slot others wait for shares its database
        // read, when every caller would be answered the same: the whole row, whoever asks.
        let shares = cacheable
            && !in_transaction
            && filling.is_none()
            && queries.is_empty()
            && (skip_auth || definition || !authorization.status())
            && self.inner.adapter.shares_reads();
        let adapter = self.inner.adapter.clone();
        let read = || adapter.get_document(&adapter_collection, id, queries.clone(), for_update);
        let read_once = || async { if skip_auth { authorization.skip(read()).await } else { read().await } };
        // A read for update decides a write, so it runs once.
        let reading = async {
            if for_update {
                return Ok((read_once().await?, self.is_read_from_replica()));
            }
            let read = || async { Ok((self.replaying(read_once).await?, self.is_read_from_replica())) };
            if shares { super::shared::read(self.shared_key(&document_key, &field), read).await } else { read().await }
        };
        // The document's independent decodes, for the identity it had when last read, run
        // while it is read: they only need that identity, which the document read back is
        // checked to still have before they are used.
        let identity =
            if decodes_ahead && !for_update { super::identities::recall(&document_key, collection_id) } else { None };
        let outer = self.deferred_to();
        let encrypted = outer.clone().unwrap_or_default();
        let ((mut document, from_replica), mut ahead) = match &identity {
            Some(identity) => {
                let (document, ahead) = futures_util::future::join(
                    reading,
                    Box::pin(self.decode_ahead(collection, identity, &selections, &encrypted)),
                )
                .await;
                (document?, ahead)
            }
            None => (reading.await?, None),
        };
        if from_replica {
            fill_epoch = None;
            fill_definition = false;
        }

        if document.is_empty() {
            // The marker is shared by every reader, so a miss seen with
            // authorization on only proves absence once an unfiltered read agrees.
            let mut missing = true;
            if fill_epoch.is_some() && relationships.is_empty() && !skip_auth && !definition {
                missing = authorization.skip(read()).await?.is_empty();
                if self.is_read_from_replica() {
                    fill_epoch = None;
                }
            }
            let marker: Array =
                [(ArrayKey::Str(Str::from(CACHE_EMPTY_MARKER)), Value::Bool(true))].into_iter().collect();
            let saved = match &fill_epoch {
                Some(epoch) if relationships.is_empty() && missing => {
                    self.save_cached_document(
                        &document_key,
                        &field,
                        epoch,
                        crate::value::to_plain_array(&marker),
                        &[],
                        &version,
                    )
                    .await
                }
                _ if fill_definition => {
                    self.save_cached_definition(&document_key, &field, marker, None, &version).await
                }
                _ => Ok(()),
            };
            match saved {
                Ok(()) => {}
                Err(e) if !e.is_engine_error() => {
                    cache_warning(&e, "Failed to save empty document to cache");
                }
                Err(e) => return Err(e),
            }
            return none();
        }

        if self.is_ttl_expired(collection, &document)? {
            return none();
        }

        let mut state = crate::cache::Epoch::default();
        if cacheable && definition {
            let described = self.cache_base_keys(id, None).await?.0;
            state = self.load_document_cache_state(&described).await;
            // A failed epoch read shows no writer. Saved, it would stop every
            // reader from caching the collection's documents.
            fill_definition = fill_definition && (state.value.is_some() || state.blocked_at.is_some());
        }

        document = self.cast_after_document(collection, document)?;
        super::super::filters::place_sequence_before_id(&mut document);
        if self.document_type(collection_id).is_some() {
            document = self.new_document(collection_id, document.array_copy())?;
        }
        document.put(document::COLLECTION, Value::Str(Str::from(collection_id)));

        if !definition && !authorization.is_valid(&read_permissions(Some(&document))?) {
            return none();
        }

        document = self.casting(collection, document)?;
        if decodes_ahead {
            if !identity.as_ref().is_some_and(|identity| super::identities::matches(identity, &document)) {
                ahead = None;
            }
            super::identities::remember(&document_key, &document);
        }
        let deferred;
        (document, deferred) =
            Box::pin(self.decode_deferred(collection, document, &selections, ahead, &encrypted)).await?;
        let places = encrypted.find(&document, deferred);
        let copy = (fill_epoch.is_some() && relationships.is_empty() && decodes_fully && encrypted.is_cacheable())
            .then(|| document.plain_copy());
        if outer.is_none() {
            document = Box::pin(self.decrypt(collection_id, document, &places)).await?;
        }
        if !joins.is_empty() {
            document = self.decode_joins(document, &by_alias).await?;
            for id in &outer_ids {
                document.remove(id);
            }
        }

        if let Some(hook) = &hook
            && !hook.is_in_batch_population()
            && hook.is_enabled()
            && !relationships.is_empty()
            && (selects.is_empty() || !nested.is_empty())
        {
            let populated =
                self.silent(hook.populate_documents(vec![document], collection, hook.fetch_depth(), nested)).await?;
            document = populated.into_iter().next().unwrap_or_default();
        }

        let saved = match (&fill_epoch, copy) {
            (Some(epoch), Some(copy)) => {
                self.save_cached_document(&document_key, &field, epoch, copy, &places, &version).await
            }
            _ if fill_definition && decodes_fully => {
                let validity = Validity {
                    collection_epoch: state.value.clone(),
                    blocked_at: state.blocked_at,
                    checked_at: Some(php_std::datetime::time()),
                };
                self.save_cached_definition(&document_key, &field, document.array_copy(), Some(validity), &version)
                    .await
            }
            _ => Ok(()),
        };
        match saved {
            Ok(()) => {}
            Err(e) if !e.is_engine_error() => {
                if definition {
                    self.settings().definition_fills_fail = true;
                }
                cache_warning(&e, "Failed to save document to cache");
            }
            Err(e) => return Err(e),
        }
        drop(filling);

        if transaction_definition && let Some(context) = self.context() {
            context
                .state()
                .transaction_definitions
                .entry(transaction_key.clone())
                .or_default()
                .insert(field.to_string(), document.clone());
            if !cache_failed {
                self.queue_definition_refill(&transaction_key, &field, id);
            }
        }

        let document = self.decorate_document(Event::DocumentRead, collection, document).await?;
        self.trigger(Event::DocumentRead, || Domain::DocumentRead {
            collection: collection_id.to_owned(),
            document: document.clone(),
        })
        .await?;
        Ok((document, state.value))
    }

    /// The documents read again by their `$sequence`, with `selections`, as
    /// stored, keeping any not found (`refetchDocuments()`).
    ///
    /// Fails ([`crate::Kind::Database`]) for a document without a sequence.
    pub(crate) async fn refetch_documents(
        &self,
        collection: &Collection,
        documents: Vec<Document>,
        selections: Vec<Query>,
    ) -> Result<Vec<Document>> {
        if documents.is_empty() {
            return Ok(documents);
        }
        let sequences = documents
            .iter()
            .map(|d| match d.sequence() {
                Some(s) => Ok(super::find::sequence_text(s)),
                None => Err(Error::database(format!("Cannot refetch document without a $sequence: {}", d.id()))),
            })
            .collect::<Result<Vec<String>>>()?;

        let mut refetched_map: HashMap<String, Document> = HashMap::new();
        let chunk_size = usize::try_from(self.max_query_values().max(1)).unwrap_or(1);
        for chunk in sequences.chunks(chunk_size) {
            let mut queries = vec![Query::equal(document::SEQUENCE, chunk.to_vec()), Query::limit(chunk.len() as i64)];
            queries.extend(selections.iter().cloned());
            let refetched = self
                .authorization()
                .skip(self.silent(self.skip_query_hooks(self.find(collection.id(), queries, PermissionType::Read))))
                .await?;
            for document in refetched {
                let Some(sequence) = document.sequence() else {
                    return Err(Error::database(format!(
                        "Cannot index refetched document without a $sequence: {}",
                        document.id()
                    )));
                };
                refetched_map.insert(super::find::sequence_text(sequence), document);
            }
        }

        Ok(documents
            .into_iter()
            .zip(sequences.iter())
            .map(|(document, sequence)| refetched_map.get(sequence).cloned().unwrap_or(document))
            .collect())
    }

    /// Strips the attributes `select_queries` do not select from each
    /// document, keeping the internal ones (`applySelectFiltersToDocuments()`,
    /// internal).
    pub fn apply_select_filters_to_documents(&self, documents: &mut [Document], select_queries: &[Query]) {
        if select_queries.is_empty() || documents.is_empty() {
            return;
        }
        let mut keep: Vec<String> = Vec::new();
        for query in select_queries {
            for value in query.values().values() {
                keep.push(crate::value::to_text(&crate::value::from_query(value)));
            }
        }
        if keep.iter().any(|k| k == "*") {
            return;
        }
        keep.extend(self.internal_attributes().iter().map(|a| a.key.clone()));
        for document in documents.iter_mut() {
            let keys: Vec<String> = document.keys().map(|k| super::super::filters::key_text(&k)).collect();
            for key in keys {
                if !keep.contains(&key) && !key.starts_with('$') {
                    document.remove(&key);
                }
            }
        }
    }
}

/// A document cache hash field, as PHP's `md5()` spells it, of [`VERSION`] and the hash key.
#[derive(PartialEq, Eq)]
struct CacheField([u8; 32]);

impl CacheField {
    fn new(text: String) -> Self {
        Self(php_std::string::md5_hex(format!("{VERSION}:{text}").as_bytes()))
    }
}

impl std::ops::Deref for CacheField {
    type Target = str;

    fn deref(&self) -> &str {
        std::str::from_utf8(&self.0).expect("MD5 hex is ASCII")
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::super::testing::{Call, Reply, StubAdapter, block_on, database, uncached};
    use super::super::super::{METADATA, collection_definition};
    use crate::attribute::Attribute;
    use crate::collection::Collection;
    use crate::document::Document;
    use crate::permission::Permission;
    use crate::role::Role;
    use crate::value::{Array, Value, string};

    fn movies(read: bool, document_security: bool) -> Collection {
        let permissions = if read { Some(vec![Permission::read(&Role::any()).to_string()]) } else { Some(Vec::new()) };
        Collection::create(
            "movies",
            "movies",
            vec![
                Attribute::string("name", 128),
                Attribute::boolean("active"),
                Attribute::string("tags", 64).array(true),
            ],
            Vec::new(),
            permissions,
            document_security,
            Array::new(),
        )
        .unwrap()
    }

    fn stub(collection: Collection, stored: Document) -> Arc<StubAdapter> {
        let adapter = StubAdapter::new();
        adapter.on(move |call| match call {
            Call::GetDocument { collection: c, id, .. } if c.id() == METADATA => {
                if id == METADATA {
                    Some(Reply::Document(collection_definition().into()))
                } else if id == collection.id() {
                    Some(Reply::Document(collection.document().clone()))
                } else {
                    Some(Reply::Document(Document::empty()))
                }
            }
            Call::GetDocument { id, .. } if id == stored.id() => Some(Reply::Document(stored.clone())),
            _ => None,
        });
        adapter
    }

    fn stored() -> Document {
        Document::from_pairs([
            ("$id", string("alien")),
            ("$sequence", Value::Int(7)),
            ("$permissions", Value::Array(Array::new())),
            ("name", string("Alien")),
            ("active", Value::Int(1)),
            ("tags", string(r#"["horror","space"]"#)),
        ])
        .unwrap()
    }

    #[test]
    fn reads_and_decodes_a_document() {
        block_on(async {
            let db = uncached(stub(movies(true, false), stored()));
            let document = db.get_document("movies", "alien", Vec::new(), false).await.unwrap();
            assert_eq!(document.id(), "alien");
            assert_eq!(document.collection(), "movies");
            assert_eq!(document.get("active"), Some(&Value::Bool(true)));
            assert_eq!(document.get("tags"), Some(&crate::value::list([string("horror"), string("space")])));
            let keys: Vec<String> = document.keys().map(|k| super::super::super::filters::key_text(&k)).collect();
            assert_eq!(&keys[..2], ["$sequence", "$id"]);
        });
    }

    #[test]
    fn hides_a_document_the_caller_cannot_read() {
        block_on(async {
            let db = uncached(stub(movies(false, false), stored()));
            assert!(db.get_document("movies", "alien", Vec::new(), false).await.unwrap().is_empty());
            let missing = db.get_document("movies", "absent", Vec::new(), false).await.unwrap();
            assert!(missing.is_empty());
            let err = db.get_document("", "alien", Vec::new(), false).await.unwrap_err();
            assert_eq!(err.message(), "Collection not found");
            let err = db.get_document("series", "alien", Vec::new(), false).await.unwrap_err();
            assert_eq!(err.message(), "Collection not found");
        });
    }

    #[test]
    fn serves_a_second_read_from_the_cache() {
        let _filters = crate::database::fixtures::stable_filters();
        block_on(async {
            let adapter = stub(movies(true, false), stored());
            let db = database(adapter.clone());
            let first = db.get_document("movies", "alien", Vec::new(), false).await.unwrap();
            let reads = adapter.calls_of("getDocument").len();
            let second = db.get_document("movies", "alien", Vec::new(), false).await.unwrap();
            assert_eq!(first, second);
            assert_eq!(adapter.calls_of("getDocument").len(), reads, "both the definition and the document are cached");
        });
    }

    #[test]
    fn a_kept_cached_copy_is_built_into_a_document_once() {
        use super::super::cached::CachedCopy;
        let db = database(stub(movies(true, false), stored()));
        let plain = |name: &str| -> php_std::Array {
            [("$id", "alien"), ("name", name)]
                .into_iter()
                .map(|(k, v)| (php_std::ArrayKey::from(k), php_std::Value::from(v)))
                .collect()
        };
        let key = "test-kept-copy:movies:alien";
        let kept = CachedCopy { document: plain("Alien"), encrypted: Vec::new(), kept: true };
        let first = db.cached_document(key, "movies", &kept).unwrap();
        let again = db.cached_document(key, "movies", &kept.clone()).unwrap();
        assert!(again.as_array().shares(first.as_array()));
        assert_eq!(again.get("name"), Some(&string("Alien")));

        let other = CachedCopy { document: plain("Aliens"), encrypted: Vec::new(), kept: true };
        let rebuilt = db.cached_document(key, "movies", &other).unwrap();
        assert!(!rebuilt.as_array().shares(first.as_array()));
        assert_eq!(rebuilt.get("name"), Some(&string("Aliens")));

        let unkept = CachedCopy { document: plain("Alien"), encrypted: Vec::new(), kept: false };
        let once = db.cached_document("test-unkept-copy:movies:alien", "movies", &unkept).unwrap();
        let twice = db.cached_document("test-unkept-copy:movies:alien", "movies", &unkept).unwrap();
        assert!(!twice.as_array().shares(once.as_array()));
        assert_eq!(once, twice);
    }

    #[test]
    fn a_document_built_from_a_copy_no_longer_kept_is_let_go() {
        use super::super::cached::CachedCopy;
        let db = database(stub(movies(true, false), stored()));
        let plain = |name: &str| -> php_std::Array {
            [("$id", "alien"), ("name", name)]
                .into_iter()
                .map(|(k, v)| (php_std::ArrayKey::from(k), php_std::Value::from(v)))
                .collect()
        };
        let source = plain("Alien");
        let built = db
            .cached_document(
                "test-let-go:movies:alien",
                "movies",
                &CachedCopy { document: source.clone(), encrypted: Vec::new(), kept: true },
            )
            .unwrap();
        let held = built.as_array().downgrade();
        drop(built);
        let other = plain("Aliens");
        db.cached_document(
            "test-let-go:movies:aliens",
            "movies",
            &CachedCopy { document: other.clone(), encrypted: Vec::new(), kept: true },
        )
        .unwrap();
        assert!(held.is_alive(), "kept while the cache keeps its copy");

        drop(source);
        let third = plain("Alien 3");
        db.cached_document(
            "test-let-go:movies:alien3",
            "movies",
            &CachedCopy { document: third.clone(), encrypted: Vec::new(), kept: true },
        )
        .unwrap();
        assert!(!held.is_alive(), "let go once the cache no longer keeps its copy");
    }
}
