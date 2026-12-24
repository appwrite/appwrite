//! Temporary Cloud rollout check for live single creates and updates, and for one row of each
//! committed transaction. Count at the commit boundary, even if the request never reaches a
//! successful flush.

use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use appwrite_core::jobs::Jobs;
use appwrite_core::platform::params::ObserveWrite;
use utopia_async::sync::{Semaphore, SemaphorePermit};
use utopia_database::database::readback::{Mismatch, Snapshot, Verdict};
use utopia_http::Response;
use utopia_telemetry::Counter;

use crate::receipt;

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
    pub(crate) fn transaction(
        context: &impl ObserveWrite,
        created: Option<(&str, &str)>,
        operations: usize,
        sampled: bool,
    ) -> Self {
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
            receipt: None,
            row_sequence: None,
            pre: None,
            skip: Some("response"),
            transaction: Some(Transaction { project: context.project.sequence.parse().ok(), operations }),
        }))))
    }

    pub(crate) fn observer(
        &self,
        context: &impl ObserveWrite,
        sampled: bool,
    ) -> impl Fn(Option<&str>, &receipt::Slot) + Send + Sync + 'static {
        let pending = self.clone();
        let context = context.write_observation();
        let route = context.operation;
        let eligible = context.eligible_creates.clone();
        let counter = context.create_readbacks.clone();
        move |key, receipt| {
            eligible.add(1, &[("operation", route.into())]);
            *pending.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(Outcome {
                route,
                update: is_update(route),
                counter: counter.clone(),
                create: key.map(|key| Create::observe(key, sampled)),
                recheck: None,
                receipt: Some(receipt.clone()),
                row_sequence: None,
                pre: None,
                skip: Some("response"),
                transaction: None,
            });
        }
    }

    /// Checks the row once the answer is sent.
    pub(crate) fn schedule(
        self,
        response: &mut Response,
        slot: Result<Slot, &'static str>,
        snapshot: Option<Snapshot>,
    ) {
        if let Some((mut outcome, slot, snapshot)) = self.ready(slot, snapshot) {
            outcome.skip = Some("send");
            // Queue only after transport flush.
            response.after_send(outcome.check(slot, snapshot));
        }
    }

    /// Checks the row from now on, in a job of its own that nothing waits for.
    pub(crate) fn begin(self, jobs: &Jobs, slot: Result<Slot, &'static str>, snapshot: Option<Snapshot>) {
        if let Some((outcome, slot, snapshot)) = self.ready(slot, snapshot) {
            jobs.spawn(outcome.check(slot, snapshot));
        }
    }

    /// The outcome to check with its permit and its snapshot. Without one of them it is recorded as skipped.
    fn ready(self, slot: Result<Slot, &'static str>, snapshot: Option<Snapshot>) -> Option<(Outcome, Slot, Snapshot)> {
        let mut outcome = self.0.lock().unwrap_or_else(|e| e.into_inner()).take()?;
        let slot = match slot {
            Ok(slot) => slot,
            Err(reason) => {
                outcome.skip = Some(reason);
                return None;
            }
        };
        let Some(snapshot) = snapshot else {
            outcome.skip = Some("snapshot");
            return None;
        };
        outcome.pre = snapshot.grant_pre_state();
        Some((outcome, slot, snapshot))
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
    receipt: Option<receipt::Slot>,
    detail: Mismatch,
    recheck: &'static str,
}

/// The row written, and the one it links to if that is the row that differs. The two can have the
/// same sequence, in different tables.
fn named_rows(written: Option<u64>, read: Option<u64>, linked: bool) -> (Option<u64>, Option<u64>) {
    if linked { (written, read) } else { (written.or(read), None) }
}

impl Drop for MismatchLog {
    fn drop(&mut self) {
        let (fields, labels) = (self.detail.fields(), self.detail.labels());
        let recheck = self.recheck;
        let route = self.route;
        let receipt = self.receipt.as_ref().and_then(|slot| slot.get());
        let written = receipt.and_then(|r| r.row);
        let (row_sequence, linked_row_sequence) = named_rows(written, self.detail.sequence(), self.detail.is_linked());
        // Which engine wrote, and whether an update held its row until commit, so a mismatch
        // from two writers that did not serialize tells itself apart from a bad write.
        let adapter = self.detail.engine();
        let row_lock = lock_word(adapter, self.detail.row_locked());
        if self.update {
            let date_sent = self.detail.date_sent();
            tracing::info!(parent: None, route, word = self.word, pre = self.pre, reason = "none", ?fields, ?labels, row_sequence, linked_row_sequence, recheck, adapter, row_lock, date_sent, time_ms = receipt.map(|r| r.time), build = receipt.map(|r| r.build.as_str()), project_sequence = receipt.and_then(|r| r.project), database_sequence = receipt.and_then(|r| r.database), table_sequence = receipt.and_then(|r| r.table), correlation = receipt.and_then(|r| r.correlation.as_deref()), "database update readback");
        } else {
            tracing::info!(parent: None, route, word = "mismatch", reason = "none", ?fields, ?labels, row_sequence, linked_row_sequence, recheck, adapter, row_lock, time_ms = receipt.map(|r| r.time), build = receipt.map(|r| r.build.as_str()), project_sequence = receipt.and_then(|r| r.project), database_sequence = receipt.and_then(|r| r.database), table_sequence = receipt.and_then(|r| r.table), correlation = self.create.as_ref().map(|c| c.key.as_str()), "database create readback");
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
    /// The receipt of the write. A transaction has none.
    receipt: Option<receipt::Slot>,
    row_sequence: Option<u64>,
    recheck: Option<&'static str>,
    skip: Option<&'static str>,
    transaction: Option<Transaction>,
}

/// What the line of a committed transaction says beside the result of its check.
#[derive(Clone, Copy)]
struct Transaction {
    project: Option<u64>,
    operations: usize,
}

impl Outcome {
    /// Reads the row back and records what it finds, once.
    async fn check(mut self, slot: Slot, snapshot: Snapshot) {
        self.skip = Some("cancelled");
        // Never wait for capacity in the handler.
        let Ok(Ok(_reader)) = utopia_async::timeout(Duration::from_millis(250), slot.readers.acquire()).await else {
            self.skip = None;
            self.record("skipped", "capacity");
            return;
        };
        // Freeze evidence before the first lookup. A later delete cannot explain an earlier miss.
        if self.create.is_some() {
            self.row_sequence = snapshot.single_insert_sequence();
        }
        let deleted = self.create.as_ref().and_then(|create| create.deleted.get().copied());
        let proven = deleted.is_some()
            && deleted == self.row_sequence
            && matches!(snapshot.engine(), "mysql" | "mariadb" | "sqlite");
        let word = match utopia_async::timeout(Duration::from_secs(2), snapshot.diagnose_retaining_missing()).await {
            Ok(Ok((Verdict::Match, _, _))) => "match",
            Ok(Ok((verdict @ (Verdict::Mismatch | Verdict::SameDate | Verdict::DriftPreserved), Some(detail), _))) => {
                let word = match verdict {
                    Verdict::DriftPreserved => "drift-preserved",
                    Verdict::SameDate => "same-date",
                    _ => "mismatch",
                };
                // The initial mismatch is final even if the diagnostic read fails or is cancelled.
                self.skip = None;
                self.count(word, "none");
                let mut log = MismatchLog {
                    route: self.route,
                    update: self.update,
                    word,
                    pre: self.pre,
                    create: self.create.take(),
                    receipt: self.receipt.take(),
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
                if matches!(self.route, "createDocument" | "createRow") || self.create.is_some() =>
            {
                // Once the first miss is known, cancellation or error must not hide it.
                self.recheck = Some("cancelled");
                utopia_async::sleep(Duration::from_millis(50)).await;
                let result = match utopia_async::timeout(Duration::from_secs(2), missing.still_missing()).await {
                    Ok(Ok(true)) => "absent",
                    Ok(Ok(false)) => "present",
                    Ok(Err(_)) | Err(_) => "error",
                };
                self.recheck = Some(result);
                if proven && result == "absent" { "gone" } else { "missing" }
            }
            Ok(Ok((Verdict::Missing, _, _))) => "missing",
            Ok(Ok((Verdict::Mismatch | Verdict::SameDate | Verdict::DriftPreserved, None, _)))
            | Ok(Err(_))
            | Err(_) => "error",
        };
        self.skip = None;
        self.record(word, "none");
    }

    fn count(&self, word: &'static str, reason: &'static str) {
        self.counter.add(1, &[("operation", self.route.into()), ("word", word.into()), ("reason", reason.into())]);
        if let Some(Transaction { project, operations }) = self.transaction {
            tracing::info!(parent: None, route = self.route, project_sequence = project, operations, word, reason, "database transaction committed");
        }
    }

    fn record(&self, word: &'static str, reason: &'static str) {
        self.count(word, reason);
        // The counter is enough for a row that was stored as written.
        if word == "match" {
            return;
        }
        let receipt = self.receipt.as_ref().and_then(|slot| slot.get());
        let row = receipt.and_then(|r| r.row);
        if self.update {
            tracing::info!(parent: None, route = self.route, word, pre = self.pre, reason, row_sequence = row, time_ms = receipt.map(|r| r.time), build = receipt.map(|r| r.build.as_str()), project_sequence = receipt.and_then(|r| r.project), database_sequence = receipt.and_then(|r| r.database), table_sequence = receipt.and_then(|r| r.table), correlation = receipt.and_then(|r| r.correlation.as_deref()), "database update readback");
        } else {
            // A tracked create names its row only if no linked row can be the missing one.
            let row_sequence = self.row_sequence.or(row.filter(|_| self.create.is_none()));
            tracing::info!(parent: None, route = self.route, word, reason, time_ms = receipt.map(|r| r.time), build = receipt.map(|r| r.build.as_str()), project_sequence = receipt.and_then(|r| r.project), database_sequence = receipt.and_then(|r| r.database), table_sequence = receipt.and_then(|r| r.table), correlation = self.create.as_ref().map(|c| c.key.as_str()), row_sequence, recheck = self.recheck, "database create readback");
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

#[cfg(test)]
mod receipts {
    use utopia_telemetry::{MemoryTelemetry, Telemetry};

    use super::*;

    #[derive(Clone, Default)]
    struct Log(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Log {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(data);
            Ok(data.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_failed_check_names_its_write() {
        let log = Log::default();
        let writer = log.clone();
        let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
        let _guard = tracing::subscriber::set_default(subscriber);
        let slot = receipt::Slot::default();
        let _ = slot.set(receipt::Committed {
            time: 5,
            build: "test".into(),
            project: Some(1),
            database: Some(2),
            table: Some(3),
            row: Some(7),
            correlation: None,
        });
        let outcome = |route: &'static str, create: Option<Arc<Create>>| Outcome {
            pre: None,
            route,
            update: is_update(route),
            counter: MemoryTelemetry::new().counter("test", None, None),
            create,
            receipt: Some(slot.clone()),
            row_sequence: None,
            recheck: None,
            skip: None,
            transaction: None,
        };
        let line = |outcome: Outcome, word| {
            outcome.record(word, "none");
            String::from_utf8(std::mem::take(&mut *log.0.lock().unwrap())).unwrap()
        };
        let fields = ["time_ms=5", "build=\"test\"", "project_sequence=1", "database_sequence=2", "table_sequence=3"];
        for word in ["missing", "error"] {
            for route in ["updateRow", "upsertRow"] {
                let line = line(outcome(route, None), word);
                for field in fields.iter().chain(&["row_sequence=7"]) {
                    assert!(line.split_whitespace().any(|part| part == *field), "{field}: {line}");
                }
            }
            // The missing row can be one the created row links to.
            let line = line(outcome("createRow", Some(Create::observe("key", false))), word);
            assert!(line.contains(fields[0]) && !line.contains("row_sequence=7"), "{line}");
        }
        assert!(line(outcome("updateRow", None), "match").is_empty());
        // The one row proven at the check, not the receipt's.
        let mut created = outcome("createRow", Some(Create::observe("key", false)));
        created.row_sequence = Some(9);
        assert!(line(created, "missing").split_whitespace().any(|part| part == "row_sequence=9"));
    }

    #[test]
    fn a_linked_row_is_named_beside_the_written_one() {
        assert_eq!(named_rows(Some(7), Some(7), false), (Some(7), None));
        assert_eq!(named_rows(Some(7), Some(4), true), (Some(7), Some(4)));
        assert_eq!(named_rows(Some(7), Some(7), true), (Some(7), Some(7)));
        // A transaction has no receipt.
        assert_eq!(named_rows(None, Some(7), false), (Some(7), None));
    }
}
