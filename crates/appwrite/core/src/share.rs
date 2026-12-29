//! The connections of a database pool one project's list reads may hold at once in this process:
//! a quarter of the pool by default ([`most`]), so a project whose lists are slow leaves the rest to the
//! other projects of its database. Not in PHP, which has no such limit.
//!
//! A request takes a [`Share`] before it asks the pool for a connection, and runs its statements
//! under it, one at a time ([`Share::run`]). A request over the limit waits for one of its
//! project's statements to end, holding nothing of the pool, for as long as the pool itself makes
//! a caller wait ([`utopia_database::Adapter::connection_timeout`]). Past that it fails as a
//! request the pool lent no connection does ([`crate::error::POOL_EXHAUSTED`]). A request dropped
//! while it waits (its client left) leaves the queue.
//!
//! A share bounds the statements the database runs, not only the connections held here, so it is
//! given back once its statement has ended on the server: a statement whose request is dropped
//! runs on, to its end or the server's statement limit, with its connection and its share.
//!
//! The counter `project.share.waits` counts the requests that had to wait, by route and
//! `outcome`: `waited` for each when it starts to wait, and `timeout` besides for one that got
//! no share in time.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use utopia_async::sync::{OwnedSemaphorePermit, Semaphore};
use utopia_database::Database;
use utopia_telemetry::{Counter, Telemetry, Value};

use crate::error::POOL_EXHAUSTED;
use crate::{Error, ErrorType, Result};

pub(crate) const DEFAULT_PERCENT: usize = 25;

/// How many connections of a pool of `size` one project's list reads hold at most.
fn most(size: usize, percent: usize) -> usize {
    // Split before multiplying so the calculation also fits for large pools.
    (size / 100 * percent + size % 100 * percent / 100).max(1)
}

/// A project's ID and the identity of a pool it reads from.
type Key = (String, usize);

/// Overlapping project database work across compute lists. Independent of admission and its waiters.
pub(crate) struct ComputeLists {
    active: Mutex<HashMap<Key, usize>>,
    arrivals: Counter,
    seconds: Counter,
}

/// Counts one list until its project database work ends, including errors and dropped requests.
#[must_use]
pub struct ComputeList {
    lists: Arc<ComputeLists>,
    key: Key,
    route: &'static str,
    concurrent: &'static str,
    started: Instant,
}

impl ComputeLists {
    pub(crate) fn new(telemetry: &dyn Telemetry) -> Self {
        Self {
            active: Mutex::default(),
            arrivals: telemetry.counter("compute.list.arrivals", Some("{request}"), None),
            seconds: telemetry.counter("compute.list.duration", Some("s"), None),
        }
    }

    pub(crate) fn observe(self: &Arc<Self>, db: &Database, project: &str, route: &'static str) -> Option<ComputeList> {
        let adapter = db.adapter();
        let pool = adapter.read_pool_identity()?;
        if project.is_empty() || adapter.in_transaction() {
            return None;
        }
        let key = (project.to_owned(), pool);
        let concurrent = {
            let mut active = self.active.lock().unwrap_or_else(PoisonError::into_inner);
            let count = active.entry(key.clone()).or_default();
            let bucket = match *count {
                0 => "0",
                1 => "1",
                2 => "2",
                3..=5 => "3-5",
                6..=7 => "6-7",
                8..=11 => "8-11",
                _ => "12+",
            };
            *count += 1;
            bucket
        };
        let list = ComputeList { lists: self.clone(), key, route, concurrent, started: Instant::now() };
        list.record(&self.arrivals, 1.0);
        Some(list)
    }
}

impl ComputeList {
    fn record(&self, counter: &Counter, value: f64) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            counter.add(value, &[("http.route", self.route.into()), ("concurrent", self.concurrent.into())]);
        }));
    }
}

impl Drop for ComputeList {
    fn drop(&mut self) {
        let elapsed = self.started.elapsed();
        let mut active = self.lists.active.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = active.get_mut(&self.key) {
            *count -= 1;
            if *count == 0 {
                active.remove(&self.key);
            }
        }
        drop(active);
        self.record(&self.lists.seconds, elapsed.as_secs_f64());
    }
}

/// A project's connections of a pool, and how many [`Holder`]s hold or wait for one.
struct Project {
    connections: Arc<Semaphore>,
    holders: usize,
}

type Projects = Arc<Mutex<HashMap<Key, Project>>>;

/// The shares of every project with a list in flight in this process.
pub struct Shares {
    projects: Projects,
    waits: Counter,
    percent: usize,
}

/// Leave to run one statement at a time on the pool, given back when dropped.
pub struct Share {
    // Fields drop in this order: the connection is given back before its holder is forgotten.
    _connection: OwnedSemaphorePermit,
    holder: Holder,
}

/// A holder counted in its [`Project`], which is forgotten with its last one.
struct Holder {
    projects: Projects,
    key: Key,
    limit: usize,
    connections: Arc<Semaphore>,
}

impl Holder {
    fn enter(projects: &Projects, key: Key, limit: usize) -> Self {
        let mut held = projects.lock().unwrap_or_else(PoisonError::into_inner);
        let project = held
            .entry(key.clone())
            .or_insert_with(|| Project { connections: Arc::new(Semaphore::new(limit)), holders: 0 });
        project.holders += 1;
        Holder { projects: projects.clone(), key, limit, connections: project.connections.clone() }
    }
}

impl Drop for Holder {
    fn drop(&mut self) {
        let mut held = self.projects.lock().unwrap_or_else(PoisonError::into_inner);
        if let Entry::Occupied(mut project) = held.entry(self.key.clone()) {
            project.get_mut().holders -= 1;
            if project.get().holders == 0 {
                project.remove();
            }
        }
    }
}

impl Share {
    /// A second share, if the project may have one more now: never waits, since it is asked for
    /// while holding the first.
    pub fn another(&self) -> Option<Share> {
        let connection = self.holder.connections.clone().try_acquire_owned().ok()?;
        let holder = Holder::enter(&self.holder.projects, self.holder.key.clone(), self.holder.limit);
        Some(Share { _connection: connection, holder })
    }

    /// Runs `statement` under this share, which stays taken until the statement ends even when
    /// the caller is dropped first: the statement then runs on in a task of its own.
    pub async fn run<F>(self: &Arc<Self>, statement: F) -> F::Output
    where
        F: Future + Send + 'static,
        F::Output: Send,
    {
        let share = self.clone();
        let statement = async move {
            let output = statement.await;
            drop(share);
            output
        };
        Finishing { statement: Some(Box::pin(statement)), started: false }.await
    }
}

/// A statement that runs on when dropped once started.
struct Finishing<F: Future + Send + 'static> {
    statement: Option<Pin<Box<F>>>,
    started: bool,
}

impl<F: Future + Send + 'static> Future for Finishing<F> {
    type Output = F::Output;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<F::Output> {
        self.started = true;
        // Out while it is polled: one that panics is not here for the drop to run again.
        let Some(mut statement) = self.statement.take() else { return Poll::Pending };
        let polled = statement.as_mut().poll(context);
        if polled.is_pending() {
            self.statement = Some(statement);
        }
        polled
    }
}

impl<F: Future + Send + 'static> Drop for Finishing<F> {
    fn drop(&mut self) {
        if let Some(statement) = self.statement.take()
            && self.started
            && let Some(runtime) = utopia_async::Handle::current()
        {
            runtime.spawn(async move {
                statement.await;
            });
        }
    }
}

impl Shares {
    pub fn new(telemetry: &dyn Telemetry) -> Self {
        Self::with_percent(telemetry, DEFAULT_PERCENT)
    }

    pub(crate) fn with_percent(telemetry: &dyn Telemetry, percent: usize) -> Self {
        Self {
            percent,
            projects: Projects::default(),
            waits: telemetry.counter("project.share.waits", Some("{request}"), None),
        }
    }

    /// A share of `db`'s pool for a request of `project` on `route`, waiting for one while the
    /// project holds all of its own. `None` for a database that is not read through a pool, or
    /// inside a transaction.
    pub async fn take(&self, db: &Database, project: &str, route: &str) -> Result<Option<Arc<Share>>> {
        let adapter = db.adapter();
        let (Some(spare), Some(timeout)) = (adapter.spare_connections(), adapter.connection_timeout()) else {
            return Ok(None);
        };
        if adapter.in_transaction() {
            return Ok(None);
        }
        let limit = most(spare.size, self.percent);
        let holder = Holder::enter(&self.projects, (project.to_owned(), spare.pool), limit);
        if let Ok(connection) = holder.connections.clone().try_acquire_owned() {
            return Ok(Some(Arc::new(Share { _connection: connection, holder })));
        }
        self.count(route, "waited");
        match utopia_async::timeout(timeout, holder.connections.clone().acquire_owned()).await {
            Ok(Ok(connection)) => Ok(Some(Arc::new(Share { _connection: connection, holder }))),
            _ => {
                self.count(route, "timeout");
                tracing::warn!(project, route, "no connection of the project's share of its pool in time");
                Err(exhausted(spare.size, limit, timeout))
            }
        }
    }

    fn count(&self, route: &str, outcome: &'static str) {
        self.waits.add(1, &[("http.route", Value::from(route)), ("outcome", Value::from(outcome))]);
    }
}

fn exhausted(size: usize, limit: usize, waited: Duration) -> Error {
    let message = format!(
        "The project's share of its database pool ({limit} of {size}) could not provide a connection within {}s",
        waited.as_secs_f64(),
    );
    Error::with_code(ErrorType::Custom(&POOL_EXHAUSTED), message, 500)
}
