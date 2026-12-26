//! The reads of documents the cache missed that are under way in this process, by cache slot:
//! a read that misses a slot another read is filling, or filled since this read loaded it,
//! waits for that fill and loads the slot again, instead of reading the same row from the
//! database at the same time.
//!
//! The wait only replaces a database read with a cache read. What the waiting read answers comes
//! from the slot as any later read finds it, through its own authorization, casting, decoding
//! and hooks; a fill that failed or left the slot empty leaves the waiting read to the database,
//! as it would have gone without waiting. Nothing about a failure is kept.
//!
//! A fill that takes [`WAIT`] may be stuck: one of the reads that need the slot takes it over. A
//! read that has time left waits for the new fill; one whose own [`WAIT`] is used up reads the
//! database itself. The old fill goes on, and its save is refused like that of any read
//! whose lease on the slot is no longer current.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use utopia_async::sync::watch;

/// The most slots kept, filling or recently filled. Past it the fills over are forgotten, and
/// while it is still full a miss reads the database without waiting.
const MOST: usize = 4096;

/// The longest a read waits for the fills of others before it reads the database itself, unless its
/// deadline ([`deadline`](super::shared::deadline)) comes first, and how long after it began a fill may be taken
/// over.
pub(crate) const WAIT: Duration = Duration::from_secs(5);

struct Flight {
    done: Arc<watch::Sender<bool>>,
    began: Instant,
    /// When the fill ended; `None` while it is under way.
    ended: Option<Instant>,
}

static FLIGHTS: LazyLock<Mutex<HashMap<String, Flight>>> = LazyLock::new(Mutex::default);

fn flights() -> MutexGuard<'static, HashMap<String, Flight>> {
    FLIGHTS.lock().unwrap_or_else(|e| e.into_inner())
}

/// What a read that missed a slot does.
pub(crate) enum Turn {
    /// It fills the slot; reads that miss it meanwhile wait until this is dropped.
    Fill(Filling),
    /// Another read is filling the slot, or filled it since this read loaded it: wait for it
    /// with [`Waiting::done`], then load the slot again.
    Wait(Waiting),
    /// Too many slots are being filled: read the database without waiting.
    Alone,
}

/// The fill of one slot, under way until dropped (on success, failure or cancellation alike).
pub(crate) struct Filling {
    slot: String,
    done: Arc<watch::Sender<bool>>,
}

impl Drop for Filling {
    fn drop(&mut self) {
        if let Some(flight) = flights().get_mut(&self.slot)
            && Arc::ptr_eq(&flight.done, &self.done)
        {
            flight.ended = Some(Instant::now());
        }
        self.done.send_replace(true);
    }
}

/// A wait for another read's fill of a slot.
pub(crate) struct Waiting {
    slot: String,
    loaded: Instant,
    done: watch::Receiver<bool>,
    began: Instant,
    /// When this read stops waiting, whoever fills the slot.
    until: Instant,
}

/// How a wait ended.
pub(crate) enum Waited {
    /// The fill is over: load the slot again.
    Over,
    /// The fill took too long, and this read fills the slot in its place.
    Fill(Filling),
    /// This read waited long enough: read the database.
    Alone,
}

impl Waiting {
    /// Waits until the fill is over, or the one that takes its place, for at most [`WAIT`].
    pub(crate) async fn done(mut self) -> Waited {
        let late = self.began + WAIT;
        if self.over(late.min(self.until)).await {
            return Waited::Over;
        }
        if self.until < late {
            return Waited::Alone;
        }
        match claim(self.slot, self.loaded) {
            Turn::Fill(filling) => Waited::Fill(filling),
            Turn::Wait(mut next) => {
                if next.over(self.until).await {
                    Waited::Over
                } else {
                    Waited::Alone
                }
            }
            Turn::Alone => Waited::Alone,
        }
    }

    /// Whether the fill is over by `deadline`.
    async fn over(&mut self, deadline: Instant) -> bool {
        // A dropped sender is a fill over too.
        utopia_async::time::timeout_at(deadline, self.done.wait_for(|done| *done)).await.is_ok()
    }
}

/// Claims the fill of `slot` for a read that found it missing in a load started at `loaded`,
/// or the wait for the read that is filling it or filled it since. A fill under way for [`WAIT`]
/// is taken over.
pub(crate) fn claim(slot: String, loaded: Instant) -> Turn {
    let mut flights = flights();
    if let Some(flight) = flights.get(&slot)
        && flight.ended.map_or(flight.began.elapsed() < WAIT, |ended| ended >= loaded)
    {
        let (done, began) = (flight.done.subscribe(), flight.began);
        let until = Instant::now() + WAIT;
        let until = super::shared::deadline().map_or(until, |deadline| until.min(deadline));
        return Turn::Wait(Waiting { slot, loaded, done, began, until });
    }
    if flights.len() >= MOST {
        flights.retain(|_, flight| flight.ended.is_none());
        if flights.len() >= MOST {
            return Turn::Alone;
        }
    }
    let done = Arc::new(watch::Sender::new(false));
    flights.insert(slot.clone(), Flight { done: done.clone(), began: Instant::now(), ended: None });
    Turn::Fill(Filling { slot, done })
}

/// The slot of a document's cache key and field, as [`claim`] takes it.
pub(crate) fn slot(document_key: &str, field: &str) -> String {
    format!("{document_key}\n{field}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_claim_waits_until_the_fill_is_dropped() {
        crate::database::testing::block_on(async {
            let loaded = Instant::now();
            let Turn::Fill(fill) = claim(slot("k-wait", "f"), loaded) else { panic!("the first claim fills") };
            let Turn::Wait(waiting) = claim(slot("k-wait", "f"), loaded) else { panic!("the second claim waits") };
            let waited = utopia_async::spawn(waiting.done());
            utopia_async::sleep(Duration::from_millis(20)).await;
            assert!(!waited.is_finished());
            drop(fill);
            assert!(matches!(waited.await.unwrap(), Waited::Over));
        });
    }

    #[test]
    fn a_miss_loaded_before_a_fill_ended_loads_again_and_one_loaded_after_fills() {
        crate::database::testing::block_on(async {
            let before = Instant::now();
            let Turn::Fill(fill) = claim(slot("k-ended", "f"), before) else { panic!("the first claim fills") };
            drop(fill);
            let Turn::Wait(waiting) = claim(slot("k-ended", "f"), before) else { panic!("loads the slot again") };
            assert!(matches!(waiting.done().await, Waited::Over), "at once");
            assert!(matches!(claim(slot("k-ended", "f"), Instant::now()), Turn::Fill(_)));
        });
    }

    #[test]
    fn other_slots_do_not_wait() {
        let loaded = Instant::now();
        let Turn::Fill(_a) = claim(slot("k-a", "f"), loaded) else { panic!("fills") };
        assert!(matches!(claim(slot("k-a", "g"), loaded), Turn::Fill(_)));
        assert!(matches!(claim(slot("k-b", "f"), loaded), Turn::Fill(_)));
    }
}
