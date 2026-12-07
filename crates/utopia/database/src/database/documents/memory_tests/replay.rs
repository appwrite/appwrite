//! A read that loses its connection runs again once on a database that replays reads
//! (`Database::set_replay_reads`, PHP's `DedicatedPool::attempt()` for a read), and a write
//! never does.

use std::sync::Arc;

use super::s;
use crate::adapter::sql::driver::error as driver_error;
use crate::attribute::Attribute;
use crate::database::Database;
use crate::database::testing::{Call, Reply, block_on};
use crate::database::testing_intercepted::{Intercepted, memory_database};
use crate::database::testing_memory::{collection, doc};
use crate::permission::{Permission, PermissionType};
use crate::query::Query;
use crate::role::Role;

const NOTES: &str = "notes";

/// MySQL's `2006 MySQL server has gone away`, as a proxy that closed an idle connection leaves it.
fn gone_away() -> crate::Error {
    driver_error("HY000", Some(2006), "MySQL server has gone away")
}

/// A database over Memory holding one note, its `method` calls on the notes answered with
/// `failures` lost connections before they run on Memory.
async fn notes(adapter: &Arc<Intercepted>, replay: bool, method: &'static str, failures: usize) -> Database {
    let namespace = format!("replay_{}", crate::id::unique().unwrap());
    let db = memory_database(adapter.clone(), &namespace).await;
    let any = Role::any();
    let attributes = vec![Attribute::integer("stars")];
    collection(&db, NOTES, attributes, vec![Permission::create(&any), Permission::read(&any)], false).await;
    db.create_document(NOTES, doc(vec![("$id", s("note")), ("stars", crate::value::Value::Int(3))])).await.unwrap();
    db.set_replay_reads(replay);
    let left = Arc::new(std::sync::Mutex::new(failures));
    adapter.on(move |call| {
        let on_notes = match call {
            Call::GetDocument { collection, .. }
            | Call::Find { collection, .. }
            | Call::Count { collection, .. }
            | Call::Sum { collection, .. }
            | Call::CreateDocument { collection, .. }
            | Call::CreateDocuments { collection, .. } => collection.id() == NOTES,
            _ => false,
        };
        let failing = on_notes && call.method().starts_with(method) && {
            let mut left = left.lock().unwrap();
            let failing = *left > 0;
            *left = left.saturating_sub(1);
            failing
        };
        failing.then(|| Reply::Error(gone_away()))
    });
    adapter.clear_calls();
    db
}

#[test]
fn a_read_that_loses_its_connection_runs_again_once() {
    block_on(async {
        let adapter = Intercepted::new();
        let db = notes(&adapter, true, "getDocument", 1).await;
        let note = db.get_document(NOTES, "note", Vec::new(), false).await.unwrap();
        assert_eq!(note.id(), "note");
        let reads = adapter
            .calls_of("getDocument")
            .iter()
            .filter(|c| matches!(c, Call::GetDocument { collection, .. } if collection.id() == NOTES))
            .count();
        assert_eq!(reads, 2, "the lost read, then its replay");

        let db = notes(&adapter, true, "find", 1).await;
        let found = db.find(NOTES, vec![Query::equal("stars", [3i64])], PermissionType::Read).await;
        assert_eq!(found.unwrap().len(), 1);
        assert_eq!(adapter.count("find"), 2);

        let db = notes(&adapter, true, "count", 1).await;
        assert_eq!(db.count(NOTES, Vec::new(), None).await.unwrap(), 1);
        assert_eq!(adapter.count("count"), 2);

        let db = notes(&adapter, true, "sum", 1).await;
        assert_eq!(db.sum(NOTES, "stars", Vec::new(), None).await.unwrap(), crate::value::Value::Int(3));
        assert_eq!(adapter.count("sum"), 2);
    });
}

#[test]
fn a_read_is_run_again_once_only() {
    block_on(async {
        let adapter = Intercepted::new();
        let db = notes(&adapter, true, "count", 2).await;
        let error = db.count(NOTES, Vec::new(), None).await.unwrap_err();
        assert!(crate::connection::is_lost(&error), "{error}");
        assert_eq!(adapter.count("count"), 2);
    });
}

#[test]
fn a_database_that_does_not_replay_fails_the_read() {
    block_on(async {
        let adapter = Intercepted::new();
        let db = notes(&adapter, false, "count", 1).await;
        assert!(!Database::replays_reads(&db));
        let error = db.count(NOTES, Vec::new(), None).await.unwrap_err();
        assert!(crate::connection::is_lost(&error), "{error}");
        assert_eq!(adapter.count("count"), 1);
    });
}

/// A write is never run again by the replay: the calls of a write that loses its connection are
/// the same whether the database replays reads or not (the transaction it runs in is rolled
/// back and run again on its own, as `withTransaction()` does, before anything was committed).
#[test]
fn a_write_that_loses_its_connection_is_not_replayed() {
    block_on(async {
        let mut calls = Vec::new();
        for replay in [false, true] {
            let adapter = Intercepted::new();
            let db = notes(&adapter, replay, "createDocument", 1).await;
            db.create_document(NOTES, doc(vec![("$id", s("other"))])).await.unwrap();
            calls.push(adapter.calls().iter().map(|c| c.method()).collect::<Vec<_>>());
        }
        assert_eq!(calls[0], calls[1]);
        assert_eq!(calls[1].iter().filter(|m| **m == "createDocument").count(), 2, "{:?}", calls[1]);
    });
}

/// A read inside a transaction is not replayed: its statements belong to the connection that
/// held the transaction. The calls are the same whether the database replays reads or not (the
/// transaction is rolled back and run again on its own, as `withTransaction()` does).
#[test]
fn a_read_in_a_transaction_is_not_replayed() {
    block_on(async {
        let mut calls = Vec::new();
        for replay in [false, true] {
            let adapter = Intercepted::new();
            let db = notes(&adapter, replay, "count", 1).await;
            let counted = db.with_transaction(|| db.count(NOTES, Vec::new(), None)).await;
            assert_eq!(counted.unwrap(), 1);
            calls.push(adapter.calls().iter().map(|c| c.method()).collect::<Vec<_>>());
        }
        assert_eq!(calls[0], calls[1]);
        let rolled_back = calls[1].iter().position(|m| *m == "rollbackTransaction");
        let first_count = calls[1].iter().position(|m| *m == "count");
        assert!(first_count < rolled_back, "the lost count ended its transaction: {:?}", calls[1]);
    });
}

#[test]
fn a_read_that_fails_otherwise_is_not_run_again() {
    block_on(async {
        let adapter = Intercepted::new();
        let db = notes(&adapter, true, "count", 0).await;
        adapter.on(|call| {
            (call.method() == "count")
                .then(|| Reply::Error(driver_error("42000", Some(1064), "You have an error in your SQL syntax")))
        });
        assert!(db.count(NOTES, Vec::new(), None).await.is_err());
        assert_eq!(adapter.count("count"), 1);
    });
}
