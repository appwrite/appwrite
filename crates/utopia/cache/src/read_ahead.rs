//! [`ReadAhead`]: loads started before the code that needs them asks, so a
//! chain of reads whose keys can be guessed early waits on one round trip
//! instead of one after another.

use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::hash::Hash;
use std::panic::AssertUnwindSafe;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use php_std::types::Value;
use utopia_async::sync::oneshot;

use crate::Result;

utopia_async::task_local! {
    static SCOPE: Arc<ReadAhead>;
}

/// A loaded entry's identity: the adapter (by address), the key as the
/// adapter stores it, the field and the time to live.
type Slot = (usize, String, String, i64);

/// A load started ahead, its entry once it is read.
type Pending = oneshot::Receiver<Result<Option<Value>>>;

/// A key's version read ahead: the adapter (by address) and the key as the adapter stores it.
type Leased = (usize, String);

/// A version read ahead, once it is read.
type Lease = oneshot::Receiver<Result<String>>;

/// A load started ahead, run by the scope's task.
pub(crate) type Load = Pin<Box<dyn Future<Output = ()> + Send>>;

/// The loads started ahead in one scope (a request), each served once to a
/// [`crate::Cache::load`] of the same adapter, key, field and time to live
/// that runs in the scope, in the order they started. A slot read ahead twice
/// serves two loads.
///
/// The scope's own task runs the loads: each is sent as soon as the code that
/// started it waits, alongside what it waits on, without a hop to another
/// task. A load not yet done when the scope ends is dropped.
///
/// A load started ahead reads the entry as it stood when it started. So that
/// nothing in the scope is served an entry older than its own writes, every
/// write through a [`crate::Cache`] in the scope (a save, a purge, a touch, a
/// conditional write) drops the loads of its key not yet served, and a flush
/// drops them all. Outside a scope, [`crate::Cache::read_ahead`] does nothing
/// and every load goes to the adapter.
///
/// A key's version read ahead ([`crate::Cache::read_ahead_lease`]) serves one
/// [`crate::Cache::lease`] the same way.
#[derive(Default)]
pub struct ReadAhead {
    pending: Mutex<HashMap<Slot, VecDeque<Pending>>>,
    leases: Mutex<HashMap<Leased, VecDeque<Lease>>>,
    running: Mutex<Vec<Load>>,
}

impl ReadAhead {
    /// Runs `run` in a scope of its own: loads started ahead while it runs
    /// serve the loads it makes.
    pub fn scope<F: Future>(run: F) -> impl Future<Output = F::Output> {
        let scope = Arc::new(ReadAhead::default());
        SCOPE.scope(scope.clone(), Driven { run, scope })
    }

    /// Whether the running task is in a scope.
    pub fn active() -> bool {
        SCOPE.try_with(|_| ()).is_ok()
    }

    fn pending(&self) -> std::sync::MutexGuard<'_, HashMap<Slot, VecDeque<Pending>>> {
        self.pending.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn leases(&self) -> std::sync::MutexGuard<'_, HashMap<Leased, VecDeque<Lease>>> {
        self.leases.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn running(&self) -> std::sync::MutexGuard<'_, Vec<Load>> {
        self.running.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Records a load of `slot` started ahead, which the scope's task runs;
    /// outside a scope, `load` is dropped unstarted.
    pub(crate) fn start(slot: Slot, receiver: Pending, load: Load) {
        let _ = SCOPE.try_with(|scope| {
            scope.pending().entry(slot).or_default().push_back(receiver);
            scope.running().push(load);
        });
    }

    /// [`ReadAhead::start`] for a key's version.
    pub(crate) fn start_lease(key: Leased, receiver: Lease, load: Load) {
        let _ = SCOPE.try_with(|scope| {
            scope.leases().entry(key).or_default().push_back(receiver);
            scope.running().push(load);
        });
    }

    /// The first load of `slot` started ahead and not yet served, taken:
    /// `None` when there is none.
    pub(crate) fn take(slot: &Slot) -> Option<Pending> {
        SCOPE.try_with(|scope| first(&mut scope.pending(), slot)).ok().flatten()
    }

    /// [`ReadAhead::take`] for a key's version.
    pub(crate) fn take_lease(key: &Leased) -> Option<Lease> {
        SCOPE.try_with(|scope| first(&mut scope.leases(), key)).ok().flatten()
    }

    /// Drops the loads of `key` (every field, and its version) of the adapter at `address` not
    /// yet served: a write to it in the scope.
    pub(crate) fn forget(address: usize, key: &str) {
        let _ = SCOPE.try_with(|scope| {
            scope.pending().retain(|(a, k, _, _), _| *a != address || k != key);
            scope.leases().retain(|(a, k), _| *a != address || k != key);
        });
    }

    /// Drops every load not yet served (a flush in the scope).
    pub(crate) fn forget_all() {
        let _ = SCOPE.try_with(|scope| {
            scope.pending().clear();
            scope.leases().clear();
        });
    }

    /// Polls the running loads, keeping those not done. One that panics is dropped: the load
    /// it was to serve reads the adapter itself.
    fn drive(&self, cx: &mut Context<'_>) {
        let mut loads = std::mem::take(&mut *self.running());
        if loads.is_empty() {
            return;
        }
        loads.retain_mut(|load| {
            matches!(std::panic::catch_unwind(AssertUnwindSafe(|| load.as_mut().poll(cx))), Ok(Poll::Pending))
        });
        // Loads started while these ran (none: a load starts no other) join them.
        let mut running = self.running();
        loads.append(&mut running);
        *running = loads;
    }
}

/// The first of the loads of `key`, taken.
fn first<K: Hash + Eq, T>(loads: &mut HashMap<K, VecDeque<T>>, key: &K) -> Option<T> {
    let started = loads.get_mut(key)?;
    let first = started.pop_front();
    if started.is_empty() {
        loads.remove(key);
    }
    first
}

/// A scope's work and the loads started ahead in it, polled together.
struct Driven<F: Future> {
    run: F,
    scope: Arc<ReadAhead>,
}

impl<F: Future> Future for Driven<F> {
    type Output = F::Output;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        // SAFETY: `run` is pinned with `self` and never moved out; `scope` is not pinned.
        let this = unsafe { self.get_unchecked_mut() };
        // SAFETY: `run` is structurally pinned: `this` comes from a pinned `self` and `run` is never moved out.
        let output = unsafe { Pin::new_unchecked(&mut this.run) }.poll(cx);
        if output.is_pending() {
            // The loads the work started in this poll are sent now, before the task waits.
            this.scope.drive(cx);
        }
        output
    }
}
