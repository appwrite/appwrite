//! The [`Interleaving`] engine itself: what it records of a find, the row
//! lock it models, the peer's savepoint and the standalone mode.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{Interleaving, PLAYERS, Race, Read, ban, race, seed, stored};
use crate::adapter::{Adapter, Find};
use crate::database::testing::block_on;
use crate::query::Query;
use crate::value::Value;

/// A find of `ids` on the engine, locking the rows it returns when `for_update` is set.
async fn find(race: &Race, ids: &[&str], for_update: bool) -> Vec<String> {
    let players = race.database.get_collection(PLAYERS).await.expect("the collection");
    let queries = vec![Query::equal("$id", ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>())];
    let found = race.engine.spy().find(&players, queries, Find { for_update, ..Find::default() }).await.expect("found");
    found.iter().map(|document| document.id().to_owned()).collect()
}

async fn status(race: &Race, id: &str) -> Option<String> {
    stored(&race.database, id, None).await.1
}

fn last(engine: &Interleaving) -> Read {
    engine.reads().pop().expect("a read")
}

#[test]
fn a_find_records_what_it_asked_for_what_it_returned_and_whether_it_locked() {
    block_on(async {
        let race = race(false).await;
        seed(&race.database, &["player", "rookie"]).await;

        find(&race, &["player", "missing"], true).await;
        let outside = last(&race.engine);
        race.engine.spy().start_transaction().await.expect("begun");
        find(&race, &["player"], true).await;
        let locking = last(&race.engine);
        find(&race, &["rookie"], false).await;
        let plain = last(&race.engine);
        race.engine.spy().commit_transaction().await.expect("committed");

        assert_eq!(outside.collection, PLAYERS);
        assert_eq!(outside.ids, vec!["player".to_owned(), "missing".to_owned()], "The ids the find asked for");
        assert_eq!(outside.found, vec!["player".to_owned()], "The ids of the rows it returned");
        assert!(!outside.locked && !outside.transaction, "A find outside a transaction locks nothing");
        assert!(locking.locked && locking.transaction, "A find for update in a transaction locks its rows");
        assert!(!plain.locked && plain.transaction, "A plain find in a transaction locks nothing");
        assert_eq!(locking.tenant, Value::Null);
    });
}

#[test]
fn a_write_to_a_row_a_locking_find_returned_waits_for_the_commit() {
    block_on(async {
        let race = race(false).await;
        seed(&race.database, &["player", "rookie"]).await;

        race.engine.spy().start_transaction().await.expect("begun");
        find(&race, &["player"], true).await;
        race.engine.concurrently(PLAYERS, "player", Value::Null, ban(&race.peer, "player")).await.expect("held");
        race.engine.concurrently(PLAYERS, "rookie", Value::Null, ban(&race.peer, "rookie")).await.expect("landed");

        assert_eq!(status(&race, "player").await.as_deref(), Some("active"), "The write to the locked row is held");
        assert_eq!(status(&race, "rookie").await.as_deref(), Some("banned"), "A write to another row lands at once");
        race.engine.spy().commit_transaction().await.expect("committed");
        assert_eq!(status(&race, "player").await.as_deref(), Some("banned"), "The held write lands after the commit");
    });
}

#[test]
fn a_held_write_lands_after_a_rollback_and_the_after_rollback_write() {
    block_on(async {
        let race = race(false).await;
        seed(&race.database, &["player"]).await;
        let rolled_back = Arc::new(AtomicBool::new(false));
        let flag = rolled_back.clone();
        race.engine.after_rollback(Box::pin(async move {
            flag.store(true, Ordering::SeqCst);
            Ok(())
        }));

        race.engine.spy().start_transaction().await.expect("begun");
        find(&race, &["player"], true).await;
        race.engine.concurrently(PLAYERS, "player", Value::Null, ban(&race.peer, "player")).await.expect("held");
        race.engine.spy().rollback_transaction().await.expect("rolled back");

        assert!(rolled_back.load(Ordering::SeqCst), "The rollback that leaves no transaction open runs its write");
        assert_eq!(status(&race, "player").await.as_deref(), Some("banned"), "The held write lands after the rollback");
    });
}

#[test]
fn a_lock_ends_with_the_transaction_that_took_it() {
    block_on(async {
        let race = race(false).await;
        seed(&race.database, &["player"]).await;

        race.engine.spy().start_transaction().await.expect("begun");
        find(&race, &["player"], true).await;
        race.engine.spy().commit_transaction().await.expect("committed");
        race.engine.spy().start_transaction().await.expect("begun again");
        race.engine.concurrently(PLAYERS, "player", Value::Null, ban(&race.peer, "player")).await.expect("landed");

        assert_eq!(status(&race, "player").await.as_deref(), Some("banned"), "A later transaction holds no lock");
        race.engine.spy().commit_transaction().await.expect("committed");
    });
}

#[test]
fn a_peer_write_inside_the_engines_transaction_rolls_back_with_it() {
    block_on(async {
        let race = race(false).await;
        seed(&race.database, &["player"]).await;
        race.engine.spy().clear();

        race.engine.spy().start_transaction().await.expect("begun");
        ban(&race.peer, "player").await.expect("the peer writes in a savepoint of the engine's transaction");
        assert!(race.engine.spy().in_transaction(), "The peer's write leaves the engine's transaction open");
        race.engine.spy().rollback_transaction().await.expect("rolled back");

        assert_eq!(status(&race, "player").await.as_deref(), Some("active"), "The rollback undoes the peer's write");
        assert_eq!(race.engine.spy().count("startTransaction"), 1, "The peer's transactions are not the engine's");
    });
}

#[test]
fn a_standalone_engine_runs_a_transaction_callback_without_a_transaction() {
    block_on(async {
        let race = race(false).await;
        seed(&race.database, &["player"]).await;
        race.engine.standalone();
        race.engine.spy().clear();

        race.database
            .with_transaction(|| {
                let spy = race.engine.spy().clone();
                async move {
                    assert!(!spy.in_transaction(), "The callback runs without a transaction");
                    Ok(())
                }
            })
            .await
            .expect("ran");

        assert_eq!(race.engine.spy().count("startTransaction"), 0, "No transaction begins");
    });
}
