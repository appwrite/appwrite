//! Temporary Cloud rollout check for live single creates and updates. Count at the
//! commit boundary, even if the request never reaches a successful flush.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use appwrite_core::platform::Context;
use utopia_async::sync::{Semaphore, SemaphorePermit};
use utopia_database::database::readback::{Mismatch, Snapshot, Verdict};
use utopia_http::Response;
use utopia_telemetry::Counter;

// Bound retained snapshots across in-flight writes, queued checks and active reads.
// A burst may fill the queue without taking that many database connections.
static SNAPSHOTS: Semaphore = Semaphore::const_new(64);

#[derive(Clone)]
pub(crate) struct Nested {
    pub key: String,
    pub table: String,
}

/// Keep both images under the same queue permit, deadline and commit receipt.
pub(crate) async fn with_nested<T>(
    context: &Context,
    owner: &str,
    capture: impl std::future::Future<Output = (utopia_database::Result<T>, Option<Snapshot>)>,
) -> (utopia_database::Result<T>, Option<Snapshot>) {
    match context.extensions.get::<Nested>() {
        Some(link) => {
            Box::pin(utopia_database::database::readback::capture_link(owner, &link.key, &link.table, capture)).await
        }
        None => capture.await,
    }
}

pub(crate) struct Slot {
    _snapshot: SemaphorePermit<'static>,
    readers: Arc<Semaphore>,
}

pub(crate) fn sample(context: &Context) -> Result<Slot, &'static str> {
    if context.state.config.edition != "cloud"
        || context.state.is_shadow()
        || appwrite_core::shadow::dry_run().is_some()
        || !context.state.config.sample_create_readback()
    {
        return Err("sampling");
    }
    let permit = SNAPSHOTS.try_acquire().map_err(|_| "capacity")?;
    Ok(Slot { _snapshot: permit, readers: context.state.readback_readers.clone() })
}

/// Only the live receipt observer can arm this guard. If the request is
/// cancelled during post-commit cleanup the observer drops its copy too.
#[derive(Clone, Default)]
pub(crate) struct Commit(Arc<Mutex<Option<Outcome>>>);

impl Commit {
    pub(crate) fn observer(&self, context: &Context) -> impl Fn() + Send + Sync + 'static {
        let pending = self.clone();
        let route = context.route.name();
        let eligible = context.state.eligible_creates.clone();
        let counter = context.state.create_readbacks.clone();
        move || {
            eligible.add(1, &[("operation", route.into())]);
            *pending.0.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(Outcome { route, counter: counter.clone(), skip: Some("response") });
        }
    }

    pub(crate) fn schedule(
        self,
        response: &mut Response,
        slot: Result<Slot, &'static str>,
        snapshot: Option<Snapshot>,
    ) {
        let Some(mut outcome) = self.0.lock().unwrap_or_else(|e| e.into_inner()).take() else {
            return;
        };
        let permit = match slot {
            Ok(permit) => permit,
            Err(reason) => {
                outcome.skip = Some(reason);
                return;
            }
        };
        let Some(snapshot) = snapshot else {
            outcome.skip = Some("snapshot");
            return;
        };
        outcome.skip = Some("send");
        response.after_send(async move {
            let slot = permit;
            outcome.skip = Some("cancelled");
            // Queue only after transport flush. Never wait for capacity in the handler.
            let Ok(Ok(_reader)) = utopia_async::timeout(Duration::from_millis(250), slot.readers.acquire()).await
            else {
                outcome.skip = None;
                outcome.record("skipped", "capacity");
                return;
            };
            let word = match utopia_async::timeout(Duration::from_secs(2), snapshot.diagnose()).await {
                Ok(Ok((Verdict::Match, _))) => "match",
                Ok(Ok((Verdict::Mismatch, Some(detail)))) => {
                    // The initial mismatch is final even if the diagnostic read fails or is cancelled.
                    outcome.skip = None;
                    outcome.count("mismatch", "none");
                    let mut log = MismatchLog { route: outcome.route, detail, recheck: "cancelled" };
                    utopia_async::sleep(Duration::from_millis(50)).await;
                    log.recheck = match utopia_async::timeout(Duration::from_secs(2), log.detail.changed()).await {
                        Ok(Ok(true)) => "changed",
                        Ok(Ok(false)) => "unchanged",
                        Ok(Err(_)) | Err(_) => "error",
                    };
                    return;
                }
                Ok(Ok((Verdict::Changed, _))) => "changed",
                Ok(Ok((Verdict::Missing, _))) => "missing",
                Ok(Ok((Verdict::Mismatch, None))) | Ok(Err(_)) | Err(_) => "error",
            };
            outcome.skip = None;
            outcome.record(word, "none");
        });
    }
}

/// How an update guarded its row, for the mismatch line. SQLite has no row locks: its guarantee
/// is that a write on a stale snapshot fails, so it never reads `held`.
fn lock_word(adapter: &str, locked: Option<bool>) -> &'static str {
    match (locked, adapter) {
        (Some(true), "sqlite") => "snapshot",
        (Some(true), _) => "held",
        (Some(false), _) => "not_held",
        (None, _) => "none",
    }
}

fn is_update(route: &str) -> bool {
    matches!(
        route,
        "updateDocument"
            | "updateRow"
            | "incrementDocumentAttribute"
            | "decrementDocumentAttribute"
            | "incrementRowColumn"
            | "decrementRowColumn"
    )
}

// Only log the comparison labels, never a document or a driver error.
struct MismatchLog {
    route: &'static str,
    detail: Mismatch,
    recheck: &'static str,
}

impl Drop for MismatchLog {
    fn drop(&mut self) {
        let fields = self.detail.fields();
        let recheck = self.recheck;
        let route = self.route;
        // Which engine wrote, and whether an update held its row until commit, so a mismatch
        // from two writers that did not serialize tells itself apart from a bad write.
        let adapter = self.detail.engine();
        let row_lock = lock_word(adapter, self.detail.row_locked());
        if is_update(route) {
            tracing::info!(parent: None, route, word = "mismatch", reason = "none", ?fields, recheck, adapter, row_lock, "database update readback");
        } else {
            tracing::info!(parent: None, route, word = "mismatch", reason = "none", ?fields, recheck, adapter, row_lock, "database create readback");
        }
    }
}

/// One owner from commit through flush and detached verification. A dropped
/// response, aborted task or early return must still close the accounting.
struct Outcome {
    route: &'static str,
    counter: Counter,
    skip: Option<&'static str>,
}

impl Outcome {
    fn count(&self, word: &'static str, reason: &'static str) {
        self.counter.add(1, &[("operation", self.route.into()), ("word", word.into()), ("reason", reason.into())]);
    }

    fn record(&self, word: &'static str, reason: &'static str) {
        self.count(word, reason);
        if is_update(self.route) {
            tracing::info!(parent: None, route = self.route, word, reason, "database update readback");
        } else {
            tracing::info!(parent: None, route = self.route, word, reason, "database create readback");
        }
    }
}

impl Drop for Outcome {
    fn drop(&mut self) {
        if let Some(reason) = self.skip {
            self.record("skipped", reason);
        }
    }
}

#[cfg(test)]
mod lock_words {
    use super::lock_word;

    #[test]
    fn sqlite_never_claims_a_row_lock() {
        assert_eq!(lock_word("sqlite", Some(true)), "snapshot");
        assert_eq!(lock_word("mariadb", Some(true)), "held");
        assert_eq!(lock_word("mongodb", Some(false)), "not_held");
        assert_eq!(lock_word("postgres", None), "none");
    }
}
