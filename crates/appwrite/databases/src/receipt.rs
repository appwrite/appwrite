//! Temporary recovery evidence for single document and row mutations. Never put a
//! public identifier, request path, payload, or error in this log or its counter.
//! DELETE identifies the direct target only. Cascades and other onDelete changes
//! to related rows are outside this receipt.
//!
//! A committed update of a document or row is counted, and logged only if its request sent the
//! date. Its receipt is also on the line of a readback that is not a match.

use std::future::Future;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use appwrite_core::database::documents::sequence_text;
use appwrite_core::platform::params::ObserveWrite;
use hmac::{Hmac, Mac};
use utopia_database::database::CommitOutcome;
use utopia_database::value::to_text;
use utopia_database::{Database, Document, Result, Value};

use crate::api::Parents;

const COMMITTED: &str = "databases.writes.committed";

/// What the receipt of a committed write says, for the line of its readback.
pub(crate) struct Committed {
    pub time: u128,
    pub build: String,
    pub project: Option<u64>,
    pub database: Option<u64>,
    pub table: Option<u64>,
    pub row: Option<u64>,
    pub correlation: Option<String>,
}

/// Filled once the write has committed and its row is known.
pub(crate) type Slot = Arc<OnceLock<Committed>>;

/// What the route knows of the row before the write.
#[derive(Default)]
pub(crate) struct Row<'a> {
    pub id: Option<&'a str>,
    /// The request sent the update's date.
    pub date_sent: bool,
}

struct Receipt {
    committed: Slot,
    date_sent: bool,
    build: String,
    correlation: Option<String>,
    counter: utopia_telemetry::Counter,
    operation: &'static str,
    project: Option<u64>,
    database: Option<u64>,
    table: Option<u64>,
    pending: Mutex<Option<u128>>,
}

impl Receipt {
    fn observe(&self, outcome: CommitOutcome, sequence: &Value) {
        let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        let row = to_text(sequence).parse().ok();
        if outcome == CommitOutcome::Uncertain {
            self.log(time, "uncertain", row);
            return;
        }

        if matches!(self.operation, "deleteDocument" | "deleteRow")
            && let (Some(key), Some(sequence)) = (&self.correlation, row)
        {
            crate::readback::deleted(key, sequence);
        }
        self.counter.add(1, &[("operation", self.operation.into())]);
        if row.is_some() {
            self.commit(time, row);
        } else {
            // Batch INSERT and PUT can return their sequence only on the existing
            // readback. Keep the commit time even if that read fails or is cancelled.
            *self.pending.lock().unwrap_or_else(|e| e.into_inner()) = Some(time);
        }
    }

    fn finish(&self, document: Option<&Document>) {
        let time = self.pending.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(time) = time {
            let row = document.and_then(|d| sequence_text(d).parse().ok());
            self.commit(time, row);
        }
    }

    fn commit(&self, time: u128, row: Option<u64>) {
        let _ = self.committed.set(Committed {
            time,
            build: self.build.clone(),
            project: self.project,
            database: self.database,
            table: self.table,
            row,
            correlation: self.correlation.clone(),
        });
        if self.date_sent || !matches!(self.operation, "updateDocument" | "updateRow") {
            self.log(time, "committed", row);
        }
    }

    fn log(&self, time: u128, outcome: &str, row: Option<u64>) {
        tracing::info!(
            time_ms = time,
            build = %self.build,
            operation = self.operation,
            project_sequence = self.project,
            database_sequence = self.database,
            table_sequence = self.table,
            row_sequence = row,
            correlation = self.correlation.as_deref(),
            sequence_missing = self.project.is_none() || self.database.is_none() || self.table.is_none() || row.is_none(),
            outcome,
            date_sent = (self.date_sent && outcome == "committed").then_some(true),
            "database write receipt"
        );
    }
}

impl Drop for Receipt {
    fn drop(&mut self) {
        self.finish(None);
    }
}

// Domain-separated, length-framed and stable across Cloud replicas. No unkeyed fallback.
pub(crate) fn correlation(secret: &str, project: &str, table: &str, id: &str) -> Option<String> {
    if secret.is_empty() || project.is_empty() || table.is_empty() || id.is_empty() {
        return None;
    }
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()).ok()?;
    mac.update(b"appwrite/readback/row/v1");
    for part in [project, table, id] {
        mac.update(&(part.len() as u64).to_be_bytes());
        mac.update(part.as_bytes());
    }
    Some(hex::encode(&mac.finalize().into_bytes()[..16]))
}

pub(crate) async fn record_with_commit<T>(
    context: &impl ObserveWrite,
    parents: &Parents,
    db: &Database,
    write: impl Future<Output = Result<T>>,
    readback: fn(&T) -> Option<&Document>,
    row: Row<'_>,
    confirmed: impl Fn(Option<&str>, &Slot) + Send + Sync + 'static,
) -> Result<T> {
    let context = context.write_observation();
    if context.config.edition != "cloud" || context.shadow || appwrite_core::shadow::dry_run().is_some() {
        return write.await;
    }
    let receipt = Arc::new(Receipt {
        committed: Slot::default(),
        build: context.config.version.clone(),
        date_sent: row.date_sent,
        correlation: row
            .id
            .and_then(|id| correlation(&context.config.openssl_key_v1, &context.project.id, &parents.table, id)),
        counter: context.telemetry.counter(COMMITTED, Some("{write}"), None),
        operation: context.operation,
        project: context.project.sequence.parse().ok(),
        database: parents.database_sequence().parse().ok(),
        table: sequence_text(&parents.collection).parse().ok(),
        pending: Mutex::new(None),
    });
    let observer = receipt.clone();
    let result = db
        .observe_document_commit(
            &parents.table,
            move |outcome, sequence| {
                if outcome == CommitOutcome::Committed {
                    confirmed(observer.correlation.as_deref(), &observer.committed);
                }
                observer.observe(outcome, sequence);
            },
            write,
        )
        .await;
    receipt.finish(result.as_ref().ok().and_then(readback));
    result
}

#[cfg(test)]
mod tests {
    use utopia_telemetry::{Kind, MemoryTelemetry, Telemetry};

    use super::*;

    #[test]
    fn only_a_confirmed_commit_counts_even_when_readback_fails() {
        let telemetry = MemoryTelemetry::new();
        let receipt = Receipt {
            committed: Slot::default(),
            date_sent: false,
            build: "test".into(),
            correlation: None,
            counter: telemetry.counter(COMMITTED, Some("{write}"), None),
            operation: "createRow",
            project: Some(1),
            database: Some(2),
            table: Some(3),
            pending: Mutex::new(None),
        };
        receipt.observe(CommitOutcome::Uncertain, &Value::Null);
        assert!(telemetry.values(Kind::Counter, COMMITTED).unwrap_or_default().is_empty());
        receipt.observe(CommitOutcome::Committed, &Value::Null);
        drop(receipt);
        let points = telemetry.points(Kind::Counter, COMMITTED).unwrap();
        assert_eq!(points.len(), 1);
        assert_eq!(points[0].attributes, vec![("operation".into(), "createRow".into())]);
    }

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
    fn a_committed_update_is_counted_and_logged_only_with_a_sent_date() {
        let log = Log::default();
        let writer = log.clone();
        let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
        let _guard = tracing::subscriber::set_default(subscriber);
        for (operation, date_sent, logged) in [
            ("updateDocument", false, 0),
            ("updateRow", false, 0),
            ("updateDocument", true, 1),
            ("updateRow", true, 1),
            ("incrementRowColumn", false, 1),
            ("createRow", false, 1),
            ("upsertRow", false, 1),
            ("deleteRow", false, 1),
        ] {
            let telemetry = MemoryTelemetry::new();
            let receipt = || Receipt {
                committed: Slot::default(),
                date_sent,
                build: "test".into(),
                correlation: None,
                counter: telemetry.counter(COMMITTED, Some("{write}"), None),
                operation,
                project: Some(1),
                database: Some(2),
                table: Some(3),
                pending: Mutex::new(None),
            };
            let lines = || String::from_utf8(std::mem::take(&mut *log.0.lock().unwrap())).unwrap();

            receipt().observe(CommitOutcome::Uncertain, &Value::from("7"));
            let uncertain = lines();
            assert!(
                uncertain.contains("uncertain") && uncertain.contains("row_sequence=7"),
                "{operation}: {uncertain}"
            );
            assert!(telemetry.values(Kind::Counter, COMMITTED).unwrap_or_default().is_empty());

            let known = receipt();
            known.observe(CommitOutcome::Committed, &Value::from("7"));
            known.finish(None);
            let committed = lines();
            assert_eq!(committed.matches("committed").count(), logged, "{operation}: {committed}");
            assert_eq!(committed.contains("date_sent=true"), date_sent, "{operation}: {committed}");
            assert_eq!(known.committed.get().unwrap().row, Some(7));
            assert_eq!(telemetry.points(Kind::Counter, COMMITTED).unwrap().len(), 1);

            // A request cancelled before its readback has no row to name.
            let cancelled = receipt();
            let committed = cancelled.committed.clone();
            cancelled.observe(CommitOutcome::Committed, &Value::Null);
            assert!(committed.get().is_none());
            drop(cancelled);
            assert_eq!(lines().matches("committed").count(), logged, "{operation}");
            assert_eq!(committed.get().unwrap().row, None);
        }
    }
}
