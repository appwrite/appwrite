//! Group A of the upsert races: updates racing an upsert, and the lost
//! updates of a merge onto a stale read.
//!
//! PHP: `tests/unit/Documents/UpsertRaceTest.php`.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php_std::datetime::{DateTime, TzInfo};

use super::{
    PLAYERS, Race, Upsert, after_existence_read, assert_stored, ban, document, locked, locked_by_tenant, player, race,
    reads, seed, string, transactions, unlocked,
};
use crate::database::testing::block_on;
use crate::database::{BATCH_SIZE, Database};
use crate::document::Document;
use crate::error::{Error, Kind, Result};
use crate::permission::Permission;
use crate::role::Role;
use crate::value::{Array, Value};

const DEADLOCK: &str = "Deadlock found when trying to get lock";

/// The peer's write to `player` racing an upsert.
#[derive(Debug, Clone, Copy)]
enum Racing {
    Update,
    Upsert,
}

impl Racing {
    const ALL: [Racing; 2] = [Racing::Update, Racing::Upsert];

    async fn run(self, peer: Database) -> Result<()> {
        match self {
            Racing::Update => {
                peer.update_document(PLAYERS, "player", document(vec![("status", string("banned"))])).await
            }
            Racing::Upsert => {
                peer.upsert_document(PLAYERS, document(vec![("$id", string("player")), ("status", string("banned"))]))
                    .await
            }
        }
        .map(drop)
    }
}

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

fn contention() -> super::Write {
    Box::pin(async { Err(Error::contention(DEADLOCK)) })
}

async fn upsert_many(database: &Database, documents: Vec<Document>, batch_size: i64) -> Result<i64> {
    database.upsert_documents(PLAYERS, documents, batch_size, None, None).await
}

/// PHP: `UpsertRaceTest::testAWriteToAnAttributeTheUpsertLeavesOutIsKept`, for each upsert racing
/// `updateDocument` and `upsertDocument`.
#[test]
fn a_write_to_an_attribute_the_upsert_leaves_out_is_kept() {
    block_on(async {
        for upsert in Upsert::ALL {
            for racing in Racing::ALL {
                let context = format!("{upsert:?} racing {racing:?}");
                let Race { database, engine, peer } = race(false).await;
                seed(&database, &["player"]).await;
                let interleaving = engine.clone();
                engine.before_upsert(Box::pin(async move {
                    interleaving.concurrently(PLAYERS, "player", Value::Null, Box::pin(racing.run(peer))).await
                }));

                upsert.run(&database, PLAYERS, player("player", 2)).await.expect("the upsert is written");

                assert_stored(&database, "player", 2, "banned", None, &context).await;
            }
        }
    });
}

/// PHP: `UpsertRaceTest::testAWriteBetweenTheExistenceReadAndTheLockIsKept`.
#[test]
fn a_write_between_the_existence_read_and_the_lock_is_kept() {
    block_on(async {
        for upsert in Upsert::ALL {
            let context = format!("{upsert:?}");
            let Race { database, engine, peer } = race(false).await;
            seed(&database, &["player"]).await;
            let interleaving = engine.clone();
            let fired = after_existence_read(&engine, move || {
                Box::pin(async move {
                    interleaving.concurrently(PLAYERS, "player", Value::Null, ban(&peer, "player")).await
                })
            });

            upsert.run(&database, PLAYERS, player("player", 2)).await.expect("the upsert is written");

            assert!(fired.load(Ordering::SeqCst), "{context}: the concurrent write ran after the existence read");
            assert_stored(&database, "player", 2, "banned", None, &context).await;
        }
    });
}

/// PHP: `UpsertRaceTest::testAWriteBetweenTwoBatchesIsKeptByTheLaterBatch`.
#[test]
fn a_write_between_two_batches_is_kept_by_the_later_batch() {
    block_on(async {
        let Race { database, engine, peer } = race(false).await;
        seed(&database, &["a", "b", "c"]).await;
        let interleaving = engine.clone();
        engine.before_upsert(Box::pin(async move {
            interleaving.concurrently(PLAYERS, "c", Value::Null, ban(&peer, "c")).await
        }));
        engine.forget_reads();

        upsert_many(&database, vec![player("a", 2), player("b", 2), player("c", 2)], 2).await.expect("upserted");

        assert_stored(&database, "c", 2, "banned", None, "the later batch").await;
        assert_eq!(
            reads(&engine),
            vec![
                (false, ids(&["a", "b"])),
                (false, ids(&["c"])),
                (false, ids(&["a", "b"])),
                (true, ids(&["a", "b"])),
                (false, ids(&["c"])),
                (true, ids(&["c"])),
            ],
            "Every document is checked first; then each batch reads its own once, and locks the ones it found",
        );
    });
}

/// PHP: `UpsertRaceTest::testARetriedUpsertMergesOntoTheDocumentAsStoredAfterTheRollback`.
#[test]
fn a_retried_upsert_merges_onto_the_document_as_stored_after_the_rollback() {
    block_on(async {
        for upsert in Upsert::ALL {
            let context = format!("{upsert:?}");
            let Race { database, engine, peer } = race(false).await;
            seed(&database, &["player"]).await;
            engine.before_upsert(contention());
            engine.after_rollback(ban(&peer, "player"));

            upsert.run(&database, PLAYERS, player("player", 2)).await.expect("the retry is written");

            assert_eq!(engine.upserts(), 2, "{context}: rolled back once and written on the retry");
            assert_stored(&database, "player", 2, "banned", None, &context).await;
        }
    });
}

/// PHP: `UpsertRaceTest::testAnOuterTransactionRetryMergesOntoTheDocumentAsStoredAfterItsRollback`.
#[test]
fn an_outer_transaction_retry_merges_onto_the_document_as_stored_after_its_rollback() {
    block_on(async {
        for upsert in Upsert::ALL {
            let context = format!("{upsert:?}");
            let Race { database, engine, peer } = race(false).await;
            seed(&database, &["player"]).await;
            engine.after_rollback(ban(&peer, "player"));
            let attempts = Arc::new(AtomicUsize::new(0));

            database
                .with_transaction(|| {
                    let (database, attempts) = (database.clone(), attempts.clone());
                    async move {
                        upsert.run(&database, PLAYERS, player("player", 2)).await?;
                        if attempts.fetch_add(1, Ordering::SeqCst) == 0 {
                            return Err(Error::contention(DEADLOCK));
                        }
                        Ok(())
                    }
                })
                .await
                .expect("the outer transaction commits on its retry");

            assert_eq!(
                attempts.load(Ordering::SeqCst),
                2,
                "{context}: the outer transaction rolled back once, after the upsert returned, and committed on its retry",
            );
            assert_stored(&database, "player", 2, "banned", None, &context).await;
        }
    });
}

/// PHP: `UpsertRaceTest::testAnUpsertFailingInsideAnOuterTransactionIsRetriedOntoTheStoredDocument`.
#[test]
fn an_upsert_failing_inside_an_outer_transaction_is_retried_onto_the_stored_document() {
    block_on(async {
        for upsert in Upsert::ALL {
            let context = format!("{upsert:?}");
            let Race { database, engine, peer } = race(false).await;
            seed(&database, &["player"]).await;
            engine.before_upsert(contention());
            engine.after_rollback(ban(&peer, "player"));
            let document = player("player", 2);
            let given: Arc<Mutex<Vec<Array>>> = Arc::new(Mutex::new(Vec::new()));

            database
                .with_transaction(|| {
                    let (database, document, given) = (database.clone(), document.clone(), given.clone());
                    async move {
                        given.lock().unwrap().push(document.array_copy());
                        upsert.run(&database, PLAYERS, document).await
                    }
                })
                .await
                .expect("the outer transaction commits on its retry");

            assert_eq!(
                *given.lock().unwrap(),
                vec![player("player", 2).array_copy(), player("player", 2).array_copy()],
                "{context}: the failed upsert rolled the outer transaction back once, and its retry was given the document as given",
            );
            assert_stored(&database, "player", 2, "banned", None, &context).await;
        }
    });
}

/// PHP: `UpsertRaceTest::testAnUpsertLocksOnlyTheDocumentsItFound`.
#[test]
fn an_upsert_locks_only_the_documents_it_found() {
    block_on(async {
        let Race { database, engine, .. } = race(false).await;
        seed(&database, &["player"]).await;
        engine.forget_reads();
        let active =
            |id: &str| document(vec![("$id", string(id)), ("score", Value::Int(1)), ("status", string("active"))]);

        upsert_many(&database, vec![player("player", 2), active("rookie"), active("newcomer")], BATCH_SIZE)
            .await
            .expect("upserted");

        assert_eq!(locked(&engine), vec![ids(&["player"])], "The batch locks only the stored document, in one read");
        assert_eq!(
            unlocked(&engine),
            vec![ids(&["player", "rookie", "newcomer"]), ids(&["rookie", "newcomer"])],
            "The batch reads every document once, then the ones it missed together, never one at a time",
        );
        assert_stored(&database, "player", 2, "active", None, "stored").await;
        assert_stored(&database, "rookie", 1, "active", None, "created").await;
        assert_stored(&database, "newcomer", 1, "active", None, "created").await;
    });
}

/// PHP: `UpsertRaceTest::testAnUpsertOfOnlyNewDocumentsLocksNothing`.
#[test]
fn an_upsert_of_only_new_documents_locks_nothing() {
    block_on(async {
        let Race { database, engine, .. } = race(false).await;
        engine.forget_reads();

        let rookie = document(vec![("$id", string("rookie")), ("score", Value::Int(1)), ("status", string("active"))]);
        upsert_many(&database, vec![rookie], BATCH_SIZE).await.expect("upserted");

        assert_eq!(
            reads(&engine),
            vec![(false, ids(&["rookie"]))],
            "A batch that finds no stored document locks nothing"
        );
        assert_stored(&database, "rookie", 1, "active", None, "created").await;
    });
}

/// PHP: `UpsertRaceTest::testABatchAcrossTenantsLocksEachTenantsStoredDocumentsInOneRead`.
#[test]
fn a_batch_across_tenants_locks_each_tenants_stored_documents_in_one_read() {
    block_on(async {
        let Race { database, engine, peer } = race(true).await;
        for tenant in [1, 2] {
            let document = document(vec![
                ("$id", string("player")),
                ("$tenant", Value::Int(tenant)),
                ("score", Value::Int(1)),
                ("status", string("active")),
            ]);
            database.create_document(PLAYERS, document).await.expect("seeded");
        }
        let interleaving = engine.clone();
        engine.before_upsert(Box::pin(async move {
            for tenant in [1, 2] {
                let peer = peer.clone();
                let write = Box::pin(async move { peer.with_tenant(Value::Int(tenant), ban(&peer, "player")).await });
                interleaving.concurrently(PLAYERS, "player", Value::Int(tenant), write).await?;
            }
            Ok(())
        }));
        engine.forget_reads();
        let tenanted = |id: &str, tenant: i64, score: i64, status: Option<&str>| {
            let mut pairs = vec![("$id", string(id)), ("$tenant", Value::Int(tenant)), ("score", Value::Int(score))];
            pairs.extend(status.map(|status| ("status", string(status))));
            document(pairs)
        };

        upsert_many(
            &database,
            vec![
                tenanted("player", 1, 2, None),
                tenanted("rookie", 1, 1, Some("active")),
                tenanted("player", 2, 2, None),
                tenanted("newcomer", 3, 1, Some("active")),
            ],
            BATCH_SIZE,
        )
        .await
        .expect("upserted");

        assert_eq!(
            locked_by_tenant(&engine),
            vec![("1".to_owned(), ids(&["player"])), ("2".to_owned(), ids(&["player"]))],
            "Each tenant with stored documents locks them in one read, and a tenant with none locks nothing",
        );
        for tenant in [1, 2] {
            assert_stored(&database, "player", 2, "banned", Some(tenant), &format!("tenant {tenant}")).await;
        }
        assert_stored(&database, "rookie", 1, "active", Some(1), "created").await;
        assert_stored(&database, "newcomer", 1, "active", Some(3), "created").await;
    });
}

/// `upsertCaseVariants()`: `abc` to 2 and `ABC` to 3, refused as a duplicate.
async fn upsert_case_variants(database: &Database, batch_size: i64) {
    let error = upsert_many(database, vec![player("abc", 2), player("ABC", 3)], batch_size)
        .await
        .expect_err("An upsert that names a stored document twice, once by a case variant of its id, must be refused");
    assert_eq!(error.kind(), Kind::Duplicate, "{error:?}");
}

/// PHP: `UpsertRaceTest::testACaseVariantOfAStoredIdInTheSameBatchIsRefusedBeforeAnyWrite`.
#[test]
fn a_case_variant_of_a_stored_id_in_the_same_batch_is_refused_before_any_write() {
    block_on(async {
        let Race { database, .. } = race(false).await;
        seed(&database, &["abc"]).await;

        upsert_case_variants(&database, 2).await;

        assert_stored(&database, "abc", 1, "active", None, "the same batch").await;
    });
}

/// PHP: `UpsertRaceTest::testACaseVariantOfAStoredIdInALaterBatchIsRefusedBeforeAnyWrite`.
#[test]
fn a_case_variant_of_a_stored_id_in_a_later_batch_is_refused_before_any_write() {
    block_on(async {
        let Race { database, .. } = race(false).await;
        seed(&database, &["abc"]).await;

        upsert_case_variants(&database, 1).await;

        assert_stored(&database, "abc", 1, "active", None, "a later batch").await;
    });
}

/// PHP: `UpsertRaceTest::testAnUnchangedStoredDocumentAndACaseVariantOfItAreRefused`, in the same
/// batch and in a later one.
#[test]
fn an_unchanged_stored_document_and_a_case_variant_of_it_are_refused() {
    block_on(async {
        for batch_size in [2, 1] {
            let Race { database, .. } = race(false).await;
            seed(&database, &["abc"]).await;

            let error = upsert_many(&database, vec![player("abc", 1), player("ABC", 3)], batch_size)
                .await
                .expect_err("An upsert that names a stored document twice, once unchanged, must be refused");

            assert_eq!(error.kind(), Kind::Duplicate, "batches of {batch_size}: {error:?}");
            assert_stored(&database, "abc", 1, "active", None, &format!("batches of {batch_size}")).await;
        }
    });
}

/// PHP: `UpsertRaceTest::testADocumentRefusedInALaterBatchLeavesNoEarlierBatchWritten`.
#[test]
fn a_document_refused_in_a_later_batch_leaves_no_earlier_batch_written() {
    block_on(async {
        for expected in [Kind::Structure, Kind::Authorization, Kind::Conflict] {
            let Race { database, engine, .. } = race(false).await;
            seed(&database, &["player"]).await;
            if expected == Kind::Authorization {
                let any = Role::any();
                let update = crate::collection::Update {
                    permissions: Some(vec![Permission::create(&any), Permission::read(&any)]),
                    ..Default::default()
                };
                database.update_collection(PLAYERS, update).await.expect("updated");
            }
            let mut documents: Vec<Document> = (0..BATCH_SIZE).map(|index| player(&format!("new{index}"), 1)).collect();
            documents.push(match expected {
                Kind::Structure => document(vec![("$id", string("last")), ("score", string("many"))]),
                _ => player("player", 2),
            });

            let upsert = upsert_many(&database, documents, BATCH_SIZE);
            let error = if expected == Kind::Conflict {
                let hour_ago = php_std::datetime::DateTime::new(b"-1 hour", None, &php_std::datetime::TzInfo::utc());
                database.with_request_timestamp(hour_ago.ok(), upsert).await
            } else {
                upsert.await
            }
            .expect_err("The last document must be refused");

            assert_eq!(error.kind(), expected, "{error:?}");
            assert_eq!(engine.upserts(), 0, "{expected:?}: no batch reaches the engine");
            assert_eq!(database.count(PLAYERS, Vec::new(), None).await.expect("counted"), 1, "{expected:?}");
        }
    });
}

/// PHP: `UpsertRaceTest::testADocumentRenamedToAnotherIdAfterTheExistenceReadIsLeftAsItIs`.
#[test]
fn a_document_renamed_to_another_id_after_the_existence_read_is_left_as_it_is() {
    block_on(async {
        let Race { database, engine, peer } = race(false).await;
        seed(&database, &["player"]).await;
        after_existence_read(&engine, move || {
            Box::pin(async move {
                peer.update_document(PLAYERS, "player", document(vec![("$id", string("retired"))])).await.map(drop)
            })
        });

        assert_eq!(upsert_many(&database, vec![player("player", 2)], BATCH_SIZE).await.expect("upserted"), 1);

        assert_stored(&database, "retired", 1, "active", None, "the upsert named another document").await;
        let created = database.get_document(PLAYERS, "player", Vec::new(), false).await.expect("read");
        assert_eq!(created.get("score"), Some(&Value::Int(2)));
    });
}

/// PHP: `UpsertRaceTest::testARenameBetweenTheExistenceReadAndTheLockUpdatesTheRenamedDocument`.
#[test]
fn a_rename_between_the_existence_read_and_the_lock_updates_the_renamed_document() {
    block_on(async {
        for upsert in Upsert::ALL {
            let context = format!("{upsert:?}");
            let Race { database, engine, peer } = race(false).await;
            seed(&database, &["abc"]).await;
            let fired = after_existence_read(&engine, move || {
                Box::pin(async move {
                    peer.update_document(PLAYERS, "abc", document(vec![("$id", string("ABC"))])).await.map(drop)
                })
            });

            upsert.run(&database, PLAYERS, player("abc", 2)).await.expect("the upsert is written");

            assert!(fired.load(Ordering::SeqCst), "{context}: the rename ran after the existence read");
            let renamed = database.get_document(PLAYERS, "ABC", Vec::new(), false).await.expect("read");
            assert_eq!(renamed.id(), "ABC", "{context}: the document keeps the id it was renamed to");
            assert_stored(&database, "ABC", 2, "active", None, &context).await;
        }
    });
}

/// PHP: `UpsertRaceTest::testAnUpdateIsStampedAfterTheStoredUpdateTime`.
#[test]
fn an_update_is_stamped_after_the_stored_update_time() {
    block_on(async {
        let hour = DateTime::new(b"+1 hour", None, &TzInfo::utc()).expect("a date");
        let future = crate::datetime::format(&hour);
        for upsert in Upsert::ALL {
            let context = format!("{upsert:?}");
            let Race { database, .. } = race(false).await;
            seed(&database, &["player"]).await;
            let stamp = document(vec![("$updatedAt", string(&future))]);
            database
                .with_preserve_dates(true, database.update_document(PLAYERS, "player", stamp))
                .await
                .expect("stamped an hour ahead");

            upsert.run(&database, PLAYERS, player("player", 2)).await.expect("the upsert is written");

            let stored = database.get_document(PLAYERS, "player", Vec::new(), false).await.expect("read");
            let updated_at = stored.updated_at().expect("an update time");
            let updated_at = crate::datetime::set_timezone(updated_at).expect("a date");
            assert!(updated_at > future, "{context}: the update is stamped after the stored update time: {updated_at}");
        }
    });
}

/// PHP: `UpsertRaceTest::testTheExistenceReadRunsBeforeTheBatchTransactionBegins`.
#[test]
fn the_existence_read_runs_before_the_batch_transaction_begins() {
    block_on(async {
        let Race { database, engine, .. } = race(false).await;
        seed(&database, &["player"]).await;
        engine.forget_reads();

        upsert_many(&database, vec![player("player", 2)], BATCH_SIZE).await.expect("upserted");

        assert_eq!(
            transactions(&engine),
            vec![(false, false), (true, true)],
            "The batch transaction reads the stored document first under its lock, so later reads see what was committed by then",
        );
    });
}
