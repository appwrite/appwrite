//! Reconciliation: converging memory to the source, and covering what was discovered late.

mod common;

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::*;
use utopia_schedule::{At, Clock, Error, MemoryStore, Options, Row};
use utopia_telemetry::{Kind, MemoryTelemetry};

/// A one-shot row due at `moment`.
fn once(version: &str, moment: &str) -> Row<Spec> {
    row("job", version, on(At::new(at(moment))))
}

/// A minutely row whose definition took effect at `moment`.
fn minutely(id: &str, version: &str, moment: &str) -> Row<Spec> {
    row(id, version, cron("* * * * *")).active_from(at(moment))
}

#[tokio::test]
async fn a_full_snapshot_diff_adds_updates_and_removes() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(vec![row("a", "v1", cron("* * * * *")), row("b", "v1", every(60))]);
    let mut scheduler = started(&table, &clock, Options::default()).await;
    assert_eq!(table.made(), 2);

    scheduler.reconcile(false).await.unwrap();
    assert_eq!(table.made(), 2, "unchanged versions must not be re-made");

    // `a` is updated, `b` hard-deleted.
    table.set(vec![row("a", "v2", cron("*/2 * * * *"))]);
    scheduler.reconcile(false).await.unwrap();
    assert_eq!(table.made(), 3, "only the changed row is re-made");
    assert_eq!(scheduler.count(), 1);

    step(&mut scheduler).await;
    clock.advance(secs(120));
    let due = scheduler.tick().await.unwrap();

    assert_eq!(runs(&due), ["a@03:02:00"], "removed rows stop firing");
    assert_eq!(due[0].payload, "a", "the payload rides along");
    assert_eq!(due[0].version, "v2");
}

#[tokio::test]
async fn a_change_feed_converges_removals_only_through_a_relist_or_a_soft_delete() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(vec![row("a", "v1", every(60)), row("b", "v1", every(60))]);
    table.feed(Vec::new());
    let mut scheduler = started(&table, &clock, Options::default()).await; // the first sync is always full
    step(&mut scheduler).await;

    // `b` is hard-deleted at the source; the change feed cannot see it.
    table.set(vec![row("a", "v1", every(60))]);
    scheduler.reconcile(false).await.unwrap();
    clock.advance(secs(60));
    assert_eq!(ids(&step(&mut scheduler).await), ["a", "b"], "a change feed cannot converge a hard delete");

    scheduler.reconcile(true).await.unwrap();
    clock.advance(secs(60));
    assert_eq!(ids(&step(&mut scheduler).await), ["a"], "the relist converges the hard delete");

    // Soft deletes do flow through the change feed.
    table.feed(vec![row("a", "v2", every(60)).active(false)]);
    scheduler.reconcile(false).await.unwrap();
    clock.advance(secs(60));
    assert!(scheduler.tick().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_change_stamped_before_the_last_sync_and_saved_after_it_is_seen() {
    let clock = clock("2026-08-18 03:00:03");
    let table = Table::new(vec![once("v1", "2026-08-18 03:00:20")]);
    let mut scheduler = started(&table, &clock, Options::default()).await;
    step(&mut scheduler).await;

    // Withdrawn just before that sync read the source, and saved just after.
    table.feed(vec![once("v2", "2026-08-18 03:00:20").active(false).active_from(at("2026-08-18 03:00:02.999"))]);
    clock.advance(secs(3));
    scheduler.reconcile(false).await.unwrap();
    clock.advance(secs(20));

    assert!(scheduler.tick().await.unwrap().is_empty(), "a withdrawn one-shot must not fire");
}

#[tokio::test]
async fn a_delivered_one_shot_is_tombstoned_until_the_source_forgets_it() {
    let clock = clock("2026-08-18 03:00:00");
    let table = Table::new(vec![once("v1", "2026-08-18 03:00:30")]);
    let mut scheduler = started(&table, &clock, Options::default()).await;
    step(&mut scheduler).await;

    clock.advance(secs(45));
    assert_eq!(step(&mut scheduler).await.len(), 1);

    // The source still lists the row (the worker has not marked it done yet): it must not re-arm.
    scheduler.reconcile(false).await.unwrap();
    clock.advance(secs(30));
    assert!(step(&mut scheduler).await.is_empty());

    // A new version is a genuine reschedule.
    table.set(vec![once("v2", "2026-08-18 03:01:30")]);
    scheduler.reconcile(false).await.unwrap();
    clock.advance(secs(60)); // 03:02:15
    assert_eq!(step(&mut scheduler).await.len(), 1);

    // The row leaves a full snapshot: the tombstone is evicted, so a later row reusing the
    // same id and version schedules again.
    table.set(Vec::new());
    scheduler.reconcile(true).await.unwrap();
    table.set(vec![once("v2", "2026-08-18 03:03:00")]);
    scheduler.reconcile(false).await.unwrap();
    clock.advance(secs(60)); // 03:03:15
    assert_eq!(scheduler.tick().await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_one_shot_replaced_between_tick_and_commit_survives() {
    let clock = clock("2026-08-18 03:00:00");
    let table = Table::new(vec![once("v1", "2026-08-18 03:00:30")]);
    let mut scheduler = started(&table, &clock, Options::default()).await;
    step(&mut scheduler).await;

    clock.advance(secs(45));
    assert_eq!(scheduler.tick().await.unwrap().len(), 1, "v1 delivered, not yet committed");

    // The source reschedules the same id before the commit lands.
    table.set(vec![once("v2", "2026-08-18 03:01:30")]);
    scheduler.reconcile(false).await.unwrap();
    scheduler.commit().await.unwrap(); // retires v1 only

    clock.advance(secs(60)); // 03:01:45
    assert_eq!(dues(&step(&mut scheduler).await), ["03:01:30"], "the stale commit did not delete the replacement");
}

#[tokio::test]
async fn an_activation_moment_stops_backfill_under_an_old_watermark() {
    let clock = clock("2026-08-18 03:00:00");
    let table = Table::new(Vec::new());
    let mut scheduler = build(&table, &Arc::new(MemoryStore::new()), &clock, "leader", Options::default());
    step(&mut scheduler).await; // watermark at 03:00:00

    table.set(vec![minutely("a", "v1", "2026-08-18 03:00:30")]);
    scheduler.reconcile(false).await.unwrap();
    clock.advance(secs(120)); // the window is [03:00:00, 03:02:00), but the schedule changed at 03:00:30

    assert_eq!(dues(&scheduler.tick().await.unwrap()), ["03:01:00"], "nothing from before the schedule changed");
}

#[tokio::test]
async fn a_failed_listing_discards_the_whole_batch() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(vec![row("a", "v1", every(60)), row("b", "v1", every(60))]);
    let mut scheduler = started(&table, &clock, Options::default()).await;
    step(&mut scheduler).await;

    table.broken.store(true, Ordering::Relaxed);
    let failed = scheduler.reconcile(true).await;
    assert!(matches!(&failed, Err(Error::Source(error)) if error.to_string() == "connection lost"));

    clock.advance(secs(60));
    assert_eq!(ids(&scheduler.tick().await.unwrap()), ["a", "b"], "a failed listing must not look like a mass removal");
}

#[tokio::test]
async fn a_row_that_fails_to_make_is_skipped_and_reported() {
    let clock = clock("2026-08-18 03:00:30");
    let telemetry = MemoryTelemetry::new();
    let table = Table::new(vec![row("a", "v1", every(60)), row("bad", "v1", None), row("c", "v1", every(60))]);
    let reported = Arc::new(Mutex::new(Vec::new()));
    let sink = reported.clone();
    let mut scheduler = build(&table, &Arc::new(MemoryStore::new()), &clock, "leader", Options::default())
        .with_telemetry(&telemetry)
        .on_error(move |error, row| {
            sink.lock().unwrap().push((error.to_string(), row.map(|row| row.id.clone())));
        });

    scheduler.reconcile(false).await.unwrap();
    assert_eq!(scheduler.count(), 2, "a row that cannot be made is not loaded");
    step(&mut scheduler).await;
    clock.advance(secs(60));

    assert_eq!(ids(&scheduler.tick().await.unwrap()), ["a", "c"]);
    assert_eq!(*reported.lock().unwrap(), [("poison row".to_owned(), Some("bad".to_owned()))]);
    let errors = telemetry.points(Kind::Counter, "schedule.error.total").unwrap();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].attributes[0].1.as_str(), Some("make"));
}

#[tokio::test]
async fn without_a_handler_a_failed_row_fails_the_sync_after_the_others_loaded() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(vec![row("a", "v1", None), row("b", "v1", every(60))]);
    let mut scheduler = build(&table, &Arc::new(MemoryStore::new()), &clock, "leader", Options::default());

    assert!(matches!(scheduler.reconcile(false).await, Err(Error::Source(_))));
    step(&mut scheduler).await;

    clock.advance(secs(60));
    assert_eq!(runs(&scheduler.tick().await.unwrap()), ["b@03:01:00"]);
}

#[tokio::test]
async fn a_changed_row_that_cannot_be_built_is_paused_and_its_missed_runs_arrive_late() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(vec![row("a", "v1", every(60)), row("b", "v1", every(60))]);
    let mut scheduler = quiet(&table, &clock, Options::default()).await;
    step(&mut scheduler).await;

    table.set(vec![row("a", "v2", None), row("b", "v1", every(60))]);
    scheduler.reconcile(true).await.unwrap();
    clock.advance(secs(120));
    assert_eq!(runs(&step(&mut scheduler).await), ["b@03:01:00", "b@03:02:00"], "the old definition must not run");

    // The same version loads now: what fell due while it could not runs late, once.
    table.set(vec![row("a", "v2", every(60)), row("b", "v1", every(60))]);
    scheduler.reconcile(true).await.unwrap();
    clock.advance(secs(1));
    let due = step(&mut scheduler).await;
    assert_eq!(runs(&due), ["a@03:01:00", "a@03:02:00"]);
    assert_eq!(due[0].version, "v2");
    clock.advance(secs(60));
    assert_eq!(runs(&step(&mut scheduler).await), ["a@03:03:00", "b@03:03:00"]);
}

#[tokio::test]
async fn a_paused_row_is_covered_from_when_its_new_definition_took_effect() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(vec![row("a", "v1", every(60))]);
    let mut scheduler = quiet(&table, &clock, Options::default()).await;
    step(&mut scheduler).await;

    clock.advance(secs(60)); // 03:01:30
    let changed = |spec| vec![row("a", "v2", spec).active_from(at("2026-08-18 03:01:20"))];
    table.set(changed(None));
    scheduler.reconcile(true).await.unwrap();
    assert!(step(&mut scheduler).await.is_empty());

    clock.advance(secs(60)); // 03:02:30
    assert!(step(&mut scheduler).await.is_empty());
    table.set(changed(every(60)));
    scheduler.reconcile(true).await.unwrap();
    clock.advance(secs(1));
    assert_eq!(runs(&step(&mut scheduler).await), ["a@03:02:00"], "03:01:00 came before the change");
}

#[tokio::test]
async fn a_one_shot_that_falls_due_while_it_cannot_load_runs_late() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(Vec::new());
    table.feed(Vec::new());
    let mut scheduler = quiet(&table, &clock, Options::default()).await;
    step(&mut scheduler).await;

    // The change feed reports the row in one sync only.
    table.feed(vec![once("v1", "2026-08-18 03:00:40").active_from(at("2026-08-18 03:00:30"))]);
    *table.unreadable.lock().unwrap() = Some("job".into());
    scheduler.reconcile(false).await.unwrap();
    table.feed(Vec::new());
    clock.advance(secs(30));
    assert!(step(&mut scheduler).await.is_empty());

    *table.unreadable.lock().unwrap() = None;
    scheduler.reconcile(false).await.unwrap();
    clock.advance(secs(1));
    assert_eq!(runs(&step(&mut scheduler).await), ["job@03:00:40"]);
    clock.advance(secs(30));
    assert!(step(&mut scheduler).await.is_empty());
}

#[tokio::test]
async fn a_row_paused_during_a_tick_still_owes_what_that_tick_selected() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(vec![row("a", "v1", every(60))]);
    let mut scheduler = quiet(&table, &clock, options(1, 60)).await;
    let due = scheduler.tick().await.unwrap();
    assert_eq!(runs(&due), ["a@03:01:00"]);

    // The row changes while the run is held for its moment, so the run is not handed over.
    table.set(vec![row("a", "v2", None)]);
    scheduler.reconcile(true).await.unwrap();
    assert!(!scheduler.is_current(&due[0]));
    scheduler.commit().await.unwrap();

    clock.advance(secs(45)); // 03:01:15
    table.set(vec![row("a", "v2", every(60))]);
    scheduler.reconcile(true).await.unwrap();
    assert_eq!(runs(&step(&mut scheduler).await), ["a@03:01:00", "a@03:02:00"]);
}

#[tokio::test]
async fn late_runs_of_a_paused_row_stop_at_the_recovery_ceiling() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(vec![row("a", "v1", None)]);
    let mut scheduler = quiet(&table, &clock, Options { recover: Some(secs(120)), ..Options::default() }).await;
    step(&mut scheduler).await;

    clock.advance(secs(3600));
    table.set(vec![row("a", "v1", every(60))]);
    scheduler.reconcile(true).await.unwrap();
    assert_eq!(runs(&step(&mut scheduler).await), ["a@03:59:00", "a@04:00:00"]);
}

#[tokio::test]
async fn a_failing_row_is_tried_on_the_next_sync_and_then_less_often() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(vec![row("bad", "v1", None)]);
    table.feed(Vec::new());
    let mut scheduler = quiet(&table, &clock, Options::default()).await;

    let mut tried = Vec::new();
    for sync in 1..=100 {
        let made = table.made();
        scheduler.reconcile(false).await.unwrap();
        if table.made() > made {
            tried.push(sync);
        }
    }
    assert_eq!(tried, [1, 3, 7, 15, 31, 61, 91]);
}

#[tokio::test]
async fn a_failed_load_fails_only_its_batch() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new((0..1200).map(|at| row(&format!("{at:04}"), "v1", every(60))).collect());
    *table.unreadable.lock().unwrap() = Some("0700".into());
    let mut scheduler = quiet(&table, &clock, Options::default()).await;

    let sizes: Vec<usize> = table.loads.lock().unwrap().iter().map(Vec::len).collect();
    assert_eq!(sizes, [500, 500, 200]);
    assert_eq!(scheduler.count(), 700);

    *table.unreadable.lock().unwrap() = None;
    scheduler.reconcile(true).await.unwrap();
    assert_eq!(scheduler.count(), 1200);
    assert_eq!(table.loads.lock().unwrap().len(), 4, "only the failed batch is loaded again");
}

#[tokio::test]
async fn a_load_that_hangs_is_dropped_and_tried_again() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(vec![row("a", "v1", every(60))]);
    table.stuck.store(true, Ordering::Relaxed);
    let options = Options { load: Duration::from_millis(20), ..Options::default() };
    let mut scheduler = build(&table, &Arc::new(MemoryStore::new()), &clock, "leader", options);

    let failed = scheduler.reconcile(true).await.unwrap_err();
    assert_eq!(failed.to_string(), "the source took longer than 20ms");
    assert_eq!(scheduler.count(), 0);

    table.stuck.store(false, Ordering::Relaxed);
    scheduler.reconcile(true).await.unwrap();
    assert_eq!(scheduler.count(), 1);
}

#[tokio::test]
async fn a_row_that_is_gone_is_discarded_and_no_failure() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(vec![row("a", "v1", every(60)), row("b", "v1", every(60))]);
    let mut scheduler = started(&table, &clock, Options::default()).await;
    step(&mut scheduler).await;

    table.gone.lock().unwrap().push("a".into());
    table.set(vec![row("a", "v2", every(60)), row("b", "v1", every(60))]);
    scheduler.reconcile(true).await.unwrap();

    clock.advance(secs(60));
    assert_eq!(runs(&step(&mut scheduler).await), ["b@03:01:00"]);
    assert_eq!(*table.discarded.lock().unwrap(), ["a"]);
}

#[tokio::test]
async fn a_failed_read_never_discards() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(vec![row("a", "v1", None), row("b", "v1", every(60))]);
    *table.unreadable.lock().unwrap() = Some("b".into());
    let mut scheduler = quiet(&table, &clock, Options::default()).await;
    *table.unreadable.lock().unwrap() = None;
    scheduler.reconcile(true).await.unwrap();

    assert_eq!(scheduler.count(), 1);
    assert!(table.discarded.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_failed_discard_is_tried_again_only_while_the_row_is_still_gone() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(vec![row("a", "v1", every(60)), row("b", "v1", every(60))]);
    table.gone.lock().unwrap().extend(["a".into(), "b".into()]);
    table.undeletable.store(true, Ordering::Relaxed);
    table.feed(Vec::new());
    let mut scheduler = quiet(&table, &clock, Options::default()).await;
    assert_eq!(*table.discarded.lock().unwrap(), ["a", "b"]);

    // What `b` refers to is back before the retry.
    table.gone.lock().unwrap().retain(|id| id != "b");
    table.undeletable.store(false, Ordering::Relaxed);
    scheduler.reconcile(false).await.unwrap();
    assert_eq!(*table.discarded.lock().unwrap(), ["a", "b", "a"]);
    assert_eq!(scheduler.count(), 1);
}

#[tokio::test]
async fn a_one_shot_due_sooner_than_the_sync_lag_fires_late() {
    // A row created with a near-immediate due time is discovered by a sync that runs after the
    // watermark already passed the due time. Coverage from the row's activation moment
    // delivers it late, not never.
    let clock = clock("2026-08-18 03:00:00");
    let table = Table::new(Vec::new());
    let mut scheduler = started(&table, &clock, Options::default()).await;
    step(&mut scheduler).await;
    clock.advance(secs(10)); // the watermark moves to 03:00:10
    step(&mut scheduler).await;

    // Created at 03:00:02, due 03:00:04, first seen by this sync.
    table.set(vec![once("v1", "2026-08-18 03:00:04").active_from(at("2026-08-18 03:00:02"))]);
    scheduler.reconcile(false).await.unwrap();
    clock.advance(secs(1)); // 03:00:11

    assert_eq!(dues(&step(&mut scheduler).await), ["03:00:04"]);

    // Covered exactly once: nothing re-delivers on later ticks.
    clock.advance(secs(5));
    assert!(scheduler.tick().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_row_discovered_between_syncs_is_covered_from_when_it_took_effect() {
    let clock = clock("2026-08-18 03:05:10");
    let table = Table::new(Vec::new());
    // A sync has already happened, so the scheduler knows when it last looked: anything
    // appearing after that is genuinely new to it.
    let mut scheduler = started(&table, &clock, Options::default()).await;
    step(&mut scheduler).await; // watermark at 03:05:10

    clock.advance(secs(50)); // 03:06:00
    table.set(vec![minutely("a", "v1", "2026-08-18 03:05:30")]);
    scheduler.reconcile(false).await.unwrap();
    clock.advance(secs(15)); // 03:06:15

    assert_eq!(dues(&step(&mut scheduler).await), ["03:06:00"], "coverage reaches back past the watermark it missed");

    clock.advance(secs(60)); // 03:07:15
    assert_eq!(dues(&scheduler.tick().await.unwrap()), ["03:07:00"], "then the entry rides the watermark");
}

/// The cadences of the handover cases: a minute a tick, a two minute lease.
fn handover() -> Options {
    Options { tick: secs(60), lease: Some(secs(120)), ..Options::default() }
}

#[tokio::test]
async fn a_sync_after_a_tick_does_not_claim_that_tick_saw_it() {
    // A driver that reconciles between tick() and commit() must not have the commit claim the
    // window was selected from that newer read. The replacement below appeared after the
    // window was chosen, so nothing in the pending tick covers it, and a successor has to
    // know that.
    let clock = clock("2026-08-18 03:05:00");
    let store = Arc::new(MemoryStore::new());
    let table = Table::new(vec![minutely("a", "v1", "2026-08-18 03:00:00")]);
    let options = || Options {
        tick: secs(60),
        lead: secs(120),
        recover: Some(secs(600)),
        lease: Some(secs(360)),
        ..Options::default()
    };

    let mut predecessor = build(&table, &store, &clock, "predecessor", options());
    predecessor.reconcile(false).await.unwrap(); // read at 03:05:00
    predecessor.tick().await.unwrap(); // the window is selected here, out to 03:07:00
    clock.advance(secs(20)); // 03:05:20
    table.set(vec![minutely("a", "v2", "2026-08-18 03:05:20")]);
    predecessor.reconcile(false).await.unwrap(); // read at 03:05:20, after the window was chosen
    predecessor.commit().await.unwrap(); // coverage to 03:07:00, from the 03:05:00 read

    clock.advance(secs(400)); // 03:12:00: the claim has expired
    let mut successor = build(&table, &store, &clock, "successor", options());
    successor.reconcile(false).await.unwrap();

    let due = dues(&successor.tick().await.unwrap());
    assert!(due.contains(&"03:06:00".to_owned()), "the replacement is owed the runs chosen before it existed: {due:?}");
}

#[tokio::test]
async fn a_successor_does_not_replay_what_its_predecessor_already_ran() {
    // Coverage runs past the last read of the source: the predecessor read at 03:05:00 and
    // committed coverage to 03:07:00 for a schedule it already held. A successor must not run
    // those again just because they sit after that read.
    let clock = clock("2026-08-18 03:05:00");
    let store = Arc::new(MemoryStore::new());
    let table = Table::new(vec![minutely("known", "v1", "2026-08-18 03:01:00")]);

    let mut predecessor = build(&table, &store, &clock, "predecessor", handover());
    predecessor.reconcile(false).await.unwrap(); // source read at 03:05:00
    clock.advance(secs(120)); // 03:07:00
    step(&mut predecessor).await; // coverage to 03:07:00, read to 03:05:00

    clock.advance(secs(130)); // 03:09:10: the claim has expired
    let mut successor = build(&table, &store, &clock, "successor", handover());
    successor.reconcile(false).await.unwrap();

    // 03:07:00 belongs to the successor: windows are half-open.
    assert_eq!(runs(&successor.tick().await.unwrap()), ["known@03:07:00", "known@03:08:00", "known@03:09:00"]);
}

#[tokio::test]
async fn a_successor_covers_what_its_predecessor_never_saw() {
    // The window a single watermark cannot describe: a predecessor committed coverage up to
    // 03:07:00, but last read the source at 03:05:00, so a schedule created at 03:05:30 was
    // never in its view. Its 03:06:00 run falls inside the committed window.
    let clock = clock("2026-08-18 03:05:00");
    let store = Arc::new(MemoryStore::new());
    let table = Table::new(Vec::new());

    let mut predecessor = build(&table, &store, &clock, "predecessor", handover());
    predecessor.reconcile(false).await.unwrap(); // reads an empty source at 03:05:00
    clock.advance(secs(120)); // 03:07:00
    step(&mut predecessor).await;

    table.set(vec![minutely("late", "v1", "2026-08-18 03:05:30")]);
    clock.advance(secs(130)); // 03:09:10: the predecessor is gone, its claim expired
    let mut successor = build(&table, &store, &clock, "successor", handover());
    successor.reconcile(false).await.unwrap();

    assert_eq!(
        runs(&successor.tick().await.unwrap()),
        ["late@03:06:00", "late@03:07:00", "late@03:08:00", "late@03:09:00"],
        "every run since the row appeared, starting inside the committed window"
    );
}

#[tokio::test]
async fn a_cold_start_does_not_replay_history_for_every_schedule() {
    // Reaching back to each row's own activation moment on the first sync would re-run
    // everything edited within the recovery ceiling, for the whole fleet, on every restart.
    let clock = clock("2026-08-18 03:05:10");
    let store = Arc::new(MemoryStore::new());
    let table =
        Table::new(vec![minutely("a", "v1", "2026-08-18 03:01:00"), minutely("b", "v1", "2026-08-18 02:00:00")]);

    let mut predecessor = build(&table, &store, &clock, "replacement", Options::default());
    predecessor.reconcile(false).await.unwrap();
    step(&mut predecessor).await; // watermark at 03:05:10, source read at 03:05:10

    let mut replacement = build(&table, &store, &clock, "replacement", Options::default());
    replacement.reconcile(false).await.unwrap();
    clock.advance(secs(65)); // 03:06:15

    assert_eq!(runs(&replacement.tick().await.unwrap()), ["a@03:06:00", "b@03:06:00"]);
}

#[tokio::test]
async fn a_replacement_is_covered_from_its_own_change_time_across_a_commit() {
    // A recurring row replaced between tick() and commit() keeps its own coverage, so the next
    // tick covers the replacement from its change time even though the watermark has passed
    // it. That repeats a run the previous definition already made, which is the deliberate
    // direction of the trade: the repeat carries the same key, so a consumer absorbs it.
    let clock = clock("2026-08-18 03:05:10");
    let table = Table::new(Vec::new());
    let mut scheduler = started(&table, &clock, Options::default()).await;
    step(&mut scheduler).await; // watermark at 03:05:10

    clock.advance(secs(50)); // 03:06:00
    table.set(vec![minutely("a", "v1", "2026-08-18 03:05:30")]);
    scheduler.reconcile(false).await.unwrap();
    clock.advance(secs(15)); // 03:06:15
    let under_v1 = scheduler.tick().await.unwrap();
    assert_eq!(dues(&under_v1), ["03:06:00"]);

    // The source replaces the row before the commit lands.
    table.set(vec![minutely("a", "v2", "2026-08-18 03:05:45")]);
    scheduler.reconcile(false).await.unwrap();
    scheduler.commit().await.unwrap(); // the watermark advances to 03:06:15 regardless

    clock.advance(secs(60)); // 03:07:15
    let under_v2 = step(&mut scheduler).await;
    assert_eq!(dues(&under_v2), ["03:06:00", "03:07:00"]);
    assert_eq!(under_v1[0].key(), under_v2[0].key(), "the repeat is the same run");

    // Bounded to one span: the coverage is consumed.
    clock.advance(secs(60));
    assert_eq!(dues(&scheduler.tick().await.unwrap()), ["03:08:00"]);
}

#[tokio::test]
async fn a_thousand_schedules_deliver_exactly_once_under_tick_jitter() {
    let clock = clock("2026-08-18 03:00:00");
    let names: Vec<String> = (0..1000).map(|i| format!("fn-{i}")).collect();
    let table = Table::new(names.iter().map(|id| row(id, "1", every(60))).collect());
    let mut scheduler = started(&table, &clock, Options::default()).await;

    // Ticks of anything from a millisecond to a second and a half, for a little over ten minutes.
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut counts = std::collections::HashMap::<String, usize>::new();
    while clock.now() < at("2026-08-18 03:10:30") {
        for occurrence in step(&mut scheduler).await {
            *counts.entry(occurrence.key()).or_default() += 1;
        }
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        clock.advance(std::time::Duration::from_micros(1_000 + seed % 1_500_000));
    }

    assert_eq!(counts.len(), 1000 * 11, "every schedule ran on each of the eleven minutes from 03:00 to 03:10");
    assert!(counts.values().all(|count| *count == 1), "and none of them twice");
}
