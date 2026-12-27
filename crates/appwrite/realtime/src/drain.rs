//! The open connections, and how they are closed when the server stops.
//!
//! A stopped server's clients all reconnect about a second after their close, and each open
//! reads the project and the user. Closed in one moment, they arrive at the other servers in
//! one second. So the closes are spread over the drain time, and each project's connections
//! are placed evenly across it, so that no project's clients come back together.

use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::Notify;
use tokio::time::Instant;

/// How long the connections have to end once the last close was asked for, before the process
/// goes on without them.
const END: Duration = Duration::from_secs(15);
const POLL: Duration = Duration::from_millis(50);

struct Open {
    project: String,
    close: Arc<Notify>,
}

#[derive(Default)]
struct Connections {
    open: HashMap<u64, Open>,
    /// Set with the schedule of the closes: nothing joins after it.
    stopping: bool,
}

/// The connections open in this process.
#[derive(Default)]
pub(crate) struct Registry {
    next: AtomicU64,
    connections: Mutex<Connections>,
}

/// A connection's place among the open ones, from before its handshake is answered until it is
/// dropped. So the stop sees a connection that was promised and has not run yet.
pub(crate) struct Membership {
    registry: Arc<Registry>,
    id: u64,
    close: Arc<Notify>,
}

impl Membership {
    /// Names the project, once it is known. Until then the connection counts for none.
    pub(crate) fn place(&self, project: &str) {
        if let Some(open) = self.registry.lock().open.get_mut(&self.id) {
            project.clone_into(&mut open.project);
        }
    }

    /// The connection's number among this process's.
    pub(crate) fn id(&self) -> u64 {
        self.id
    }

    /// Returns when the server asks this connection to close, also when it asked earlier.
    pub(crate) async fn closing(&self) {
        self.close.notified().await;
    }
}

impl Drop for Membership {
    fn drop(&mut self) {
        self.registry.lock().open.remove(&self.id);
    }
}

impl Registry {
    /// Adds a connection, unless the server is stopping.
    pub(crate) fn join(self: &Arc<Self>) -> Option<Membership> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let close = Arc::new(Notify::new());
        let mut connections = self.lock();
        if connections.stopping {
            return None;
        }
        connections.open.insert(id, Open { project: String::new(), close: close.clone() });
        Some(Membership { registry: self.clone(), id, close })
    }

    fn count(&self) -> usize {
        self.lock().open.len()
    }

    fn close(&self, id: u64) {
        if let Some(open) = self.lock().open.get(&id) {
            // A permit is kept for a connection that is not waiting on the signal right now.
            open.close.notify_one();
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Connections> {
        self.connections.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Starts the stop. When each open connection is closed, as a share of the drain time,
    /// earliest first: a project's connections are one step of `1 / count` apart, from a start
    /// `phase` picks within the first step.
    fn schedule(&self, mut phase: impl FnMut() -> f64) -> Vec<(f64, u64)> {
        let mut projects: BTreeMap<String, Vec<u64>> = BTreeMap::new();
        {
            let mut connections = self.lock();
            connections.stopping = true;
            for (id, open) in &connections.open {
                projects.entry(open.project.clone()).or_default().push(*id);
            }
        }
        let mut schedule = Vec::new();
        for connections in projects.values_mut() {
            connections.sort_unstable();
            let (count, start) = (connections.len() as f64, phase().clamp(0.0, 1.0));
            schedule.extend(connections.iter().enumerate().map(|(place, id)| ((place as f64 + start) / count, *id)));
        }
        schedule.sort_by(|a, b| a.0.total_cmp(&b.0));
        schedule
    }
}

/// Closes every open connection, spread over `within`, then waits for them to end. `hurry`
/// closes what is left at once.
pub(crate) async fn drain(registry: &Registry, within: Duration, hurry: impl Future<Output = ()>) {
    let schedule = registry.schedule(rand::random::<f64>);
    let started = Instant::now();
    tracing::info!(connections = schedule.len(), seconds = within.as_secs(), "closing connections");
    tokio::pin!(hurry);
    let mut hurried = false;
    for (share, id) in schedule {
        if !hurried {
            tokio::select! {
                () = tokio::time::sleep_until(started + within.mul_f64(share)) => {}
                () = &mut hurry => {
                    hurried = true;
                    tracing::info!("second stop signal: closing the remaining connections at once");
                }
            }
        }
        registry.close(id);
    }
    let end = Instant::now() + END;
    while registry.count() > 0 && Instant::now() < end {
        tokio::time::sleep(POLL).await;
    }
    let left = registry.count();
    if left > 0 {
        tracing::warn!(left, "stopped before every connection had ended");
    }
}
