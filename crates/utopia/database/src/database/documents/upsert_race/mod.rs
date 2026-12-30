//! The upsert race tests: an upsert merges what it is given onto each
//! document as stored when it writes it, holding the rows it found until
//! then.
//!
//! [`Interleaving`] is the engine: in-memory SQLite behind a [`Spy`], which
//! runs writes of the test's choosing between the upsert's own engine calls,
//! made through a peer, another connection's database ([`Race::peer`]).
//! SQLite admits one writer per database and locks the whole of it, so:
//!
//! - The peer shares the engine's connection and its settings. A write the
//!   peer makes while the engine's transaction is open runs inside it, in a
//!   savepoint of its own (the connection's nested transaction), instead of
//!   beginning a transaction that would roll the engine's back.
//! - The engine models a row lock itself: a write to a row a find of the open
//!   transaction read for update ([`Interleaving::concurrently`]) is held, and
//!   runs once that transaction ends, by commit or by rollback. A write to any
//!   other row lands at once.
//! - [`Interleaving::standalone`] runs a transaction's callback without a
//!   transaction, as a standalone MongoDB server does.
//!
//! `harness.rs` tests the engine itself. Group A (`writes.rs`) races updates
//! and lost updates; creates and relationships sit beside it.
//!
//! PHP: `tests/unit/Documents/UpsertRaceTest.php`, and its harness
//! `tests/unit/Documents/Interleaving/{Interleaves,Peer,Read,SQLite}.php`.

mod creates;
mod harness;
mod relationships;
mod writes;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use futures_util::future::BoxFuture;
use utopia_query::Method;

use crate::adapter::sql::driver::Config;
use crate::adapter::sql::{Engine, Sql};
use crate::adapter::{Adapter, TransactionStrategy};
use crate::attribute::Attribute;
use crate::collection::Collection;
use crate::database::spy::{Seen, Spy, Stage};
use crate::database::{BATCH_SIZE, Database};
use crate::document::Document;
use crate::error::Result;
use crate::permission::Permission;
use crate::query::Query;
use crate::role::Role;
use crate::validator::authorization::Authorization;
use crate::value::{Array, Str, Value, as_str, to_text};

/// The collection of [`race`].
pub(super) const PLAYERS: &str = "players";

/// A write of the test's choosing, run once.
pub(super) type Write = BoxFuture<'static, Result<()>>;

/// What runs after each find, given every read so far, the find's the last:
/// the write it returns, if any, lands before the find returns.
pub(super) type AfterFind = Arc<dyn Fn(&[Read]) -> Option<Write> + Send + Sync>;

/// A find the engine ran.
///
/// PHP: `Tests\Unit\Documents\Interleaving\Read`.
#[derive(Debug, Clone)]
pub(super) struct Read {
    /// The collection read.
    pub(super) collection: String,
    /// The document ids the find asked for (its `equal` queries on `$id` or `_uid`), or those of
    /// the rows it returned when it asked for sequences.
    pub(super) ids: Vec<String>,
    /// The document ids of the rows it returned.
    pub(super) found: Vec<String>,
    /// The tenant it read under.
    pub(super) tenant: Value,
    /// Whether it locked the rows it returned until the open transaction ends.
    pub(super) locked: bool,
    /// Whether it asked for a lock, also outside a transaction, where the lock ends with the read.
    pub(super) locking: bool,
    /// Whether it ran in an open transaction.
    pub(super) transaction: bool,
}

/// What [`Interleaving`] tracks of the engine's calls.
#[derive(Default)]
struct Model {
    reads: Vec<Read>,
    /// The first of `reads` made by the open transaction.
    opened: usize,
    /// Writes waiting for the open transaction to end.
    blocked: Vec<Write>,
    before_upsert: Option<Write>,
    after_rollback: Option<Write>,
    after_find: Option<AfterFind>,
    upserts: usize,
}

/// An in-memory SQLite engine that interleaves writes of the test's choosing.
/// See the [module docs](self).
///
/// PHP: `Tests\Unit\Documents\Interleaving\SQLite`.
#[derive(Clone)]
pub(super) struct Interleaving {
    spy: Arc<Spy>,
    model: Arc<Mutex<Model>>,
}

impl Interleaving {
    /// The engine over a new in-memory SQLite database.
    pub(super) async fn sqlite() -> Interleaving {
        let sql = Sql::connect(Engine::Sqlite, Config::memory()).await.expect("an in-memory SQLite database");
        let spy = Spy::new(Arc::new(sql));
        let model = Arc::new(Mutex::new(Model::default()));
        let engine = spy.inner().clone();
        let tracked = model.clone();
        spy.interleave(move |seen| interleave(&tracked, engine.as_ref(), seen));
        Interleaving { spy, model }
    }

    /// The spy the engine's database runs on.
    pub(super) fn spy(&self) -> &Arc<Spy> {
        &self.spy
    }

    /// The adapter a peer runs on: the engine's own, past the spy, so the peer's calls are
    /// neither recorded nor interleaved.
    pub(super) fn peer(&self) -> Arc<dyn Adapter> {
        self.spy.inner().clone()
    }

    /// Runs `write` once, before the next upsert reaches the engine; an error it returns fails
    /// the upsert.
    pub(super) fn before_upsert(&self, write: Write) {
        self.model().before_upsert = Some(write);
    }

    /// Runs `write` once, after the next rollback that leaves no transaction open.
    pub(super) fn after_rollback(&self, write: Write) {
        self.model().after_rollback = Some(write);
    }

    /// Runs `after` after every find from now on.
    pub(super) fn after_find(&self, after: impl Fn(&[Read]) -> Option<Write> + Send + Sync + 'static) {
        self.model().after_find = Some(Arc::new(after));
    }

    /// Runs the transaction callbacks without a transaction from now on, as a standalone
    /// MongoDB server does: every write is stored as it runs, and nothing is rolled back.
    pub(super) fn standalone(&self) {
        self.spy.strategy(TransactionStrategy::Direct);
    }

    /// The finds run so far.
    pub(super) fn reads(&self) -> Vec<Read> {
        self.model().reads.clone()
    }

    /// Forgets the finds run so far.
    pub(super) fn forget_reads(&self) {
        let mut model = self.model();
        model.reads.clear();
        model.opened = 0;
    }

    /// How many upserts reached the engine.
    pub(super) fn upserts(&self) -> usize {
        self.model().upserts
    }

    /// Runs a concurrent write to the row of `id` under `tenant`: at once, or once the open
    /// transaction ends when it read the row for update.
    pub(super) async fn concurrently(&self, collection: &str, id: &str, tenant: Value, write: Write) -> Result<()> {
        if self.holds(collection, id, &tenant) {
            self.model().blocked.push(write);
            return Ok(());
        }
        write.await
    }

    fn holds(&self, collection: &str, id: &str, tenant: &Value) -> bool {
        if !self.spy.inner().in_transaction() {
            return false;
        }
        let tenant = to_text(tenant);
        let model = self.model();
        model.reads.iter().skip(model.opened).any(|read| {
            read.locked
                && read.collection == collection
                && to_text(&read.tenant) == tenant
                && read.found.iter().any(|found| found == id)
        })
    }

    fn model(&self) -> MutexGuard<'_, Model> {
        self.model.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The work the engine gives `seen`, tracking the finds and transactions as it goes.
fn interleave(model: &Mutex<Model>, engine: &dyn Adapter, seen: &Seen<'_>) -> Option<Write> {
    let mut tracked = model.lock().unwrap_or_else(PoisonError::into_inner);
    match (seen.method, seen.stage) {
        ("startTransaction", Stage::Before) => {
            if !engine.in_transaction() {
                tracked.opened = tracked.reads.len();
            }
            None
        }
        ("find", Stage::After) => {
            let transaction = engine.in_transaction();
            let found: Vec<String> = seen.found.iter().map(|document| document.id().to_owned()).collect();
            tracked.reads.push(Read {
                collection: seen.name.unwrap_or_default().to_owned(),
                ids: if names_sequences(seen.queries) { found.clone() } else { requested(seen.queries) },
                found,
                tenant: engine.tenant(),
                locked: seen.for_update && transaction,
                locking: seen.for_update,
                transaction,
            });
            let after = tracked.after_find.clone()?;
            let reads = tracked.reads.clone();
            drop(tracked);
            after(&reads)
        }
        ("upsertDocument" | "upsertDocuments", Stage::Before) => {
            tracked.upserts += 1;
            tracked.before_upsert.take()
        }
        ("commitTransaction", Stage::After) => release(&mut tracked, engine),
        ("rollbackTransaction", Stage::After) => {
            let after = if engine.in_transaction() { None } else { tracked.after_rollback.take() };
            let released = release(&mut tracked, engine);
            match (after, released) {
                (Some(after), Some(released)) => Some(Box::pin(async move {
                    after.await?;
                    released.await
                })),
                (after, released) => after.or(released),
            }
        }
        _ => None,
    }
}

/// The writes held until the open transaction ended, once none is open.
fn release(model: &mut Model, engine: &dyn Adapter) -> Option<Write> {
    if engine.in_transaction() || model.blocked.is_empty() {
        return None;
    }
    let blocked = std::mem::take(&mut model.blocked);
    Some(Box::pin(async move {
        for write in blocked {
            write.await?;
        }
        Ok(())
    }))
}

/// Whether `queries` ask for documents by sequence.
fn names_sequences(queries: &[Query]) -> bool {
    queries.iter().any(|query| query.method() == Method::Equal && matches!(query.attribute(), "$sequence" | "_id"))
}

/// The document ids `queries` ask for: the string values of their `equal` queries on `$id` or
/// `_uid`.
fn requested(queries: &[Query]) -> Vec<String> {
    queries
        .iter()
        .filter(|query| query.method() == Method::Equal && matches!(query.attribute(), "$id" | "_uid"))
        .flat_map(|query| {
            query.values().values().filter_map(|value| match value {
                utopia_query::Value::Str(id) => id.as_str().map(str::to_owned),
                _ => None,
            })
        })
        .collect()
}

/// A database over the engine, its peer over the engine's connection, and `players`.
pub(super) struct Race {
    pub(super) database: Database,
    pub(super) engine: Interleaving,
    pub(super) peer: Database,
}

/// The upsert both entry points run: `upsertDocuments()` of one document, or
/// `upsertDocument()`.
#[derive(Debug, Clone, Copy)]
pub(super) enum Upsert {
    Documents,
    Document,
}

impl Upsert {
    /// Both.
    pub(super) const ALL: [Upsert; 2] = [Upsert::Documents, Upsert::Document];

    /// Upserts `document` into `collection`.
    pub(super) async fn run(self, database: &Database, collection: &str, document: Document) -> Result<()> {
        match self {
            Upsert::Documents => {
                database.upsert_documents(collection, vec![document], BATCH_SIZE, None, None).await.map(drop)
            }
            Upsert::Document => database.upsert_document(collection, document).await.map(drop),
        }
    }
}

/// A database over a new engine with `players` (`score`, `status`), its peer, and the engine.
///
/// PHP: `UpsertRaceTest::database()`.
pub(super) async fn race(tenant_per_document: bool) -> Race {
    let engine = Interleaving::sqlite().await;
    let namespace = format!("upsert_race_{}", crate::id::unique().expect("an id"));
    let database = connect(engine.spy().clone(), &namespace, tenant_per_document);
    database.create(None).await.expect("the database is created");
    let any = Role::any();
    let players = Collection::create(
        PLAYERS,
        PLAYERS,
        vec![Attribute::integer("score"), Attribute::string("status", 32)],
        Vec::new(),
        Some(vec![Permission::create(&any), Permission::read(&any), Permission::update(&any)]),
        false,
        Array::new(),
    )
    .expect("a collection");
    database.create_collection(players).await.expect("the collection is created");
    let peer = peer(&engine, &database);
    Race { database, engine, peer }
}

/// A database of the engine's peer, set as `database` is.
///
/// The peer shares the engine's connection, so its settings too: its write hooks are the
/// ones registered on `database`, and its authorization is `database`'s.
pub(super) fn peer(engine: &Interleaving, database: &Database) -> Database {
    let peer = connect(engine.peer(), &database.namespace(), database.tenant_per_document());
    peer.set_authorization(database.authorization());
    peer
}

/// A database over `adapter`, without a cache.
///
/// PHP: `UpsertRaceTest::connect()`.
pub(super) fn connect(adapter: Arc<dyn Adapter>, namespace: &str, tenant_per_document: bool) -> Database {
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let database = Database::new(adapter, cache);
    database.set_database("race").set_namespace(namespace);
    database.set_authorization(Arc::new(Authorization::new(true)));
    if tenant_per_document {
        database.set_shared_tables(true).set_tenant(Value::Null).set_tenant_per_document(true);
    }
    database
}

/// A string value.
pub(super) fn string(text: &str) -> Value {
    Value::Str(Str::from(text))
}

/// A document of `pairs`.
pub(super) fn document(pairs: Vec<(&str, Value)>) -> Document {
    Document::from_pairs(pairs).expect("a document")
}

/// A player of `id` with `score`, leaving its status out.
pub(super) fn player(id: &str, score: i64) -> Document {
    document(vec![("$id", string(id)), ("score", Value::Int(score))])
}

/// Stores an active player of score 1 per id.
///
/// PHP: `UpsertRaceTest::seed()`.
pub(super) async fn seed(database: &Database, ids: &[&str]) {
    for id in ids {
        let document = document(vec![("$id", string(id)), ("score", Value::Int(1)), ("status", string("active"))]);
        database.create_document(PLAYERS, document).await.expect("seeded");
    }
}

/// The peer's update of the player of `id` to `banned`.
///
/// PHP: `UpsertRaceTest::ban()`.
pub(super) fn ban(peer: &Database, id: &str) -> Write {
    let (peer, id) = (peer.clone(), id.to_owned());
    Box::pin(
        async move { peer.update_document(PLAYERS, &id, document(vec![("status", string("banned"))])).await.map(drop) },
    )
}

/// Runs `write` once, right after the first read of `players` that locks nothing: the
/// upsert's existence read. The flag returned says whether it ran.
///
/// PHP: `UpsertRaceTest::afterExistenceRead()`.
pub(super) fn after_existence_read(
    engine: &Interleaving,
    write: impl FnOnce() -> Write + Send + 'static,
) -> Arc<AtomicBool> {
    let fired = Arc::new(AtomicBool::new(false));
    let flag = fired.clone();
    let pending = Mutex::new(Some(write));
    engine.after_find(move |reads| {
        let read = reads.last()?;
        if read.collection != PLAYERS || read.locked {
            return None;
        }
        let write = pending.lock().unwrap_or_else(PoisonError::into_inner).take()?;
        flag.store(true, Ordering::SeqCst);
        Some(write())
    });
    fired
}

/// The stored score and status of the player of `id`, read under `tenant` when given.
pub(super) async fn stored(database: &Database, id: &str, tenant: Option<i64>) -> (Option<i64>, Option<String>) {
    let read = database.get_document(PLAYERS, id, Vec::new(), false);
    let document = match tenant {
        Some(tenant) => database.with_tenant(Value::Int(tenant), read).await,
        None => read.await,
    }
    .expect("the player is read");
    let score = match document.get("score") {
        Some(Value::Int(score)) => Some(*score),
        _ => None,
    };
    (score, document.get("status").and_then(as_str).map(str::to_owned))
}

/// Asserts the player of `id` is stored with `score` and `status`.
///
/// PHP: `UpsertRaceTest::assertStored()`.
pub(super) async fn assert_stored(
    database: &Database,
    id: &str,
    score: i64,
    status: &str,
    tenant: Option<i64>,
    context: &str,
) {
    let (stored_score, stored_status) = stored(database, id, tenant).await;
    assert_eq!(stored_score, Some(score), "{context}: the upsert writes the score it was given to {id}");
    assert_eq!(
        stored_status.as_deref(),
        Some(status),
        "{context}: the status of {id} is the one written last, never reverted by a merge onto a stale read"
    );
}

/// Whether each read of `players` locked, and the ids it asked for.
///
/// PHP: `UpsertRaceTest::reads()`.
pub(super) fn reads(engine: &Interleaving) -> Vec<(bool, Vec<String>)> {
    players(engine).map(|read| (read.locked, read.ids)).collect()
}

/// Whether each read of `players` ran in a transaction, and whether it locked.
///
/// PHP: `UpsertRaceTest::transactions()`.
pub(super) fn transactions(engine: &Interleaving) -> Vec<(bool, bool)> {
    players(engine).map(|read| (read.transaction, read.locked)).collect()
}

/// The ids each locking read of `players` asked for.
///
/// PHP: `UpsertRaceTest::locked()`.
pub(super) fn locked(engine: &Interleaving) -> Vec<Vec<String>> {
    players(engine).filter(|read| read.locked).map(|read| read.ids).collect()
}

/// The ids each read of `players` that locked nothing asked for.
///
/// PHP: `UpsertRaceTest::unlocked()`.
pub(super) fn unlocked(engine: &Interleaving) -> Vec<Vec<String>> {
    players(engine).filter(|read| !read.locked).map(|read| read.ids).collect()
}

/// The tenant and ids of each locking read of `players`, sorted.
///
/// PHP: `UpsertRaceTest::lockedByTenant()`.
pub(super) fn locked_by_tenant(engine: &Interleaving) -> Vec<(String, Vec<String>)> {
    let mut reads: Vec<(String, Vec<String>)> =
        players(engine).filter(|read| read.locked).map(|read| (to_text(&read.tenant), read.ids)).collect();
    reads.sort();
    reads
}

fn players(engine: &Interleaving) -> impl Iterator<Item = Read> {
    engine.reads().into_iter().filter(|read| read.collection == PLAYERS)
}
