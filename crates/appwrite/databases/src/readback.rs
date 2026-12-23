//! Temporary Cloud rollout check for live single creates and updates, and for one row of each
//! committed transaction. Count at the commit boundary, even if the request never reaches a
//! successful flush.

use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use appwrite_core::platform::params::ObserveWrite;
use utopia_async::sync::{Semaphore, SemaphorePermit};
use utopia_database::database::readback::{Mismatch, Snapshot, Verdict};
use utopia_http::Response;
use utopia_telemetry::Counter;

// Bound retained snapshots across in-flight writes, queued checks and active reads.
// A burst may fill the queue without taking that many database connections.
static SNAPSHOTS: Semaphore = Semaphore::const_new(64);

// A delete can prove absence only for a sampled create already committed in
// this process. Keep weak references so cancellation cannot retain a snapshot.
static CREATES: Mutex<Vec<Weak<Create>>> = Mutex::new(Vec::new());

struct Create {
    key: String,
    deleted: OnceLock<u64>,
}

impl Create {
    fn observe(key: &str, sampled: bool) -> Arc<Self> {
        let create = Arc::new(Self { key: key.to_owned(), deleted: OnceLock::new() });
        if sampled {
            let mut active = CREATES.lock().unwrap_or_else(|e| e.into_inner());
            active.retain(|entry| entry.strong_count() > 0);
            active.push(Arc::downgrade(&create));
        }
        create
    }
}

pub(crate) fn deleted(key: &str, sequence: u64) {
    let active = CREATES.lock().unwrap_or_else(|e| e.into_inner());
    for create in active.iter().filter_map(Weak::upgrade) {
        if create.key == key {
            let _ = create.deleted.set(sequence);
        }
    }
}

#[derive(Clone)]
pub(crate) struct Nested {
    pub key: String,
    pub table: String,
}

/// Keep both images under the same queue permit, deadline and commit receipt.
pub(crate) async fn capture_nested<T>(
    link: Option<&Nested>,
    owner: &str,
    capture: impl std::future::Future<Output = (utopia_database::Result<T>, Option<Snapshot>)>,
) -> (utopia_database::Result<T>, Option<Snapshot>) {
    match link {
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

pub(crate) fn sample(context: &impl ObserveWrite) -> Result<Slot, &'static str> {
    let context = context.write_observation();
    if context.config.edition != "cloud"
        || context.shadow
        || appwrite_core::shadow::dry_run().is_some()
        || !context.config.sample_create_readback()
    {
        return Err("sampling");
    }
    let permit = SNAPSHOTS.try_acquire().map_err(|_| "capacity")?;
    Ok(Slot { _snapshot: permit, readers: context.readback_readers.clone() })
}

/// Only the live receipt observer can arm this guard. If the request is
/// cancelled during post-commit cleanup the observer drops its copy too.
#[derive(Clone, Default)]
pub(crate) struct Commit(Arc<Mutex<Option<Outcome>>>);

impl Commit {
    /// The check of a replayed transaction, armed once its database transaction has committed.
    /// `created` is the row to read back when the commit created or upserted it. As on the single
    /// upsert route, an upsert counts as a create.
    pub(crate) fn transaction(context: &impl ObserveWrite, created: Option<(&str, &str)>, sampled: bool) -> Self {
        let context = context.write_observation();
        if context.config.edition != "cloud" || context.shadow || appwrite_core::shadow::dry_run().is_some() {
            return Self::default();
        }
        context.eligible_creates.add(1, &[("operation", context.operation.into())]);
        let key = created.and_then(|(table, id)| {
            crate::receipt::correlation(&context.config.openssl_key_v1, &context.project.id, table, id)
        });
        Self(Arc::new(Mutex::new(Some(Outcome {
            route: context.operation,
            update: created.is_none(),
            counter: context.create_readbacks.clone(),
            create: key.map(|key| Create::observe(&key, sampled)),
            recheck: None,
            row_sequence: None,
            pre: None,
            skip: Some("response"),
        }))))
    }

    pub(crate) fn observer(
        &self,
        context: &impl ObserveWrite,
        sampled: bool,
    ) -> impl Fn(Option<&str>) + Send + Sync + 'static {
        let pending = self.clone();
        let context = context.write_observation();
        let route = context.operation;
        let eligible = context.eligible_creates.clone();
        let counter = context.create_readbacks.clone();
        move |key| {
            eligible.add(1, &[("operation", route.into())]);
            *pending.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(Outcome {
                route,
                update: is_update(route),
                counter: counter.clone(),
                create: key.map(|key| Create::observe(key, sampled)),
                recheck: None,
                row_sequence: None,
                pre: None,
                skip: Some("response"),
            });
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
        outcome.pre = snapshot.grant_pre_state();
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
            // Freeze evidence before the first lookup. A later delete cannot explain an earlier miss.
            if outcome.create.is_some() {
                outcome.row_sequence = snapshot.single_insert_sequence();
            }
            let deleted = outcome.create.as_ref().and_then(|create| create.deleted.get().copied());
            let proven = deleted.is_some()
                && deleted == outcome.row_sequence
                && matches!(snapshot.engine(), "mysql" | "mariadb" | "sqlite");
            let word = match utopia_async::timeout(Duration::from_secs(2), snapshot.diagnose_retaining_missing()).await
            {
                Ok(Ok((Verdict::Match, _, _))) => "match",
                Ok(Ok((verdict @ (Verdict::Mismatch | Verdict::DriftPreserved), Some(detail), _))) => {
                    let word = if verdict == Verdict::DriftPreserved { "drift-preserved" } else { "mismatch" };
                    // The initial mismatch is final even if the diagnostic read fails or is cancelled.
                    outcome.skip = None;
                    outcome.count(word, "none");
                    let mut log = MismatchLog {
                        route: outcome.route,
                        update: outcome.update,
                        word,
                        pre: outcome.pre,
                        create: outcome.create.take(),
                        detail,
                        recheck: "cancelled",
                    };
                    utopia_async::sleep(Duration::from_millis(50)).await;
                    log.recheck = match utopia_async::timeout(Duration::from_secs(2), log.detail.changed()).await {
                        Ok(Ok(true)) => "changed",
                        Ok(Ok(false)) => "unchanged",
                        Ok(Err(_)) | Err(_) => "error",
                    };
                    return;
                }
                Ok(Ok((Verdict::Changed, _, _))) => "changed",
                Ok(Ok((Verdict::Missing, _, Some(missing))))
                    if matches!(outcome.route, "createDocument" | "createRow") || outcome.create.is_some() =>
                {
                    // Once the first miss is known, cancellation or error must not hide it.
                    outcome.recheck = Some("cancelled");
                    utopia_async::sleep(Duration::from_millis(50)).await;
                    let result = match utopia_async::timeout(Duration::from_secs(2), missing.still_missing()).await {
                        Ok(Ok(true)) => "absent",
                        Ok(Ok(false)) => "present",
                        Ok(Err(_)) | Err(_) => "error",
                    };
                    outcome.recheck = Some(result);
                    if proven && result == "absent" { "gone" } else { "missing" }
                }
                Ok(Ok((Verdict::Missing, _, _))) => "missing",
                Ok(Ok((Verdict::Mismatch | Verdict::DriftPreserved, None, _))) | Ok(Err(_)) | Err(_) => "error",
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
    word: &'static str,
    pre: Option<&'static str>,
    route: &'static str,
    update: bool,
    create: Option<Arc<Create>>,
    detail: Mismatch,
    recheck: &'static str,
}

impl Drop for MismatchLog {
    fn drop(&mut self) {
        let (fields, labels) = (self.detail.fields(), self.detail.labels());
        let recheck = self.recheck;
        let route = self.route;
        let row_sequence = self.detail.sequence();
        // Which engine wrote, and whether an update held its row until commit, so a mismatch
        // from two writers that did not serialize tells itself apart from a bad write.
        let adapter = self.detail.engine();
        let row_lock = lock_word(adapter, self.detail.row_locked());
        if self.update {
            tracing::info!(parent: None, route, word = self.word, pre = self.pre, reason = "none", ?fields, ?labels, row_sequence, recheck, adapter, row_lock, "database update readback");
        } else {
            tracing::info!(parent: None, route, word = "mismatch", reason = "none", ?fields, ?labels, row_sequence, recheck, adapter, row_lock, correlation = self.create.as_ref().map(|c| c.key.as_str()), "database create readback");
        }
    }
}

/// One owner from commit through flush and detached verification. A dropped
/// response, aborted task or early return must still close the accounting.
struct Outcome {
    pre: Option<&'static str>,
    route: &'static str,
    /// Whether the row was updated. A transaction's route does not tell.
    update: bool,
    counter: Counter,
    create: Option<Arc<Create>>,
    row_sequence: Option<u64>,
    recheck: Option<&'static str>,
    skip: Option<&'static str>,
}

impl Outcome {
    fn count(&self, word: &'static str, reason: &'static str) {
        self.counter.add(1, &[("operation", self.route.into()), ("word", word.into()), ("reason", reason.into())]);
    }

    fn record(&self, word: &'static str, reason: &'static str) {
        self.count(word, reason);
        // The counter is enough for a row that was stored as written.
        if word == "match" {
            return;
        }
        if self.update {
            tracing::info!(parent: None, route = self.route, word, pre = self.pre, reason, "database update readback");
        } else {
            tracing::info!(parent: None, route = self.route, word, reason, correlation = self.create.as_ref().map(|c| c.key.as_str()), row_sequence = self.row_sequence, recheck = self.recheck, "database create readback");
        }
    }
}

impl Drop for Outcome {
    fn drop(&mut self) {
        if self.recheck == Some("cancelled") {
            self.record("missing", "none");
        } else if let Some(reason) = self.skip {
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
