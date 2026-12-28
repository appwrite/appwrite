//! The database reads of one document that are under way in this process, so that reads which
//! cannot be served from the cache share them instead of each taking a connection: while a
//! collection's cache is blocked, or its definition is missing, every read of it goes to the
//! database, and a busy document would otherwise take one connection per request.
//!
//! A read only takes the answer of a database read that started after it arrived, so it never
//! sees less than it would have read itself: a write acknowledged before it began is in the
//! answer. Reads that arrive while one is running therefore wait for the next one, and share
//! that. Any number of them at once make at most two database reads, one after the other.
//!
//! Nothing is kept once the reads waiting for it have it.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::Instant;

use utopia_async::sync::Mutex as Turn;

use crate::document::Document;
use crate::error::Result;

/// A database read's answer, and whether a replica gave it.
pub(crate) type Answer = Result<(Document, bool)>;

/// The reads one database read answers: those that arrived before it started.
type Batch = Arc<OnceLock<Answer>>;

struct Slot {
    /// Held by the read that is reading the database.
    turn: Turn<()>,
    /// The batch that reads arriving now join; its database read has not started.
    open: Mutex<Batch>,
}

static SLOTS: LazyLock<Mutex<HashMap<String, Arc<Slot>>>> = LazyLock::new(Mutex::default);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// A read's place in a slot; the last one to leave removes the slot.
struct Seat {
    key: String,
    slot: Arc<Slot>,
}

impl Seat {
    fn take(key: String) -> Self {
        let slot = lock(&SLOTS)
            .entry(key.clone())
            .or_insert_with(|| Arc::new(Slot { turn: Turn::new(()), open: Mutex::default() }))
            .clone();
        Seat { key, slot }
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        let mut slots = lock(&SLOTS);
        // Seats are only taken under this lock: the map's reference and this one are the last.
        if Arc::strong_count(&self.slot) == 2 {
            slots.remove(&self.key);
        }
    }
}

/// When the caller's waits end (`utopia_pools::until`); `None` without a limit.
pub(super) fn deadline() -> Option<Instant> {
    #[cfg(feature = "pool")]
    return utopia_pools::deadline();
    #[cfg(not(feature = "pool"))]
    None
}

/// The answer of `read`, or of the same read of `key` made by another caller that started after
/// this one arrived. A caller dropped while it reads leaves the read to the next one waiting.
///
/// A replica's answer is not shared, as a caller may be bound to the primary: each reads itself.
///
/// The wait for the others ends at the caller's deadline ([`deadline`]), as one for a connection
/// does.
pub(crate) async fn read<F, Fut>(key: String, read: F) -> Answer
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Answer>,
{
    let seat = Seat::take(key);
    let batch = lock(&seat.slot.open).clone();
    let turn = match deadline() {
        None => seat.slot.turn.lock().await,
        Some(deadline) => match utopia_async::time::timeout_at(deadline, seat.slot.turn.lock()).await {
            Ok(turn) => turn,
            // The answer may be there while another read has the turn.
            Err(_) => {
                return match batch.get() {
                    Some(answer) if !matches!(answer, Ok((_, true))) => answer.clone(),
                    _ => Err(crate::adapter::cut_short(
                        "The wait for another read of the document ended at its caller's deadline",
                    )),
                };
            }
        },
    };
    match batch.get() {
        Some(Ok((_, true))) => {
            drop(turn);
            return read().await;
        }
        Some(answer) => return answer.clone(),
        None => {}
    }
    {
        // Reads arriving from here on join the next batch.
        let mut open = lock(&seat.slot.open);
        if Arc::ptr_eq(&open, &batch) {
            *open = Batch::default();
        }
    }
    let answer = read().await;
    // The others may have more time than this caller had: the next one reads itself.
    if !answer.as_ref().is_err_and(crate::adapter::is_cut_short) {
        let _ = batch.set(answer.clone());
    }
    drop(turn);
    answer
}
