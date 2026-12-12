use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use super::{COLLECTION, Hook, block_on, fixture_on, memory, seed};
use crate::adapter::Adapter;
use crate::adapter::memory::Memory;
use crate::attribute::Attribute;
use crate::capability::Capability;
use crate::collection::Collection;
use crate::database::Database;
use crate::database::spy::{Spy, Stage};
use crate::document::Document;
use crate::error::{Error, Kind, Result};
use crate::event::{Domain, Event};
use crate::filter::Codec;
use crate::hook::{Lifecycle, Preimages};
use crate::mirror::Mirror;
use crate::permission::Permission;
use crate::preimage::Preimage;
use crate::query::Query;
use crate::relationship::{Relationship, RelationshipDeleteAction};
use crate::role::Role;
use crate::validator::authorization::Authorization;
use crate::value::{self, Array, Value};

#[derive(Default)]
struct PreimageRecorder {
    captured: Mutex<Vec<Preimage>>,
}

impl PreimageRecorder {
    fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn captured(&self) -> Vec<Preimage> {
        self.captured.lock().unwrap().clone()
    }

    fn clear(&self) {
        self.captured.lock().unwrap().clear();
    }

    fn names(&self) -> Vec<String> {
        self.captured()
            .into_iter()
            .map(|p| format!("{}/{}{}", p.collection, p.id, if p.existed() { "" } else { ":absent" }))
            .collect()
    }
}

#[async_trait]
impl Preimages for PreimageRecorder {
    async fn capture(&self, preimage: Preimage) -> Result<()> {
        self.captured.lock().unwrap().push(preimage);
        Ok(())
    }
}

struct FailingPreimage {
    error: Error,
    calls: AtomicUsize,
}

impl FailingPreimage {
    fn new(error: Error) -> Arc<Self> {
        Arc::new(Self { error, calls: AtomicUsize::new(0) })
    }
}

#[async_trait]
impl Preimages for FailingPreimage {
    async fn capture(&self, _preimage: Preimage) -> Result<()> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Err(self.error.clone())
    }
}

#[derive(Default)]
struct DualRecorder {
    events: Mutex<Vec<Event>>,
    preimages: Mutex<Vec<Preimage>>,
}

#[async_trait]
impl Lifecycle for DualRecorder {
    async fn handle(&self, event: &Domain) -> Result<()> {
        self.events.lock().unwrap().push(event.event());
        Ok(())
    }
}

#[async_trait]
impl Preimages for DualRecorder {
    async fn capture(&self, preimage: Preimage) -> Result<()> {
        self.preimages.lock().unwrap().push(preimage);
        Ok(())
    }
}

struct UppercaseFilter;

impl Codec for UppercaseFilter {
    fn name(&self) -> &str {
        "uppercase"
    }

    fn encode(&self, value: Value) -> Result<Value> {
        match value {
            Value::Str(s) => Ok(value::string(&*s.as_str().unwrap_or_default().to_uppercase())),
            other => Ok(other),
        }
    }

    fn decode(&self, value: Value) -> Result<Value> {
        match value {
            Value::Str(s) => Ok(value::string(&*s.as_str().unwrap_or_default().to_lowercase())),
            other => Ok(other),
        }
    }
}

fn doc(pairs: impl IntoIterator<Item = (&'static str, Value)>) -> Document {
    Document::from_pairs(pairs).unwrap()
}

fn title_of(preimage: &Preimage) -> Option<String> {
    preimage.before.as_ref().and_then(|d| d.get("title").map(value::to_text))
}

fn views_of(preimage: &Preimage) -> Option<i64> {
    preimage.before.as_ref().and_then(|d| match d.get("views") {
        Some(Value::Int(i)) => Some(*i),
        _ => None,
    })
}

#[test]
fn single_writes_give_locked_rows() {
    block_on(async {
        let db = memory().await;
        seed(&db, &["a", "b"]).await;

        let recorder = PreimageRecorder::new();
        db.add_hook(Hook::preimages(recorder.clone())).unwrap();

        db.update_document(COLLECTION, "a", doc([("title", value::string("changed"))])).await.unwrap();
        db.increase_document_attribute(COLLECTION, "a", "views", Value::Int(5), None).await.unwrap();
        db.decrease_document_attribute(COLLECTION, "a", "views", Value::Int(2), None).await.unwrap();
        db.delete_document(COLLECTION, "b").await.unwrap();

        let captured = recorder.captured();
        assert_eq!(recorder.names(), vec!["posts/a", "posts/a", "posts/a", "posts/b"]);
        assert_eq!(title_of(&captured[0]).as_deref(), Some("a"));
        assert_eq!(views_of(&captured[0]), Some(1));
        assert_eq!(title_of(&captured[1]).as_deref(), Some("changed"));
        assert_eq!(views_of(&captured[1]), Some(1));
        assert_eq!(views_of(&captured[2]), Some(6));
        assert_eq!(title_of(&captured[3]).as_deref(), Some("b"));
        assert!(captured.iter().all(|p| p.confirmed && p.existed()));
    });
}

#[test]
fn creates_give_absent_preimage_with_sequence() {
    block_on(async {
        let db = memory().await;
        let recorder = PreimageRecorder::new();
        db.add_hook(Hook::preimages(recorder.clone())).unwrap();

        let created = db
            .create_document(
                COLLECTION,
                doc([("$id", value::string("c")), ("title", value::string("c")), ("views", Value::Int(1))]),
            )
            .await
            .unwrap();

        let captured = recorder.captured();
        assert_eq!(captured.len(), 1);
        assert_eq!(captured[0].collection, COLLECTION);
        assert_eq!(captured[0].id, "c");
        assert!(!captured[0].existed());
        assert!(captured[0].before.is_none());
        assert_eq!(captured[0].sequence.as_ref(), created.sequence());
        assert!(captured[0].confirmed);
    });
}

#[test]
fn duplicate_create_refused_gives_nothing() {
    block_on(async {
        let db = memory().await;
        seed(&db, &["a"]).await;
        let recorder = PreimageRecorder::new();
        db.add_hook(Hook::preimages(recorder.clone())).unwrap();

        let err = db
            .create_document(
                COLLECTION,
                doc([("$id", value::string("a")), ("title", value::string("dup")), ("views", Value::Int(1))]),
            )
            .await
            .unwrap_err();
        assert!(err.is_a(Kind::Duplicate));
        assert!(recorder.captured().is_empty());
    });
}

#[test]
fn batch_create_and_create_prepared_capture_sequences_without_mutating_caller_docs() {
    block_on(async {
        let db = memory().await;
        let recorder = PreimageRecorder::new();
        db.add_hook(Hook::preimages(recorder.clone())).unwrap();

        let docs = vec![
            doc([("$id", value::string("b1")), ("title", value::string("b1")), ("views", Value::Int(1))]),
            doc([("$id", value::string("b2")), ("title", value::string("b2")), ("views", Value::Int(2))]),
        ];
        let count = db.create_documents(COLLECTION, docs, 10, None).await.unwrap();
        assert_eq!(count, 2);

        let captured = recorder.captured();
        assert_eq!(recorder.names(), vec!["posts/b1:absent", "posts/b2:absent"]);
        assert!(captured[0].sequence.is_some());
        assert!(captured[1].sequence.is_some());
        assert_ne!(captured[0].sequence, captured[1].sequence);

        recorder.clear();
        let col = db.get_collection(COLLECTION).await.unwrap();
        let p1 = db
            .prepare_create(
                &col,
                doc([("$id", value::string("p1")), ("title", value::string("p1")), ("views", Value::Int(3))]),
            )
            .await
            .unwrap();
        db.create_prepared(vec![(col, p1)]).await.unwrap();
        assert_eq!(recorder.names(), vec!["posts/p1:absent"]);
        assert!(recorder.captured()[0].sequence.is_some());
    });
}

#[test]
fn ignoring_duplicates_captures_only_inserted_documents() {
    block_on(async {
        let db = memory().await;
        seed(&db, &["a"]).await;
        let recorder = PreimageRecorder::new();
        db.add_hook(Hook::preimages(recorder.clone())).unwrap();

        let count = db
            .ignore_duplicates(db.create_documents(
                COLLECTION,
                vec![
                    doc([("$id", value::string("a")), ("title", value::string("dup")), ("views", Value::Int(1))]),
                    doc([("$id", value::string("b")), ("title", value::string("new")), ("views", Value::Int(2))]),
                ],
                10,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(count, 1);

        let stored_a = db.get_document(COLLECTION, "a", Vec::new(), false).await.unwrap();
        let stored_b = db.get_document(COLLECTION, "b", Vec::new(), false).await.unwrap();
        assert_eq!(stored_a.get("title").map(value::to_text).as_deref(), Some("a"));
        assert_eq!(stored_b.get("title").map(value::to_text).as_deref(), Some("new"));

        let captured = recorder.captured();
        assert_eq!(captured.len(), 1);
        assert_eq!(captured[0].collection, COLLECTION);
        assert_eq!(captured[0].id, "b");
        assert!(!captured[0].existed());
        assert!(captured[0].before.is_none());
        assert_eq!(captured[0].sequence.as_ref(), stored_b.sequence());

        // A batch containing only duplicates captures no preimages.
        recorder.clear();
        let dup_count = db
            .ignore_duplicates(db.create_documents(
                COLLECTION,
                vec![
                    doc([("$id", value::string("a")), ("title", value::string("dup1")), ("views", Value::Int(1))]),
                    doc([("$id", value::string("b")), ("title", value::string("dup2")), ("views", Value::Int(2))]),
                ],
                10,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(dup_count, 0);
        assert!(recorder.captured().is_empty());
    });
}

#[test]
fn locked_read_captures_only_unprojected_unjoined_existing_non_metadata() {
    block_on(async {
        let db = memory().await;
        seed(&db, &["a"]).await;
        let recorder = PreimageRecorder::new();
        db.add_hook(Hook::preimages(recorder.clone())).unwrap();

        // Outside a transaction/invalidation scope: nothing.
        db.get_document(COLLECTION, "a", Vec::new(), true).await.unwrap();
        assert!(recorder.captured().is_empty());

        db.with_transaction(|| async {
            // Projected locked read: excluded.
            db.get_document(COLLECTION, "a", vec![Query::select(["title"])], true).await.unwrap();
            // Missing document locked read: excluded.
            db.get_document(COLLECTION, "missing", Vec::new(), true).await.unwrap();
            // Metadata locked read: excluded.
            db.get_document(crate::database::METADATA, COLLECTION, Vec::new(), true).await.unwrap();
            // Plain locked read: captured on commit.
            db.get_document(COLLECTION, "a", Vec::new(), true).await.unwrap();
            assert!(recorder.captured().is_empty());
            Ok(())
        })
        .await
        .unwrap();

        assert_eq!(recorder.names(), vec!["posts/a"]);
        assert_eq!(title_of(&recorder.captured()[0]).as_deref(), Some("a"));
    });
}

#[test]
fn batch_update_and_delete_lock_in_sequence_order_and_only_with_hook() {
    block_on(async {
        let inner = Arc::new(Memory::new());
        let spy = Spy::new(inner);
        let db = fixture_on(spy.clone(), Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)))).await;
        seed(&db, &["c", "a", "b", "d"]).await;

        // Without hook registered: no extra for_update reads in batch update.
        let for_update_reads = Arc::new(AtomicUsize::new(0));
        {
            let counter = for_update_reads.clone();
            spy.intercept(move |seen| {
                if seen.stage == Stage::Before
                    && seen.method == "getDocument"
                    && seen.for_update
                    && seen.name == Some(COLLECTION)
                {
                    counter.fetch_add(1, Ordering::SeqCst);
                }
                Ok(())
            });
        }
        db.update_documents(
            COLLECTION,
            doc([("views", Value::Int(2))]),
            vec![Query::equal("$id", ["b", "c", "a"])],
            10,
            None,
        )
        .await
        .unwrap();
        assert_eq!(for_update_reads.load(Ordering::SeqCst), 0);

        // With hook registered: re-reads in sequence order ("c", "a", "b").
        let recorder = PreimageRecorder::new();
        db.add_hook(Hook::preimages(recorder.clone())).unwrap();
        db.update_documents(
            COLLECTION,
            doc([("title", value::string("changed"))]),
            vec![Query::equal("$id", ["b", "c", "a"])],
            10,
            None,
        )
        .await
        .unwrap();
        assert_eq!(for_update_reads.load(Ordering::SeqCst), 3);
        assert_eq!(recorder.names(), vec!["posts/c", "posts/a", "posts/b"]);

        recorder.clear();
        db.delete_documents(COLLECTION, vec![Query::equal("$id", ["d", "a"])], 10, None).await.unwrap();
        assert_eq!(recorder.names(), vec!["posts/a", "posts/d"]);
        assert_eq!(title_of(&recorder.captured()[0]).as_deref(), Some("changed"));
        assert_eq!(title_of(&recorder.captured()[1]).as_deref(), Some("d"));
    });
}

#[test]
fn batch_excludes_missing_or_replaced_rows_after_discovery() {
    block_on(async {
        let inner = Arc::new(Memory::new());
        let spy = Spy::new(inner);
        let db = fixture_on(spy.clone(), Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)))).await;
        seed(&db, &["a", "b"]).await;

        let recorder = PreimageRecorder::new();
        db.add_hook(Hook::preimages(recorder.clone())).unwrap();

        // Simulate row "a" being deleted and row "b" being replaced (delete + recreate -> new sequence)
        // right before captureBatchPreimages locks them.
        let col = db.get_collection(COLLECTION).await.unwrap();
        let adapter = db.inner.adapter.clone();
        let mutated = Arc::new(AtomicUsize::new(0));
        spy.intercept(move |seen| {
            if seen.stage == Stage::Before
                && seen.method == "getDocument"
                && seen.for_update
                && seen.name == Some(COLLECTION)
                && mutated.fetch_add(1, Ordering::SeqCst) == 0
            {
                let col = col.clone();
                let adapter = adapter.clone();
                std::thread::spawn(move || {
                    block_on(async move {
                        adapter.delete_document(&col, "a").await.unwrap();
                        adapter.delete_document(&col, "b").await.unwrap();
                        let replacement = doc([
                            ("$id", value::string("b")),
                            ("title", value::string("replaced")),
                            ("views", Value::Int(99)),
                        ]);
                        adapter.create_document(&col, replacement).await.unwrap();
                    });
                })
                .join()
                .unwrap();
            }
            Ok(())
        });

        db.update_documents(
            COLLECTION,
            doc([("title", value::string("updated"))]),
            vec![Query::equal("$id", ["a", "b"])],
            10,
            None,
        )
        .await
        .unwrap();
        assert!(recorder.captured().is_empty());
    });
}

#[test]
fn transaction_commit_rollback_savepoint_retry_unconfirmed_and_caller_managed() {
    block_on(async {
        let inner = Arc::new(Memory::new());
        let spy = Spy::new(inner);
        spy.support(Capability::TransactionNested);
        spy.support(Capability::TransactionRetries);
        let db = fixture_on(spy.clone(), Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)))).await;
        seed(&db, &["a", "b"]).await;

        let recorder = PreimageRecorder::new();
        db.add_hook(Hook::preimages(recorder.clone())).unwrap();

        // 1. Nothing before outermost transaction commits; confirmed = true on commit.
        db.with_transaction(|| async {
            db.update_document(COLLECTION, "a", doc([("title", value::string("tx1"))])).await?;
            assert!(recorder.captured().is_empty());
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(recorder.names(), vec!["posts/a"]);
        assert!(recorder.captured()[0].confirmed);
        recorder.clear();

        // 2. Ordinary rollback discards preimages.
        let err = db
            .with_transaction(|| async {
                db.update_document(COLLECTION, "a", doc([("title", value::string("rolled_back"))])).await?;
                Err::<(), _>(Error::database("abort"))
            })
            .await
            .unwrap_err();
        assert_eq!(err.message(), "abort");
        assert!(recorder.captured().is_empty());

        // 3. Savepoint rollback discards only entries after savepoint.
        db.with_transaction(|| async {
            db.update_document(COLLECTION, "a", doc([("title", value::string("kept"))])).await?;
            let _ = db
                .with_savepoint(
                    || async {
                        db.update_document(COLLECTION, "b", doc([("title", value::string("discarded"))])).await?;
                        Err::<(), _>(Error::database("sp_fail"))
                    },
                    |_| async { Ok(()) },
                )
                .await?;
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(recorder.names(), vec!["posts/a"]);
        recorder.clear();

        // 4. Failed transaction retry discards entries from failed attempt.
        let attempt = Arc::new(AtomicUsize::new(0));
        db.with_transaction(|| {
            let attempt = attempt.clone();
            let db = db.clone();
            async move {
                let n = attempt.fetch_add(1, Ordering::SeqCst);
                if n == 0 {
                    db.update_document(COLLECTION, "a", doc([("title", value::string("retry_fail"))])).await?;
                    return Err(Error::new(Kind::Transaction, "deadlock"));
                }
                db.update_document(COLLECTION, "b", doc([("title", value::string("retry_ok"))])).await?;
                Ok(())
            }
        })
        .await
        .unwrap();
        assert_eq!(attempt.load(Ordering::SeqCst), 2);
        assert_eq!(recorder.names(), vec!["posts/b"]);
        recorder.clear();

        // 5. Unconfirmed commit dispatches with confirmed = false.
        {
            let fail_commit = Arc::new(AtomicUsize::new(0));
            spy.intercept(move |seen| {
                if seen.stage == Stage::Before
                    && seen.method == "commitTransaction"
                    && fail_commit.fetch_add(1, Ordering::SeqCst) == 1
                {
                    return Err(Error::unconfirmed("lost connection on commit"));
                }
                Ok(())
            });
        }
        let err = db
            .with_transaction(|| async {
                db.update_document(COLLECTION, "a", doc([("title", value::string("unconfirmed"))])).await?;
                Ok(())
            })
            .await
            .unwrap_err();
        assert_eq!(err.kind(), Kind::Unconfirmed);
        assert_eq!(recorder.names(), vec!["posts/a"]);
        assert!(!recorder.captured()[0].confirmed);
        recorder.clear();

        // 6. Caller-managed active adapter transaction dispatches with confirmed = false on return.
        spy.release();
        spy.start_transaction().await.unwrap();
        db.update_document(COLLECTION, "a", doc([("title", value::string("caller_tx"))])).await.unwrap();
        assert_eq!(recorder.names(), vec!["posts/a"]);
        assert!(!recorder.captured()[0].confirmed);
        spy.commit_transaction().await.unwrap();
    });
}

#[test]
fn callback_failure_isolation_multiple_hooks_own_copies_and_removal() {
    block_on(async {
        let db = memory().await;
        seed(&db, &["a"]).await;

        let failing = FailingPreimage::new(Error::database("boom"));
        let first = PreimageRecorder::new();
        let second = PreimageRecorder::new();

        db.add_hook(Hook::preimages(first.clone())).unwrap();
        db.add_hook(Hook::preimages(failing.clone())).unwrap();
        db.add_hook(Hook::preimages(second.clone())).unwrap();
        // Duplicate registration of same instance is ignored.
        db.add_hook(Hook::preimages(first.clone())).unwrap();

        db.update_document(COLLECTION, "a", doc([("title", value::string("next"))])).await.unwrap();

        assert_eq!(failing.calls.load(Ordering::SeqCst), 1);
        assert_eq!(first.captured().len(), 1);
        assert_eq!(second.captured().len(), 1);

        // Removing by instance stops delivery to that instance only.
        db.remove_hook(&Hook::preimages(first.clone()));
        db.update_document(COLLECTION, "a", doc([("title", value::string("next2"))])).await.unwrap();
        assert_eq!(first.captured().len(), 1);
        assert_eq!(second.captured().len(), 2);

        // Removing by class removes remaining PreimageRecorder.
        db.remove_hook_class(std::any::type_name::<PreimageRecorder>());
        db.update_document(COLLECTION, "a", doc([("title", value::string("next3"))])).await.unwrap();
        assert_eq!(second.captured().len(), 2);
    });
}

#[test]
fn raw_encoded_representation_and_silent_still_captures() {
    block_on(async {
        let db = Database::with_filters(
            Arc::new(Memory::new()),
            Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))),
            vec![Arc::new(UppercaseFilter)],
        )
        .unwrap();
        db.set_authorization(Arc::new(Authorization::new(true)));
        db.set_database("hooks").set_namespace("raw_preimage_ns");
        db.create(None).await.unwrap();

        let any = Role::any();
        let col = Collection::create(
            "items",
            "",
            vec![Attribute::string("secret", 64).filters(["uppercase"])],
            Vec::new(),
            Some(vec![
                Permission::create(&any),
                Permission::read(&any),
                Permission::update(&any),
                Permission::delete(&any),
            ]),
            true,
            Array::new(),
        )
        .unwrap();
        db.create_collection(col).await.unwrap();
        db.create_document("items", doc([("$id", value::string("x")), ("secret", value::string("hello"))]))
            .await
            .unwrap();

        let recorder = PreimageRecorder::new();
        db.add_hook(Hook::preimages(recorder.clone())).unwrap();

        // silent() still captures preimages.
        db.silent(db.update_document("items", "x", doc([("secret", value::string("world"))]))).await.unwrap();

        let captured = recorder.captured();
        assert_eq!(captured.len(), 1);
        // Stored row is encoded ("HELLO"), not decoded ("hello").
        assert_eq!(captured[0].before.as_ref().unwrap().get("secret").map(value::to_text).as_deref(), Some("HELLO"));
    });
}

#[test]
fn tenant_per_document_and_shared_tables() {
    block_on(async {
        let adapter = Arc::new(Memory::new());
        adapter.set_shared_tables(true);
        adapter.set_tenant_per_document(true);
        let db = Database::new(adapter.clone(), Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))));
        db.set_authorization(Arc::new(Authorization::new(true)));
        db.set_database("tenant_db").set_namespace("tenant_ns");
        db.set_tenant(Value::Int(1));
        db.create(None).await.unwrap();

        let any = Role::any();
        let col = Collection::create(
            COLLECTION,
            "",
            vec![Attribute::string("title", 64)],
            Vec::new(),
            Some(vec![
                Permission::create(&any),
                Permission::read(&any),
                Permission::update(&any),
                Permission::delete(&any),
            ]),
            true,
            Array::new(),
        )
        .unwrap();
        db.create_collection(col).await.unwrap();

        let recorder = PreimageRecorder::new();
        db.add_hook(Hook::preimages(recorder.clone())).unwrap();

        // Document carries its own tenant 2 while adapter tenant is 1.
        db.create_document(
            COLLECTION,
            doc([("$id", value::string("d1")), ("$tenant", Value::Int(2)), ("title", value::string("t2"))]),
        )
        .await
        .unwrap();
        assert_eq!(recorder.captured()[0].tenant, Some(Value::Int(2)));

        recorder.clear();
        db.set_tenant(Value::Int(1));
        db.create_document(
            COLLECTION,
            doc([("$id", value::string("d1")), ("$tenant", Value::Int(1)), ("title", value::string("t1"))]),
        )
        .await
        .unwrap();
        recorder.clear();

        // Batch update under tenant 1 with select still captures only tenant 1's row.
        db.set_tenant(Value::Int(1));
        db.update_documents(
            COLLECTION,
            doc([("title", value::string("updated"))]),
            vec![Query::select(["title", "$tenant"]), Query::equal("$id", ["d1"])],
            10,
            None,
        )
        .await
        .unwrap();
        let captured = recorder.captured();
        assert_eq!(captured.len(), 1);
        assert_eq!(captured[0].tenant, Some(Value::Int(1)));
        assert_eq!(title_of(&captured[0]).as_deref(), Some("t1"));
    });
}

#[test]
fn mirror_registers_on_source_and_dispatches_once() {
    block_on(async {
        let source = memory().await;
        let destination = memory().await;
        let mirror = Mirror::new(source.clone(), Some(destination.clone()), Vec::new());

        let recorder = PreimageRecorder::new();
        let dual = Arc::new(DualRecorder::default());
        mirror.add_hook(Hook::preimages(recorder.clone())).unwrap();
        mirror.add_hook(Hook::lifecycle(dual.clone())).unwrap();
        mirror.add_hook(Hook::preimages(dual.clone())).unwrap();

        mirror
            .create_document(
                COLLECTION,
                doc([("$id", value::string("m1")), ("title", value::string("m1")), ("views", Value::Int(1))]),
            )
            .await
            .unwrap();
        mirror.update_document(COLLECTION, "m1", doc([("title", value::string("m2"))])).await.unwrap();

        assert_eq!(recorder.names(), vec!["posts/m1:absent", "posts/m1"]);
        assert_eq!(dual.preimages.lock().unwrap().len(), 2);
        let write_events = dual
            .events
            .lock()
            .unwrap()
            .iter()
            .filter(|e| matches!(e, Event::DocumentCreate | Event::DocumentUpdate))
            .count();
        assert_eq!(write_events, 2);

        mirror.remove_hook(&Hook::preimages(recorder.clone()));
        mirror.delete_document(COLLECTION, "m1").await.unwrap();
        assert_eq!(recorder.names().len(), 2);
        assert_eq!(dual.preimages.lock().unwrap().len(), 3);
    });
}

#[test]
fn cascade_deletes_and_updates_give_preimages() {
    block_on(async {
        let db = memory().await;
        db.add_hook(Hook::Relationships(Arc::new(crate::hook::relationships::Relationships::new(true)))).unwrap();
        let any = Role::any();
        let perms = Some(vec![
            Permission::create(&any),
            Permission::read(&any),
            Permission::update(&any),
            Permission::delete(&any),
        ]);
        let authors = Collection::create(
            "authors",
            "",
            vec![Attribute::string("name", 64)],
            Vec::new(),
            perms.clone(),
            true,
            Array::new(),
        )
        .unwrap();
        let books = Collection::create(
            "books",
            "",
            vec![Attribute::string("title", 64)],
            Vec::new(),
            perms,
            true,
            Array::new(),
        )
        .unwrap();
        db.create_collection(authors).await.unwrap();
        db.create_collection(books).await.unwrap();
        db.create_relationship(
            "authors",
            Relationship::one_to_many("books").key("books").two_way(false).on_delete(RelationshipDeleteAction::Cascade),
        )
        .await
        .unwrap();

        db.create_document(
            "authors",
            doc([
                ("$id", value::string("a1")),
                ("name", value::string("Alice")),
                (
                    "books",
                    Value::Array(Array::from_iter([(
                        0i64.into(),
                        Value::Ext(crate::value::Ext::Document(Box::new(doc([
                            ("$id", value::string("b1")),
                            ("title", value::string("Book 1")),
                        ])))),
                    )])),
                ),
            ]),
        )
        .await
        .unwrap();

        let recorder = PreimageRecorder::new();
        db.add_hook(Hook::preimages(recorder.clone())).unwrap();

        db.delete_document("authors", "a1").await.unwrap();

        let names = recorder.names();
        assert!(names.contains(&"authors/a1".to_owned()), "expected authors/a1 in {names:?}");
        assert!(names.contains(&"books/b1".to_owned()), "expected books/b1 in {names:?}");
    });
}
