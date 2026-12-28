//! The loop: tiled windows, at-least-once delivery, bounded catch-up, leadership and fencing.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::*;
use time::OffsetDateTime;
use tokio::time::Instant;
use utopia_schedule::{At, Claim, Clock, Cron, Error, MemoryStore, Occurrence, Options, Scheduler, Shifted, Store};
use utopia_telemetry::{Kind, MemoryTelemetry};

/// What a handler saw, shared with the test.
type Seen<T> = Arc<Mutex<Vec<T>>>;

fn recorded(telemetry: &MemoryTelemetry, kind: Kind, name: &str) -> Vec<f64> {
    telemetry.values(kind, name).unwrap_or_default().into_iter().map(|value| value.as_f64()).collect()
}

#[tokio::test]
async fn a_tick_phase_drifting_across_minute_boundaries_drops_nothing() {
    // Regression for a production incident: the tick phase sat just before a minute boundary
    // and crept ~1.5ms per tick across it. A "now"-based scheduler dropped ~90% of runs for 45
    // minutes; tiled windows must deliver every occurrence exactly once.
    let clock = clock("2026-08-17 15:53:59.773");
    let table = Table::new(rows([("fn", cron("*/5 * * * *"))]));
    let mut scheduler = started(&table, &clock, options(60, 0)).await;

    let mut delivered = Vec::new();
    for _ in 0..60 {
        delivered.extend(dues(&step(&mut scheduler).await));
        clock.advance(Duration::from_micros(60_001_500)); // a sleep resumes late, never early
    }

    let slots = ["55", "00", "05", "10", "15", "20", "25", "30", "35", "40", "45", "50"];
    let expected: Vec<String> =
        slots.iter().enumerate().map(|(i, minute)| format!("{}:{minute}:00", if i == 0 { 15 } else { 16 })).collect();
    assert_eq!(delivered, expected);
}

#[tokio::test]
async fn a_restart_on_shared_state_backfills_the_gap() {
    let clock = clock("2026-08-18 03:00:30");
    let store = Arc::new(MemoryStore::new());
    let table = Table::new(rows([("fn", every(60))]));
    let mut scheduler = build(&table, &store, &clock, "first", options(1, 0));
    scheduler.reconcile(false).await.unwrap();
    step(&mut scheduler).await;

    // The process dies for 3 minutes; a replacement takes the expired claim and delivers every
    // occurrence its predecessor missed.
    clock.advance(secs(185));
    let mut replacement = build(&table, &store, &clock, "replacement", options(1, 0));
    replacement.reconcile(false).await.unwrap();

    assert_eq!(dues(&replacement.tick().await.unwrap()), ["03:01:00", "03:02:00", "03:03:00"]);
}

#[tokio::test]
async fn a_replacement_whose_first_load_fails_still_sends_the_gap_once() {
    let clock = clock("2026-12-22 10:49:53");
    let store = Arc::new(MemoryStore::new());
    let table = Table::new(rows([("fn", cron("* * * * *"))]));
    let mut first = build(&table, &store, &clock, "first", options(1, 0));
    first.reconcile(false).await.unwrap();
    step(&mut first).await;

    // The replacement starts after a due moment, and the source answers only its third listing.
    clock.advance(secs(67));
    table.broken.store(true, Ordering::Relaxed);
    let listings = AtomicUsize::new(0);
    table.before_snapshot(move |table| {
        if listings.fetch_add(1, Ordering::Relaxed) == 2 {
            table.broken.store(false, Ordering::Relaxed);
        }
    });
    let mut replacement = build(&table, &store, &clock, "replacement", options(1, 0)).on_error(|_, _| ());

    let stop = stopper();
    let mut delivered = Vec::new();
    replacement
        .run(
            async |batch| {
                delivered.extend(dues(&batch));
                if delivered.len() == 3 {
                    stop.notify_one();
                }
                Ok(())
            },
            stop.notified(),
        )
        .await
        .unwrap();

    assert_eq!(delivered, ["10:50:00", "10:51:00", "10:52:00"]);
}

#[tokio::test]
async fn the_recovery_ceiling_caps_the_catch_up_burst() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(rows([("fn", every(60))]));
    let mut scheduler = started(&table, &clock, Options { recover: Some(secs(120)), ..options(1, 0) }).await;
    step(&mut scheduler).await;

    clock.advance(secs(3600));

    assert_eq!(dues(&scheduler.tick().await.unwrap()), ["03:59:00", "04:00:00"]);
}

#[tokio::test]
async fn a_tick_without_a_commit_delivers_again() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(rows([("fn", every(60))]));
    let mut scheduler = started(&table, &clock, options(1, 0)).await;
    step(&mut scheduler).await;

    clock.advance(secs(60));
    let first = scheduler.tick().await.unwrap();
    let again = scheduler.tick().await.unwrap();

    assert_eq!(runs(&first), ["fn@03:01:00"]);
    assert_eq!(runs(&again), runs(&first));
    assert!(scheduler.commit().await.unwrap());
    assert!(scheduler.tick().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_one_shot_delivers_once_and_is_dropped() {
    let clock = clock("2026-08-18 03:00:00");
    let table = Table::new(rows([("delayed", on(At::new(clock.now() + secs(30))))]));
    let mut scheduler = started(&table, &clock, options(1, 0)).await;
    step(&mut scheduler).await;

    clock.advance(secs(45));
    assert_eq!(ids(&step(&mut scheduler).await), ["delayed"]);
    assert_eq!(scheduler.count(), 0, "a delivered one-shot is retired");

    clock.advance(secs(600));
    assert!(scheduler.tick().await.unwrap().is_empty());
}

#[tokio::test]
async fn occurrences_are_ordered_oldest_first_across_schedules() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(rows([("b-minutely", cron("* * * * *")), ("a-half-minute", every(30))]));
    let mut scheduler = started(&table, &clock, options(1, 0)).await;
    step(&mut scheduler).await;

    clock.advance(secs(90));

    assert_eq!(
        runs(&scheduler.tick().await.unwrap()),
        [
            "a-half-minute@03:00:30", // exactly on the inclusive window start
            "a-half-minute@03:01:00",
            "b-minutely@03:01:00",
            "a-half-minute@03:01:30",
        ]
    );
}

#[tokio::test]
async fn runs_sharing_a_moment_are_ordered_by_id() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(rows([("10", every(60)), ("9", every(60)), ("a", every(60))]));
    let mut scheduler = started(&table, &clock, options(1, 0)).await;
    step(&mut scheduler).await;

    clock.advance(secs(31));
    let due = scheduler.tick().await.unwrap();

    assert_eq!(ids(&due), ["10", "9", "a"]);
    assert!(scheduler.is_current(&due[0]));
    assert_eq!(due[0].key(), "10@1787022060.000000");
}

#[tokio::test]
async fn the_watermark_never_rewinds_when_the_clock_steps_back() {
    let clock = clock("2026-08-18 03:02:30");
    let table = Table::new(rows([("fn", every(60))]));
    let mut scheduler = started(&table, &clock, options(1, 0)).await;
    step(&mut scheduler).await;

    clock.advance(secs(60));
    assert_eq!(dues(&step(&mut scheduler).await), ["03:03:00"]);

    clock.rewind(secs(90));
    assert!(step(&mut scheduler).await.is_empty());

    // Real time passes the committed edge again: 03:03:00 is not delivered a second time.
    clock.advance(secs(150));
    assert_eq!(dues(&scheduler.tick().await.unwrap()), ["03:04:00"]);
}

#[tokio::test]
async fn a_lead_selects_occurrences_ahead_of_now() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(rows([("fn", cron("*/15 * * * *"))]));
    let mut scheduler = started(&table, &clock, options(1, 60)).await;
    assert!(step(&mut scheduler).await.is_empty(), "03:15 is beyond the first window");

    clock.advance(secs(14 * 60)); // 03:14:30
    let due = scheduler.tick().await.unwrap();

    assert_eq!(dues(&due), ["03:15:00"]);
    assert!(due[0].due > clock.now());
}

#[tokio::test]
async fn run_delivers_on_a_wall_anchored_cadence_until_stopped() {
    let clock = clock("2026-01-01 00:00:30");
    let table = Table::new(rows([("minutely", cron("* * * * *"))]));
    let mut scheduler = started(&table, &clock, options(60, 0)).await;

    let seen: Seen<(String, String)> = Seen::default();
    let stop = stopper();
    scheduler
        .run(
            async |batch| {
                let mut seen = seen.lock().unwrap();
                seen.extend(batch.iter().map(|occurrence| (time(occurrence.due), time(clock.now()))));
                if seen.len() == 2 {
                    stop.notify_one();
                }
                Ok(())
            },
            stop.notified(),
        )
        .await
        .unwrap();

    // Each occurrence is handled on the tick after its minute closes, and ticks land on
    // wall-clock minute boundaries.
    let seen = seen.lock().unwrap();
    let seen: Vec<_> = seen.iter().map(|(due, handed)| (due.as_str(), handed.as_str())).collect();
    assert_eq!(seen, [("00:01:00", "00:02:00"), ("00:02:00", "00:03:00")]);
}

#[tokio::test]
async fn a_standby_takes_over_when_the_claim_expires() {
    let clock = clock("2026-01-01 00:00:30");
    let store = Arc::new(MemoryStore::new());
    // Another instance holds the claim for the next 120 seconds.
    assert!(store.swap(None, &Claim::new("incumbent", clock.now() + secs(120))).await.unwrap());

    let table = Table::new(rows([("minutely", cron("* * * * *"))]));
    let mut scheduler = build(&table, &store, &clock, "standby", options(60, 0));
    scheduler.reconcile(false).await.unwrap();

    let delivered: Seen<String> = Seen::default();
    let stop = stopper();
    scheduler
        .run(
            async |batch| {
                delivered.lock().unwrap().extend(dues(&batch));
                stop.notify_one();
                Ok(())
            },
            stop.notified(),
        )
        .await
        .unwrap();

    // Idle at 00:00:30 and 00:01:30; the claim expires at 00:02:30, so the first covered
    // minute is 00:03.
    assert_eq!(*delivered.lock().unwrap(), ["00:03:00"]);

    // Stopping released the claim but kept the watermark, so the next instance resumes
    // coverage instead of waiting out the lease.
    let claim = store.load().await.unwrap().unwrap();
    assert_eq!(claim.token, "");
    assert!(claim.covered_until.is_some());
}

#[tokio::test]
async fn a_deposed_leaders_commit_is_fenced() {
    let clock = clock("2026-08-18 03:00:30");
    let store = Arc::new(MemoryStore::new());
    let telemetry = MemoryTelemetry::new();
    let table = Table::new(rows([("fn", cron("* * * * *"))]));
    let mut leader = build(&table, &store, &clock, "leader", options(1, 0)).with_telemetry(&telemetry);
    leader.reconcile(false).await.unwrap();
    step(&mut leader).await; // claim held, expires at 03:01:30

    clock.advance(secs(60)); // 03:01:30
    assert_eq!(dues(&leader.tick().await.unwrap()), ["03:01:00"], "in flight, not yet committed");

    // The leader stalls past its lease; a standby takes over and commits further coverage.
    clock.advance(secs(61)); // 03:02:31
    let mut standby = build(&table, &store, &clock, "standby", options(1, 0));
    standby.reconcile(false).await.unwrap();
    // The handover re-covers the in-flight window: duplicates, never losses.
    assert_eq!(dues(&step(&mut standby).await), ["03:01:00", "03:02:00"]);
    let watermark = store.load().await.unwrap().unwrap().covered_until;

    // The deposed leader's late commit is fenced: no write, no rewind.
    assert!(!leader.commit().await.unwrap());
    let claim = store.load().await.unwrap().unwrap();
    assert_eq!((claim.token.as_str(), claim.covered_until), ("standby", watermark));
    assert!(leader.tick().await.unwrap().is_empty(), "a deposed leader must not dispatch");
    assert_eq!(
        recorded(&telemetry, Kind::Counter, "schedule.error.total"),
        [1.0],
        "losing the claim mid-tick must be visible, not silent"
    );
}

/// Tokio's paused time read as wall-clock time, so loops running side by side share it.
struct PausedClock(OffsetDateTime, Instant);

impl Clock for PausedClock {
    fn now(&self) -> OffsetDateTime {
        self.0 + self.1.elapsed()
    }

    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        tokio::time::sleep(duration)
    }
}

#[tokio::test(start_paused = true)]
async fn replicas_overlapping_in_a_rollout_send_a_slow_batch_once() {
    // A minute's batch takes 45 seconds to send on a claim of 3. Unrenewed, the second replica
    // took it over and sent the batch again, then the first did, until one of them stopped.
    let clock = Arc::new(PausedClock(at("2026-08-18 03:00:30"), Instant::now()));
    let store = Arc::new(MemoryStore::new());
    let ids: Vec<String> = (0..275).map(|id| format!("fn{id:03}")).collect();
    let table = Table::new(ids.iter().map(|id| row(id, "1", cron("* * * * *"))).collect());
    let sent: Seen<(String, &str)> = Seen::default();

    let replica = |token: &'static str, starts: u64, stops: u64| {
        let options = Options { token: Some(token.into()), ..Options::default() };
        let mut scheduler = Scheduler::new(table.clone(), store.clone(), clock.clone(), options).unwrap();
        let sent = sent.clone();
        async move {
            tokio::time::sleep(secs(starts)).await;
            let send = async |batch: Vec<Occurrence<String>>| {
                for occurrence in batch {
                    tokio::time::sleep(Duration::from_millis(165)).await;
                    sent.lock().unwrap().push((occurrence.key(), token));
                }
                Ok(())
            };
            scheduler.run(send, tokio::time::sleep(secs(stops - starts))).await.unwrap();
        }
    };
    // The second starts, and the first is told to stop, while the 03:01 batch is being sent.
    tokio::join!(replica("first", 0, 40), replica("second", 35, 100));

    let sent = sent.lock().unwrap();
    let minute = |due: &str, token| -> Vec<(String, &str)> {
        let due = at(due);
        ids.iter().map(|id| (Occurrence::new(id.as_str(), due, "").key(), token)).collect()
    };
    let expected = [minute("2026-08-18 03:01:00", "first"), minute("2026-08-18 03:02:00", "second")].concat();
    assert_eq!(*sent, expected);
}

#[tokio::test]
async fn a_retrying_loop_keeps_its_claim_while_it_retries() {
    // The documented retry pattern ticks without committing until the handler succeeds. Were a
    // commit the only thing renewing the claim, a retry loop longer than the lease would lose
    // leadership to a standby and could then never commit.
    let clock = clock("2026-08-18 03:00:30");
    let store = Arc::new(MemoryStore::new());
    let table = Table::new(rows([("fn", cron("* * * * *"))]));
    let minute_lease = || Options { lease: Some(secs(60)), ..Options::default() };
    let mut leader = build(&table, &store, &clock, "leader", minute_lease());
    leader.reconcile(false).await.unwrap();
    step(&mut leader).await; // claim expires 03:01:30
    let mut standby = build(&table, &store, &clock, "standby", minute_lease());
    standby.reconcile(false).await.unwrap();

    // Two failed attempts, 40 seconds apart, neither committing.
    for _ in 0..2 {
        clock.advance(secs(40));
        assert!(!leader.tick().await.unwrap().is_empty(), "the retry keeps re-selecting its window");
        assert!(standby.tick().await.unwrap().is_empty(), "the claim must still be held while retrying");
    }

    // 80 seconds after the last commit, past the original lease, the retry succeeds.
    leader.tick().await.unwrap();
    assert!(leader.commit().await.unwrap());
    assert_eq!(store.load().await.unwrap().unwrap().token, "leader");
}

#[tokio::test]
async fn the_handler_receives_each_due_moment_when_it_falls_due() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(rows([("b", cron("* * * * *")), ("a", every(30))]));
    let mut scheduler = started(&table, &clock, options(60, 0)).await;

    let batches: Seen<Vec<String>> = Seen::default();
    let stop = stopper();
    scheduler
        .run(
            async |batch| {
                let mut batches = batches.lock().unwrap();
                batches.push(runs(&batch));
                if batches.len() == 3 {
                    stop.notify_one();
                }
                Ok(())
            },
            stop.notified(),
        )
        .await
        .unwrap();

    // Everything sharing a moment arrives together, and an empty window never calls the handler.
    assert_eq!(*batches.lock().unwrap(), [vec!["a@03:00:30"], vec!["a@03:01:00", "b@03:01:00"], vec!["a@03:01:30"]]);
}

/// The options of a loop that selects a minute ahead and holds each run until it is due.
fn ahead() -> Options {
    Options { tick: secs(60), sync: secs(5), lead: secs(60), lease: Some(secs(300)), ..Options::default() }
}

#[tokio::test]
async fn an_occurrence_selected_ahead_is_held_until_it_is_due() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(rows([("fn", cron("* * * * *"))]));
    let mut scheduler = started(&table, &clock, ahead()).await;

    let seen: Seen<String> = Seen::default();
    let stop = stopper();
    scheduler
        .run(
            async |batch| {
                let handed = time(clock.now());
                seen.lock().unwrap().extend(dues(&batch).iter().map(|due| format!("{due} handed over at {handed}")));
                stop.notify_one();
                Ok(())
            },
            stop.notified(),
        )
        .await
        .unwrap();

    assert_eq!(*seen.lock().unwrap(), ["03:01:00 handed over at 03:01:00"]);
}

#[tokio::test]
async fn shifted_schedules_spread_across_the_tick_they_fall_in() {
    // A burst that all falls due in the same second is what makes a scheduler's punctuality
    // someone else's outage. A source spreads it by shifting each schedule, and delivery
    // follows the due times.
    let clock = clock("2026-08-18 03:00:00");
    let minutely = || Cron::new("* * * * *").unwrap();
    let table = Table::new(rows([
        ("a", on(Shifted::later(minutely(), secs(0)))),
        ("b", on(Shifted::later(minutely(), secs(20)))),
        ("c", on(Shifted::later(minutely(), secs(40)))),
    ]));
    let mut scheduler = started(&table, &clock, ahead()).await;

    let seen: Seen<String> = Seen::default();
    let stop = stopper();
    scheduler
        .run(
            async |batch| {
                let mut seen = seen.lock().unwrap();
                seen.extend(batch.iter().map(|occurrence| format!("{} at {}", occurrence.id, time(clock.now()))));
                if seen.len() == 3 {
                    stop.notify_one();
                }
                Ok(())
            },
            stop.notified(),
        )
        .await
        .unwrap();

    assert_eq!(*seen.lock().unwrap(), ["a at 03:00:00", "b at 03:00:20", "c at 03:00:40"]);
}

#[tokio::test]
async fn the_window_is_not_committed_until_the_held_back_runs_have_gone_out() {
    let clock = clock("2026-08-18 03:00:00");
    let store = Arc::new(MemoryStore::new());
    let table = Table::new(rows([("held", on(Shifted::later(Cron::new("* * * * *").unwrap(), secs(30))))]));
    let mut scheduler = build(&table, &store, &clock, "leader", ahead());
    scheduler.reconcile(false).await.unwrap();
    step(&mut scheduler).await;
    let watermark = store.load().await.unwrap().unwrap().covered_until.unwrap();

    let at_hand_over = Arc::new(Mutex::new(None));
    let stop = stopper();
    scheduler
        .run(
            async |_| {
                let claim = store.load().await?;
                *at_hand_over.lock().unwrap() = claim.and_then(|claim| claim.covered_until);
                stop.notify_one();
                Ok(())
            },
            stop.notified(),
        )
        .await
        .unwrap();

    assert_eq!(*at_hand_over.lock().unwrap(), Some(watermark), "still uncommitted while its run waited");
    let committed = store.load().await.unwrap().unwrap().covered_until.unwrap();
    assert!(committed > watermark, "and committed once the held-back run had gone out");
}

#[tokio::test]
async fn a_run_cancelled_while_it_waited_is_not_handed_over() {
    let clock = clock("2026-08-18 03:00:00");
    let half_past = || on(Shifted::later(Cron::new("* * * * *").unwrap(), secs(30)));
    let table = Table::new(rows([("doomed", half_past()), ("kept", half_past())]));
    let mut scheduler = started(&table, &clock, ahead()).await;

    // The source drops the row ten seconds into the wait for its run.
    let cancelled_at = at("2026-08-18 03:00:10");
    let now = clock.clone();
    table.before_snapshot(move |table| {
        if now.now() >= cancelled_at {
            table.set(rows([("kept", half_past())]));
        }
    });

    let handed: Seen<String> = Seen::default();
    let stop = stopper();
    scheduler
        .run(
            async |batch| {
                handed.lock().unwrap().extend(batch.into_iter().map(|occurrence| occurrence.payload));
                stop.notify_one();
                Ok(())
            },
            stop.notified(),
        )
        .await
        .unwrap();

    assert_eq!(*handed.lock().unwrap(), ["kept"]);
}

#[tokio::test]
async fn a_deposed_leader_does_not_hand_over_what_it_was_holding_back() {
    let clock = clock("2026-08-18 03:00:00");
    let store = Arc::new(MemoryStore::new());
    let table = Table::new(rows([("fn", on(Shifted::later(Cron::new("* * * * *").unwrap(), secs(30))))]));
    let mut scheduler = build(&table, &store, &clock, "leader", ahead());
    scheduler.reconcile(false).await.unwrap();

    // Ten seconds into the wait, a successor takes the claim.
    let stolen_at = at("2026-08-18 03:00:10");
    let stop = stopper();
    let (now, claims, stopping) = (clock.clone(), store.clone(), stop.clone());
    table.before_snapshot(move |_| {
        if now.now() >= stolen_at {
            let successor = Claim::new("successor", now.now() + secs(300));
            if ready(claims.swap(Some("leader"), &successor)) {
                stopping.notify_one();
            }
        }
    });

    let handed = Arc::new(Mutex::new(0));
    scheduler
        .run(
            async |batch| {
                *handed.lock().unwrap() += batch.len();
                Ok(())
            },
            stop.notified(),
        )
        .await
        .unwrap();

    assert_eq!(*handed.lock().unwrap(), 0, "the successor owns this window now");
    assert_eq!(
        store.load().await.unwrap().unwrap().token,
        "successor",
        "and the deposed leader did not write over its claim"
    );
}

#[tokio::test]
async fn a_slow_catch_up_keeps_its_claim_alive() {
    let clock = clock("2026-08-18 03:00:30");
    let store = Arc::new(MemoryStore::new());
    let table = Table::new(rows([("fn", every(60))]));
    let mut scheduler = build(&table, &store, &clock, "leader", Options { recover: Some(secs(600)), ..options(1, 0) });
    scheduler.reconcile(false).await.unwrap();
    step(&mut scheduler).await;

    // Ten minutes are missed, and each takes 20 seconds to hand over: over three leases in all.
    clock.advance(secs(600));
    let handed = Arc::new(Mutex::new(0));
    let stop = stopper();
    scheduler
        .run(
            async |batch| {
                *handed.lock().unwrap() += batch.len();
                clock.advance(secs(20));
                let claim = store.load().await.unwrap().unwrap();
                assert!(claim.expires_at > clock.now(), "the claim lapsed mid catch-up");
                stop.notify_one();
                Ok(())
            },
            stop.notified(),
        )
        .await
        .unwrap();

    assert_eq!(*handed.lock().unwrap(), 10);
}

#[tokio::test]
async fn a_leader_deposed_mid_catch_up_stops_handing_over() {
    let clock = clock("2026-08-18 03:00:30");
    let store = Arc::new(MemoryStore::new());
    let table = Table::new(rows([("fn", every(60))]));
    let mut scheduler = build(&table, &store, &clock, "leader", Options { recover: Some(secs(600)), ..options(1, 0) });
    scheduler.reconcile(false).await.unwrap();
    step(&mut scheduler).await;

    // The first hand-over of the catch-up stalls past the lease and a successor takes the claim.
    clock.advance(secs(600));
    let handed = Arc::new(Mutex::new(0));
    let stop = stopper();
    scheduler
        .run(
            async |batch| {
                *handed.lock().unwrap() += batch.len();
                clock.advance(secs(61));
                let successor = Claim::new("successor", clock.now() + secs(300));
                assert!(store.swap(Some("leader"), &successor).await.unwrap());
                stop.notify_one();
                Ok(())
            },
            stop.notified(),
        )
        .await
        .unwrap();

    assert_eq!(*handed.lock().unwrap(), 1, "the successor owns the rest of the window");
    assert_eq!(store.load().await.unwrap().unwrap().token, "successor");
}

/// A memory store's swap, which is ready at once, from a hook that cannot await.
fn ready(swap: impl Future<Output = Result<bool, Error>>) -> bool {
    let mut swap = std::pin::pin!(swap);
    match swap.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) {
        std::task::Poll::Ready(swapped) => swapped.unwrap(),
        std::task::Poll::Pending => unreachable!("a memory store never waits"),
    }
}

#[tokio::test]
async fn a_stop_that_has_already_happened_runs_no_tick() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(rows([("fn", every(1))]));
    let mut scheduler = started(&table, &clock, options(1, 0)).await;
    let handed = Arc::new(Mutex::new(0));

    let count = async |batch: Vec<Occurrence<String>>| {
        *handed.lock().unwrap() += batch.len();
        Ok(())
    };
    scheduler.run(count, std::future::ready(())).await.unwrap();
    assert_eq!(*handed.lock().unwrap(), 0, "a shutdown that raced start-up still stops the loop");

    let stop = stopper();
    scheduler
        .run(
            async |batch| {
                *handed.lock().unwrap() += batch.len();
                stop.notify_one();
                Ok(())
            },
            stop.notified(),
        )
        .await
        .unwrap();
    assert_eq!(*handed.lock().unwrap(), 1, "and the next run loops until its first hand-over stops it");
}

#[tokio::test]
async fn an_occurrence_key_is_stable_across_redelivery() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(rows([("fn", cron("* * * * *"))]));
    let mut scheduler = started(&table, &clock, options(1, 0)).await;
    step(&mut scheduler).await;

    clock.advance(secs(95));
    let keys = |due: Vec<Occurrence<String>>| due.iter().map(Occurrence::key).collect::<Vec<_>>();
    let first = keys(scheduler.tick().await.unwrap());
    let again = keys(scheduler.tick().await.unwrap());

    assert_eq!(first, ["fn@1787022060.000000", "fn@1787022120.000000"], "distinct runs have distinct keys");
    assert_eq!(first, again, "a re-delivered run keeps its key");

    let due = at("2026-08-18 03:01:00");
    assert_eq!(Occurrence::new("fn", due, "payload-a").key(), Occurrence::new("fn", due, "payload-b").key());
}

#[tokio::test]
async fn the_golden_signals_are_recorded() {
    let clock = clock("2026-01-01 00:00:30");
    let telemetry = MemoryTelemetry::new();
    let table = Table::new(rows([("minutely", cron("* * * * *"))]));
    let mut scheduler = started(&table, &clock, options(60, 0)).await.with_telemetry(&telemetry);
    scheduler.reconcile(true).await.unwrap();

    let stop = stopper();
    scheduler
        .run(
            async |_| {
                stop.notify_one();
                Ok(())
            },
            stop.notified(),
        )
        .await
        .unwrap();

    assert_eq!(recorded(&telemetry, Kind::Counter, "schedule.dispatch.total"), [1.0]);
    let delays = recorded(&telemetry, Kind::Histogram, "schedule.dispatch.delay");
    assert!(matches!(delays[..], [delay] if (delay - 60.0).abs() < 0.001), "{delays:?}");
    assert!(recorded(&telemetry, Kind::Gauge, "schedule.entries").contains(&1.0));
    let lag = recorded(&telemetry, Kind::Gauge, "schedule.lag").into_iter().fold(0.0, f64::max);
    assert!((lag - 60.0).abs() < 0.001, "{lag}");
    assert!(telemetry.values(Kind::Histogram, "schedule.tick.duration").is_some());
    assert!(telemetry.values(Kind::Histogram, "schedule.reconcile.duration").is_some());
}

#[tokio::test]
async fn a_failing_handler_counts_a_dispatch_error_and_skips_the_commit() {
    let clock = clock("2026-01-01 00:00:30");
    let telemetry = MemoryTelemetry::new();
    let table = Table::new(rows([("minutely", cron("* * * * *"))]));
    let mut scheduler = started(&table, &clock, options(60, 0)).await.with_telemetry(&telemetry);

    let failed = scheduler.run(async |_| Err("downstream unavailable".into()), std::future::pending()).await;

    assert!(matches!(&failed, Err(Error::Handler(error)) if error.to_string() == "downstream unavailable"));
    assert_eq!(recorded(&telemetry, Kind::Counter, "schedule.error.total"), [1.0]);
    assert_eq!(scheduler.tick().await.unwrap().len(), 1, "the tick it could not hand over comes back");
}

#[test]
fn cadences_that_do_not_fit_together_are_rejected() {
    let rejected = |options: Options| {
        let built = Scheduler::new(Table::new(Vec::new()), MemoryStore::new(), clock("2026-01-01 00:00:00"), options);
        matches!(built, Err(Error::Options(_)))
    };

    assert!(rejected(Options { tick: Duration::ZERO, ..Options::default() }));
    assert!(rejected(Options { tick: Duration::from_millis(999), ..Options::default() }));
    assert!(rejected(Options { sync: Duration::ZERO, ..Options::default() }));
    assert!(rejected(Options { tick: secs(30), lease: Some(secs(45)), ..Options::default() }), "under two ticks");
    assert!(rejected(Options { lead: secs(30), lease: Some(secs(45)), ..Options::default() }), "delivery included");
    assert!(!rejected(Options { tick: secs(30), lease: Some(secs(60)), ..Options::default() }));
}

#[tokio::test]
async fn the_loop_runs_on_a_spawned_task() {
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(rows([("fn", every(1))]));
    let mut scheduler = started(&table, &clock, options(1, 0)).await;

    let stop = stopper();
    let delivered: Seen<String> = Seen::default();
    let (stopping, seen) = (stop.clone(), delivered.clone());
    let ran = tokio::spawn(async move {
        let handler = async move |batch: Vec<Occurrence<String>>| {
            seen.lock().unwrap().extend(ids(&batch).into_iter().map(String::from));
            stopping.notify_one();
            Ok(())
        };
        scheduler.run(handler, stop.notified()).await
    });

    ran.await.unwrap().unwrap();
    assert_eq!(*delivered.lock().unwrap(), ["fn"]);
}

/// A claim store whose next `failures` commands time out, the way a slow Redis reply does.
struct Slow {
    store: MemoryStore,
    failures: AtomicUsize,
}

impl Slow {
    fn new(failures: usize) -> Arc<Self> {
        Arc::new(Self { store: MemoryStore::new(), failures: AtomicUsize::new(failures) })
    }

    fn fail(&self) -> Result<(), Error> {
        let failing = self.failures.try_update(Ordering::SeqCst, Ordering::SeqCst, |left| left.checked_sub(1));
        match failing {
            Ok(_) => Err(redis::RedisError::from(std::io::Error::from(std::io::ErrorKind::TimedOut)).into()),
            Err(_) => Ok(()),
        }
    }
}

impl Store for Slow {
    async fn load(&self) -> Result<Option<Claim>, Error> {
        self.fail()?;
        self.store.load().await
    }

    async fn swap(&self, expected: Option<&str>, next: &Claim) -> Result<bool, Error> {
        self.fail()?;
        self.store.swap(expected, next).await
    }
}

#[tokio::test]
async fn a_claim_store_timing_out_at_election_does_not_stop_the_loop() {
    let clock = clock("2026-01-01 00:00:30");
    let telemetry = MemoryTelemetry::new();
    let table = Table::new(rows([("minutely", cron("* * * * *"))]));
    let store = Slow::new(1);
    let options = Options { token: Some("leader".into()), ..options(60, 0) };
    let mut scheduler =
        Scheduler::new(table.clone(), store.clone(), clock.clone(), options).unwrap().with_telemetry(&telemetry);

    let delivered: Seen<String> = Seen::default();
    let stop = stopper();
    let ran = scheduler
        .run(
            async |batch| {
                delivered.lock().unwrap().extend(dues(&batch));
                stop.notify_one();
                Ok(())
            },
            stop.notified(),
        )
        .await;

    assert!(ran.is_ok(), "{ran:?}");
    // The timed-out election costs one tick, then the loop leads and delivers as before.
    assert_eq!(*delivered.lock().unwrap(), ["00:02:00"]);
    assert_eq!(recorded(&telemetry, Kind::Counter, "schedule.error.total"), [1.0]);
}

#[tokio::test]
async fn a_claim_store_timing_out_for_longer_than_a_lease_ends_the_loop() {
    let clock = clock("2026-01-01 00:00:30");
    let telemetry = MemoryTelemetry::new();
    let table = Table::new(rows([("minutely", cron("* * * * *"))]));
    let store = Slow::new(usize::MAX);
    let options = Options { token: Some("leader".into()), lease: Some(secs(150)), ..options(60, 0) };
    let mut scheduler =
        Scheduler::new(table.clone(), store.clone(), clock.clone(), options).unwrap().with_telemetry(&telemetry);

    let ran = scheduler.run(async |_| Ok(()), std::future::pending()).await;

    assert!(matches!(ran, Err(Error::Redis(_))), "{ran:?}");
    // Failures 0, 60 and 120 seconds in are ridden out; the one at 180 outlasts the lease.
    assert_eq!(recorded(&telemetry, Kind::Counter, "schedule.error.total"), [1.0; 4]);
}

#[tokio::test]
async fn a_claim_store_timing_out_at_commit_delivers_the_window_again() {
    let clock = clock("2026-01-01 00:00:30");
    let table = Table::new(rows([("minutely", cron("* * * * *"))]));
    let store = Slow::new(0);
    let options = Options { token: Some("leader".into()), ..options(60, 0) };
    let mut scheduler = Scheduler::new(table.clone(), store.clone(), clock.clone(), options).unwrap();

    let delivered: Seen<(String, String)> = Seen::default();
    let stop = stopper();
    let ran = scheduler
        .run(
            async |batch| {
                let mut delivered = delivered.lock().unwrap();
                delivered.extend(batch.iter().map(|occurrence| (time(occurrence.due), time(clock.now()))));
                match delivered.len() {
                    1 => store.failures.store(1, Ordering::SeqCst), // the commit after this hand-over times out
                    2 => stop.notify_one(),
                    _ => {}
                }
                Ok(())
            },
            stop.notified(),
        )
        .await;

    assert!(ran.is_ok(), "{ran:?}");
    assert_eq!(store.store.load().await.unwrap().unwrap().token, "", "the claim is still released on stop");
    // The uncommitted window comes back on the next tick, with the minute that closed since.
    let delivered = delivered.lock().unwrap();
    let delivered: Vec<_> = delivered.iter().map(|(due, handed)| (due.as_str(), handed.as_str())).collect();
    assert_eq!(delivered, [("00:01:00", "00:02:00"), ("00:01:00", "00:03:00"), ("00:02:00", "00:03:00")]);
}
