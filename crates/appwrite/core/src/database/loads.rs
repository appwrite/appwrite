//! [`Loads`]: loads of one thing under way in this process, shared by the callers that need it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use futures_util::future::{Either, select};
use utopia_async::sync::{Mutex as Turn, watch};

/// How long a load keeps the next one waiting: after that it may be stuck.
const TURN: Duration = Duration::from_secs(5);

/// The callers one load answers, those that arrived before it started, and its value once it ended.
type Batch<T> = Arc<watch::Sender<Option<T>>>;

struct Slot<T> {
    /// Held by the caller that is loading.
    turn: Turn<()>,
    /// The batch that callers arriving now join; its load has not started.
    open: Mutex<Batch<T>>,
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self { turn: Turn::new(()), open: Mutex::new(batch()) }
    }
}

fn batch<T>() -> Batch<T> {
    Arc::new(watch::Sender::new(None))
}

/// The slots by key, each with the number of its seats.
type Slots<T> = HashMap<String, (usize, Arc<Slot<T>>)>;

/// The loads under way, by key. A caller only takes the value of a load that started after it
/// arrived, so it never sees less than it would have loaded itself. Callers that arrive while a
/// load runs therefore wait for the next one, and share that. Any number of them at once make at
/// most two loads, one after the other, while each ends within [`TURN`]. The next one starts beside
/// a load that takes longer, whose value still goes to those it answers.
///
/// Nothing is kept once the callers waiting for it have it.
pub(super) struct Loads<T> {
    slots: Mutex<Slots<T>>,
    own: fn(&T) -> bool,
    turn: Duration,
}

impl<T> Loads<T> {
    /// Loads whose values `own` names go only to the caller that loaded them: the next one
    /// waiting loads itself.
    pub fn new(own: fn(&T) -> bool) -> Self {
        Self { slots: Mutex::default(), own, turn: TURN }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// A caller's place in a slot; the last one to leave removes the slot.
struct Seat<'a, T> {
    loads: &'a Loads<T>,
    key: &'a str,
    slot: Arc<Slot<T>>,
}

impl<T> Drop for Seat<'_, T> {
    fn drop(&mut self) {
        let mut slots = lock(&self.loads.slots);
        let Some((seats, _)) = slots.get_mut(self.key) else { return };
        *seats -= 1;
        if *seats == 0 {
            slots.remove(self.key);
        }
    }
}

impl<T: Clone> Loads<T> {
    fn seat<'a>(&'a self, key: &'a str) -> Seat<'a, T> {
        let mut slots = lock(&self.slots);
        let (seats, slot) = slots.entry(key.to_owned()).or_default();
        *seats += 1;
        Seat { loads: self, key, slot: slot.clone() }
    }

    /// The value of `load`, or of the same load of `key` made by another caller that started
    /// after this one arrived. A caller dropped while it loads leaves the load to the next one
    /// waiting.
    ///
    /// `kept` is asked when this caller would load, after waiting for the load before: a value it
    /// has answers this caller alone, as one that joined later may not take it.
    ///
    /// `None` for a caller that waited for the loads of others until `deadline`; it loads nothing.
    pub async fn share(
        &self,
        key: &str,
        deadline: Instant,
        kept: impl FnOnce() -> Option<T>,
        load: impl Future<Output = T>,
    ) -> Option<T> {
        let seat = self.seat(key);
        let batch = lock(&seat.slot.open).clone();
        // A load that gave up its turn may answer this caller while a later one has it.
        let mut answer = batch.subscribe();
        let answer = std::pin::pin!(async { answer.wait_for(Option::is_some).await.ok()?.clone() });
        let turn = std::pin::pin!(utopia_async::time::timeout_at(deadline, seat.slot.turn.lock()));
        let turn = match select(answer, turn).await {
            Either::Left((value, _)) => return value,
            Either::Right((turn, _)) => turn.ok()?,
        };
        if let Some(value) = kept() {
            return Some(value);
        }
        {
            // Callers arriving from here on join the next batch.
            let mut open = lock(&seat.slot.open);
            if Arc::ptr_eq(&open, &batch) {
                *open = self::batch();
            }
        }
        let mut load = std::pin::pin!(load);
        let (value, turn) = match utopia_async::time::timeout(self.turn, &mut load).await {
            Ok(value) => (value, Some(turn)),
            Err(_) => {
                drop(turn);
                (load.await, None)
            }
        };
        if !(self.own)(&value) {
            batch.send_if_modified(|answer| {
                let first = answer.is_none();
                answer.get_or_insert_with(|| value.clone());
                first
            });
        }
        drop(turn);
        Some(value)
    }
}
