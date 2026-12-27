//! Group B of the upsert races: creates another writer won, the collisions
//! they raise and the retries that resolve them, and the documents and
//! operators an upsert is given.
//!
//! PHP: `tests/unit/Documents/UpsertRaceTest.php`.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use super::{
    Interleaving, PLAYERS, Race, Upsert, after_existence_read, assert_stored, document, player, race, reads, seed,
    string,
};
use crate::adapter::Adapter;
use crate::database::readback::{Verdict, capture};
use crate::database::testing::block_on;

use crate::database::{BATCH_SIZE, CommitOutcome, Database, Given, Hook};
use crate::document::Document;
use crate::error::{Error, Kind, Result, UNIQUE_MESSAGE};
use crate::event::{Domain, Event};
use crate::hook::Lifecycle;
use crate::operator::Operator;
use crate::value::{Value, to_text};

/// Fails every event of one kind (`Tests\Unit\Event\FailingLifecycle`).
struct Failing(Event, Error);

#[async_trait::async_trait]
impl Lifecycle for Failing {
    async fn handle(&self, event: &Domain) -> Result<()> {
        if event.event() == self.0 {
            return Err(self.1.clone());
        }
        Ok(())
    }
}

/// Records every upsert it is handed: in the write's transaction, or after its commit.
struct Recording {
    transactional: bool,
    upserts: Arc<Mutex<Vec<Domain>>>,
}

#[async_trait::async_trait]
impl Lifecycle for Recording {
    async fn handle(&self, event: &Domain) -> Result<()> {
        if matches!(event.event(), Event::DocumentUpsert | Event::DocumentsUpsert) {
            self.upserts.lock().unwrap().push(event.clone());
        }
        Ok(())
    }

    fn transactional(&self) -> bool {
        self.transactional
    }
}

fn active(id: &str, score: i64) -> Document {
    document(vec![("$id", string(id)), ("score", Value::Int(score)), ("status", string("active"))])
}

fn banned(id: &str) -> Document {
    document(vec![("$id", string(id)), ("status", string("banned"))])
}

async fn upsert_many(database: &Database, documents: Vec<Document>, batch_size: i64) -> Result<i64> {
    database.upsert_documents(PLAYERS, documents, batch_size, None, None).await
}

async fn increase_score(database: &Database, documents: Vec<Document>) -> Result<i64> {
    database.upsert_documents(PLAYERS, documents, BATCH_SIZE, None, Some("score")).await
}

async fn is_stored(database: &Database, id: &str) -> bool {
    !database.get_document(PLAYERS, id, Vec::new(), false).await.expect("read").is_empty()
}

/// PHP: `UpsertRaceTest::testADuplicateIdFailsTheUpsertBeforeAnyBatchIsWritten`.
#[test]
fn a_duplicate_id_fails_the_upsert_before_any_batch_is_written() {
    block_on(async {
        let Race { database, .. } = race(false).await;
        seed(&database, &["player"]).await;

        let error = upsert_many(&database, vec![active("first", 1), active("second", 1), active("first", 2)], 1)
            .await
            .expect_err("An upsert that names a document twice must be refused");

        assert_eq!(error.kind(), Kind::Duplicate, "{error:?}");
        assert!(!is_stored(&database, "first").await, "No batch of the refused upsert is written");
        assert!(!is_stored(&database, "second").await, "No batch of the refused upsert is written");
    });
}

/// PHP: `UpsertRaceTest::testAnUpsertCreatingADocumentAnotherWriterCreatedFirstMergesOntoIt`.
#[test]
fn an_upsert_creating_a_document_another_writer_created_first_merges_onto_it() {
    block_on(async {
        for upsert in Upsert::ALL {
            let context = format!("{upsert:?}");
            let Race { database, engine, peer } = race(false).await;
            let fired = after_existence_read(&engine, move || {
                Box::pin(async move { peer.upsert_document(PLAYERS, banned("rookie")).await.map(drop) })
            });

            upsert.run(&database, PLAYERS, player("rookie", 1)).await.expect("the retry updates the document");

            assert!(
                fired.load(Ordering::SeqCst),
                "{context}: the other writer created the document after the existence read missed it"
            );
            assert_stored(&database, "rookie", 1, "banned", None, &context).await;
            assert_eq!(
                engine.upserts(),
                2,
                "{context}: the create failed on the stored document, and the retry updated it"
            );
        }
    });
}

/// The attempt that collided is rolled back, so only the update that replaced it is announced, notified as
/// committed and read back.
#[test]
fn a_create_that_ends_as_an_update_is_announced_and_read_back_once() {
    block_on(async {
        for upsert in Upsert::ALL {
            let Race { database, engine, peer } = race(false).await;
            let [joined, announced] = [true, false].map(|transactional| {
                let upserts = Arc::new(Mutex::new(Vec::new()));
                let recording = Recording { transactional, upserts: upserts.clone() };
                database.add_hook(Hook::lifecycle(Arc::new(recording))).expect("the hook is added");
                upserts
            });
            after_existence_read(&engine, move || {
                Box::pin(async move { peer.upsert_document(PLAYERS, banned("rookie")).await.map(drop) })
            });
            let commits = Arc::new(Mutex::new(Vec::new()));
            let notified = commits.clone();

            let write = upsert.run(&database, PLAYERS, player("rookie", 1));
            let observed = database.observe_document_commit(
                PLAYERS,
                move |outcome, _| notified.lock().unwrap().push(outcome),
                write,
            );
            let (result, snapshot) = capture(observed).await;
            result.expect("the retry updates the document");

            assert_eq!(engine.upserts(), 2, "{upsert:?}: the create collided once");
            assert_eq!(*commits.lock().unwrap(), [CommitOutcome::Committed], "{upsert:?}");
            for upserts in [joined, announced] {
                let upserts = upserts.lock().unwrap();
                assert_eq!(upserts.len(), 1, "{upsert:?}: {upserts:?}");
                let created = match &upserts[0] {
                    Domain::DocumentUpserted { created, .. } => i64::from(*created),
                    Domain::DocumentBatchUpserted { created, .. } => *created,
                    event => panic!("{upsert:?}: {event:?}"),
                };
                assert_eq!(created, 0, "{upsert:?}: the document was updated");
            }
            assert_eq!(snapshot.expect("a snapshot").verify().await.expect("read back"), Verdict::Match, "{upsert:?}");
        }
    });
}

/// PHP: `UpsertRaceTest::testAnUpsertCreatingADocumentAnotherWriterCreatedFirstUnderTheSameSequenceMergesOntoIt`.
#[test]
fn an_upsert_creating_a_document_another_writer_created_first_under_the_same_sequence_merges_onto_it() {
    block_on(async {
        let Race { database, engine, peer } = race(false).await;
        let fired = after_existence_read(&engine, move || {
            Box::pin(async move {
                let rookie =
                    document(vec![("$id", string("rookie")), ("$sequence", string("7")), ("status", string("banned"))]);
                peer.with_preserve_sequence(true, peer.upsert_document(PLAYERS, rookie)).await.map(drop)
            })
        });

        let rookie = document(vec![("$id", string("rookie")), ("$sequence", string("7")), ("score", Value::Int(1))]);
        database
            .with_preserve_sequence(true, upsert_many(&database, vec![rookie], BATCH_SIZE))
            .await
            .expect("the retry updates the document");

        assert!(
            fired.load(Ordering::SeqCst),
            "The other writer created the document after the existence read missed it"
        );
        assert_stored(&database, "rookie", 1, "banned", None, "the same sequence").await;
        let stored = database.get_document(PLAYERS, "rookie", Vec::new(), false).await.expect("read");
        assert_eq!(stored.sequence().map(to_text).as_deref(), Some("7"));
    });
}

/// PHP: `UpsertRaceTest::testABatchWhoseCreateCollidesWithoutATransactionIsNotWrittenAgain`.
#[test]
fn a_batch_whose_create_collides_without_a_transaction_is_not_written_again() {
    block_on(async {
        let Race { database, engine, peer } = race(false).await;
        seed(&database, &["player"]).await;
        engine.standalone();
        let fired = Arc::new(AtomicBool::new(false));
        let flag = fired.clone();
        engine.after_find(move |reads| {
            let read = reads.last()?;
            if read.collection != PLAYERS || read.ids != ["rookie"] || flag.swap(true, Ordering::SeqCst) {
                return None;
            }
            let peer = peer.clone();
            Some(Box::pin(async move { peer.upsert_document(PLAYERS, banned("rookie")).await.map(drop) }))
        });

        let error = increase_score(&database, vec![player("player", 1), player("rookie", 1)])
            .await
            .expect_err("A create another writer won must fail the batch when nothing rolls the batch back");

        assert_eq!(error.kind(), Kind::Duplicate, "{error:?}");
        assert!(
            fired.load(Ordering::SeqCst),
            "The other writer created the document after the batch read it as missing"
        );
        assert_stored(&database, "player", 2, "active", None, "standalone").await;
        assert_eq!(engine.upserts(), 1, "The increase that took effect is not applied again");
    });
}

/// PHP: `UpsertRaceTest::testADuplicateRaisedAfterTheBatchCommittedIsNotRetried`.
#[test]
fn a_duplicate_raised_after_the_batch_committed_is_not_retried() {
    block_on(async {
        let Race { database, engine, .. } = race(false).await;
        let failing = Failing(Event::DocumentPurge, Error::duplicate("A purge listener failed"));
        database.add_hook(Hook::lifecycle(Arc::new(failing))).expect("the hook is added");

        let error = increase_score(&database, vec![active("rookie", 1)])
            .await
            .expect_err("The purge listener's failure reaches the caller");

        assert_eq!((error.kind(), error.message()), (Kind::Duplicate, "A purge listener failed"));
        assert_eq!(engine.upserts(), 1, "The committed batch is not written again");
        assert_stored(&database, "rookie", 1, "active", None, "committed").await;
    });
}

/// PHP: `UpsertRaceTest::testTwoNewDocumentsWhoseIdsDifferOnlyInCaseAreRefusedWithoutRetrying`.
#[test]
fn two_new_documents_whose_ids_differ_only_in_case_are_refused_without_retrying() {
    block_on(async {
        let Race { database, engine, .. } = race(false).await;

        let error = upsert_many(&database, vec![active("abc", 1), active("ABC", 2)], BATCH_SIZE)
            .await
            .expect_err("Two new documents the engine stores under one id must be refused");

        assert_eq!(error.kind(), Kind::Duplicate, "{error:?}");
        assert_eq!(engine.upserts(), 1, "A collision the retry cannot resolve is not written again");
        assert_eq!(
            reads(&engine).len(),
            2,
            "The collision is checked against what is stored once the batch rolled back: {:?}",
            reads(&engine)
        );
        assert!(!is_stored(&database, "abc").await, "Neither document is stored");
    });
}

/// PHP: `Database::upsertBatch()`, which catches the `DuplicateException` a
/// create raises, of which `UniqueException` is one.
#[test]
fn a_create_refused_by_a_unique_index_is_retried_as_a_duplicate() {
    block_on(async {
        let Race { database, engine, peer } = race(false).await;
        after_existence_read(&engine, move || {
            Box::pin(async move { peer.upsert_document(PLAYERS, banned("rookie")).await.map(drop) })
        });
        engine.before_upsert(Box::pin(async { Err(Error::unique(UNIQUE_MESSAGE)) }));

        upsert_many(&database, vec![player("rookie", 1)], BATCH_SIZE).await.expect("the retry updates the document");

        assert_eq!(engine.upserts(), 2, "The unique index refused the create, and the retry updated the document");
        assert_stored(&database, "rookie", 1, "banned", None, "unique").await;
    });
}

/// PHP: `Database::lockSize()`, which also bounds the locking existence read of a retried batch: for more ids in
/// one read, MariaDB scans and locks the whole table.
#[test]
fn a_retried_batch_asks_for_at_most_500_documents_per_locking_read() {
    block_on(async {
        for enclosed in [false, true] {
            let Race { database, engine, peer } = race(false).await;
            let fired = after_existence_read(&engine, move || {
                Box::pin(async move { peer.upsert_document(PLAYERS, banned("rookie0")).await.map(drop) })
            });
            let upsert = || async {
                let players = (0..501).map(|index| player(&format!("rookie{index}"), 1)).collect();
                upsert_many(&database, players, BATCH_SIZE).await
            };

            let written = if enclosed { database.with_transaction(upsert).await } else { upsert().await };

            assert_eq!(written.expect("the retry is written"), 501, "enclosed {enclosed}");
            assert!(fired.load(Ordering::SeqCst), "enclosed {enclosed}: the other writer created a document first");
            let asked: Vec<usize> =
                engine.reads().iter().filter(|read| read.locking).map(|read| read.ids.len()).collect();
            assert_eq!(
                asked,
                [500, 1, 500, 1],
                "enclosed {enclosed}: the retry asks for every id, then for the 500 it missed, then locks the one found"
            );
            assert_stored(&database, "rookie0", 1, "banned", None, "merged").await;
        }
    });
}

/// Has the peer create `rookie` right after the upsert's existence read, and fails the locking reads
/// that follow the collision with `error`, `times` times. Returns how many it failed.
///
/// PHP: `UpsertRaceTest::failLockingRead()`.
fn fail_locking_read(engine: &Interleaving, peer: Database, error: Error, times: usize) -> Arc<AtomicUsize> {
    let failures = Arc::new(AtomicUsize::new(0));
    let failed = failures.clone();
    let created = AtomicBool::new(false);
    engine.after_find(move |reads| {
        let read = reads.last()?;
        if read.collection != PLAYERS {
            return None;
        }
        if !created.swap(true, Ordering::SeqCst) {
            let peer = peer.clone();
            return Some(Box::pin(async move { peer.upsert_document(PLAYERS, banned("rookie")).await.map(drop) }));
        }
        if !read.locking || failed.load(Ordering::SeqCst) >= times {
            return None;
        }
        failed.fetch_add(1, Ordering::SeqCst);
        let error = error.clone();
        Some(Box::pin(async move { Err(error) }))
    });
    failures
}

fn contention(message: &str, state: &str) -> Error {
    Error::new(Kind::Contention, message.to_owned()).with_string_code(state.as_bytes())
}

/// PHP: `UpsertRaceTest::testALockingReadIsRepeatedAfterADeadlock`.
#[test]
fn a_locking_read_is_repeated_after_a_deadlock() {
    block_on(async {
        for state in ["40001", "40P01"] {
            let Race { database, engine, peer } = race(false).await;
            let failures = fail_locking_read(&engine, peer, contention("Deadlock detected", state), 2);

            upsert_many(&database, vec![player("rookie", 1)], BATCH_SIZE).await.expect("the read succeeds at last");

            assert_eq!(failures.load(Ordering::SeqCst), 2, "{state}: the read failed twice");
            assert_eq!(engine.upserts(), 2, "{state}: the create collided, and the retry updated the document once");
            assert_stored(&database, "rookie", 1, "banned", None, state).await;
        }
    });
}

/// PHP: `UpsertRaceTest::testALockingReadThatKeepsFailingOrTimesOutFailsTheUpsert`.
#[test]
fn a_locking_read_that_keeps_failing_or_times_out_fails_the_upsert() {
    block_on(async {
        for (message, state, times) in [("Deadlock detected", "40001", 3), ("Lock wait timeout exceeded", "HY000", 1)] {
            let Race { database, engine, peer } = race(false).await;
            let failures = fail_locking_read(&engine, peer, contention(message, state), times);

            let error = upsert_many(&database, vec![player("rookie", 1)], BATCH_SIZE)
                .await
                .expect_err("The upsert fails with the error of the read");

            assert_eq!((error.kind(), error.message(), error.state()), (Kind::Contention, message, Some(state)));
            assert_eq!(failures.load(Ordering::SeqCst), times, "{message}");
            assert_eq!(engine.upserts(), 1, "{message}: nothing is written after the read failed");
        }
    });
}

/// PHP: `UpsertRaceTest::testALockingReadInAnOuterTransactionIsNotRepeatedOnItsOwn`.
#[test]
fn a_locking_read_in_an_outer_transaction_is_not_repeated_on_its_own() {
    block_on(async {
        let Race { database, engine, peer } = race(false).await;
        let failures = fail_locking_read(&engine, peer, contention("Deadlock detected", "40001"), 1);
        let outcomes = Mutex::new(Vec::new());

        database
            .with_transaction(|| async {
                let written = upsert_many(&database, vec![active("rookie", 1)], BATCH_SIZE).await;
                let outcome =
                    written.as_ref().map_or_else(|error| error.message().to_owned(), |_| "written".to_owned());
                outcomes.lock().unwrap().push(outcome);
                written
            })
            .await
            .expect("the outer transaction runs again");

        assert_eq!(failures.load(Ordering::SeqCst), 1);
        assert_eq!(
            *outcomes.lock().unwrap(),
            ["Deadlock detected", "written"],
            "The upsert fails at once, and the outer transaction runs again as a whole"
        );
        assert_stored(&database, "rookie", 1, "active", None, "enclosed").await;
    });
}

/// Has the peer create the rookie right after the upsert looked for it, among the players of `ids`,
/// and delete it once the collision rolled the upsert back.
///
/// PHP: `UpsertRaceTest::collideAndDelete()`.
fn collide_and_delete(engine: &Interleaving, peer: Database, ids: &'static [&'static str]) -> Arc<AtomicBool> {
    let deleted = Arc::new(AtomicBool::new(false));
    let flag = deleted.clone();
    let armed = AtomicBool::new(true);
    let interleaved = engine.clone();
    engine.after_find(move |reads| {
        let read = reads.last()?;
        if read.collection != PLAYERS || read.ids != ids || !armed.swap(false, Ordering::SeqCst) {
            return None;
        }
        let (peer, flag, interleaved) = (peer.clone(), flag.clone(), interleaved.clone());
        Some(Box::pin(async move {
            peer.upsert_document(PLAYERS, banned("rookie")).await?;
            interleaved.after_rollback(Box::pin(async move {
                let authorization = peer.authorization();
                let gone = authorization.skip(peer.delete_document(PLAYERS, "rookie")).await?;
                flag.store(gone, Ordering::SeqCst);
                Ok(())
            }));
            Ok(())
        }))
    });
    deleted
}

/// PHP: `UpsertRaceTest::testAnUpsertCreatesADocumentWhoseCollidingOneWasDeletedMeanwhile`.
#[test]
fn an_upsert_creates_a_document_whose_colliding_one_was_deleted_meanwhile() {
    block_on(async {
        for upsert in Upsert::ALL {
            let context = format!("{upsert:?}");
            let Race { database, engine, peer } = race(false).await;
            let deleted = collide_and_delete(&engine, peer, &["rookie"]);

            upsert.run(&database, PLAYERS, active("rookie", 1)).await.expect("the retry creates the document");

            assert!(deleted.load(Ordering::SeqCst), "{context}: the other writer deleted the document it created");
            assert_eq!(engine.upserts(), 2, "{context}: the create collided once and then succeeded");
            assert_stored(&database, "rookie", 1, "active", None, &context).await;
        }
    });
}

/// PHP: `UpsertRaceTest::testAnIncreaseIsAppliedOnceWhenTheCollidingDocumentWasDeletedMeanwhile`.
#[test]
fn an_increase_is_applied_once_when_the_colliding_document_was_deleted_meanwhile() {
    block_on(async {
        let Race { database, engine, peer } = race(false).await;
        seed(&database, &["player"]).await;
        let deleted = collide_and_delete(&engine, peer, &["rookie"]);

        increase_score(&database, vec![player("player", 1), active("rookie", 1)]).await.expect("upserted");

        assert!(deleted.load(Ordering::SeqCst));
        assert_eq!(engine.upserts(), 2);
        assert_stored(&database, "player", 2, "active", None, "increased").await;
        assert_stored(&database, "rookie", 1, "active", None, "created").await;
    });
}

/// Creates the rookie in each write's own transaction, so that the rollback removes it before the
/// next read.
fn always_collide(engine: Interleaving, peer: Database) -> super::Write {
    Box::pin(async move {
        peer.create_document(PLAYERS, banned("rookie")).await?;
        engine.before_upsert(always_collide(engine.clone(), peer));
        Ok(())
    })
}

/// PHP: `UpsertRaceTest::testAnUpsertWhoseCollidingDocumentIsAlwaysGoneFailsAsADuplicate`.
#[test]
fn an_upsert_whose_colliding_document_is_always_gone_fails_as_a_duplicate() {
    block_on(async {
        for (enclosed, expected) in [(false, 3), (true, 1)] {
            let Race { database, engine, peer } = race(false).await;
            engine.before_upsert(always_collide(engine.clone(), peer));

            let upsert = || upsert_many(&database, vec![player("rookie", 1)], BATCH_SIZE);
            let written = if enclosed { database.with_transaction(upsert).await } else { upsert().await };
            let error = written.expect_err("The collision reaches the caller");

            assert_eq!((error.kind(), error.message()), (Kind::Duplicate, "Document already exists"));
            assert_eq!(engine.upserts(), expected, "enclosed: {enclosed}");
            assert!(!is_stored(&database, "rookie").await);
        }
    });
}

/// PHP: `Database::upsertBatch()`, which runs a colliding batch again at
/// most `CREATE_RETRIES` times, then rethrows the duplicate.
#[test]
fn a_create_colliding_on_every_attempt_fails_after_two_retries() {
    block_on(async {
        let Race { database, engine, peer } = race(false).await;
        seed(&database, &["rookie"]).await;
        let renames = Arc::new(AtomicUsize::new(0));
        let renamed = renames.clone();
        engine.after_find(move |reads| {
            let read = reads.last()?;
            if read.collection != PLAYERS || read.transaction || read.found != ["rookie"] {
                return None;
            }
            let retired = format!("retired{}", renamed.fetch_add(1, Ordering::SeqCst));
            let peer = peer.clone();
            Some(Box::pin(async move {
                peer.update_document(PLAYERS, "rookie", document(vec![("$id", string(&retired))])).await?;
                peer.create_document(PLAYERS, active("rookie", 1)).await.map(drop)
            }))
        });

        let error = upsert_many(&database, vec![player("rookie", 2)], BATCH_SIZE)
            .await
            .expect_err("A create replaced under its id on every attempt must fail");

        assert_eq!(error.kind(), Kind::Duplicate, "{error:?}");
        assert_eq!(engine.upserts(), 3, "The batch is written once, then retried twice");
        assert_eq!(renames.load(Ordering::SeqCst), 3, "Each attempt found the document replaced since it read it");
        assert_stored(&database, "rookie", 1, "active", None, "exhausted").await;
    });
}

/// PHP: `UpsertRaceTest::testAnUpsertLeavesTheGivenOperatorsAsGiven`.
#[test]
fn an_upsert_leaves_the_given_operators_as_given() {
    block_on(async {
        let Race { database, .. } = race(false).await;
        seed(&database, &["player"]).await;
        let operator = Operator::string_concat("!");

        let given = document(vec![("$id", string("player")), ("status", operator.clone().into())]);
        upsert_many(&database, vec![given], BATCH_SIZE).await.expect("upserted");

        assert_eq!(operator.attribute(), "", "The given operator is not named after its attribute");
        assert_stored(&database, "player", 1, "active!", None, "an operator").await;
    });
}

/// PHP: `UpsertRaceTest::testTheGivenDocumentsAreLeftAsGivenWhenTheCommitIsNotConfirmed`.
#[test]
fn the_given_documents_are_left_as_given_when_the_commit_is_not_confirmed() {
    block_on(async {
        let Race { database, engine, .. } = race(false).await;
        seed(&database, &["player"]).await;
        let given = Given::default();

        engine.spy().start_transaction().await.expect("begun");
        database
            .with_transaction(|| database.upsert_document_tracked(PLAYERS, player("player", 2), Some(&given)))
            .await
            .expect("upserted");
        engine.spy().rollback_transaction().await.expect("rolled back");

        assert_eq!(
            given.documents()[0].get("status"),
            None,
            "A commit the adapter's own transaction still holds is not confirmed"
        );
        assert_stored(&database, "player", 1, "active", None, "not confirmed").await;
    });
}

/// PHP: `UpsertRaceTest::testTheGivenDocumentsHoldWhatWasWrittenOnceCommitted`, each document
/// given to an `upsertDocument()` of its own.
#[test]
fn the_given_documents_hold_what_was_written_once_committed() {
    block_on(async {
        let Race { database, .. } = race(false).await;
        seed(&database, &["player"]).await;
        let stored = Given::default();
        let created = Given::default();

        database
            .with_transaction(|| async {
                database.upsert_document_tracked(PLAYERS, player("player", 2), Some(&stored)).await?;
                let new = document(vec![("score", Value::Int(1)), ("status", string("active"))]);
                database.upsert_document_tracked(PLAYERS, new, Some(&created)).await?;
                assert_eq!(
                    stored.documents()[0].get("status"),
                    None,
                    "Until the transaction commits, the given document is as given"
                );
                Ok(())
            })
            .await
            .expect("committed");

        let stored = stored.documents().remove(0);
        assert_eq!(
            stored.get("status"),
            Some(&string("active")),
            "The given document holds the stored attribute it left out"
        );
        assert_eq!(stored.get("score"), Some(&Value::Int(2)));
        assert!(stored.updated_at().is_some());
        let created = created.documents().remove(0);
        assert_ne!(created.id(), "", "A document given without an id holds the one it was created under");
        assert_stored(&database, created.id(), 1, "active", None, "created").await;
    });
}

/// PHP: `Trait\Transactions::withSavepoint()` drops what a savepoint it rolled back queued to
/// run after commit, also when the failure is one the transaction retries: a caller that
/// catches a contention failure and commits the enclosing transaction leaves the given
/// documents as given.
#[test]
fn the_given_documents_are_left_as_given_when_their_savepoint_rolls_back_on_contention() {
    block_on(async {
        let Race { database, .. } = race(false).await;
        seed(&database, &["player"]).await;
        let given = Given::default();

        database
            .with_transaction(|| async {
                let failure = database
                    .with_savepoint(
                        || async {
                            database.upsert_document_tracked(PLAYERS, player("player", 2), Some(&given)).await?;
                            Err::<(), Error>(Error::new(Kind::Contention, "Lock wait timeout exceeded"))
                        },
                        |error| async { Err(error) },
                    )
                    .await
                    .expect_err("A contention failure is returned, not handed to the fallback");
                assert_eq!(failure.kind(), Kind::Contention, "{failure:?}");
                Ok(())
            })
            .await
            .expect("committed");

        let document = given.documents().remove(0);
        assert_eq!(document.get("status"), None, "The given document does not hold a write its savepoint rolled back");
        assert_eq!(document.get("score"), Some(&Value::Int(2)));
        assert_stored(&database, "player", 1, "active", None, "rolled back").await;
    });
}
