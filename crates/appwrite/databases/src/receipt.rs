//! Temporary recovery evidence for single document and row mutations. Never put a
//! public identifier, request path, payload, or error in this log or its counter.
//! DELETE identifies the direct target only. Cascades and other onDelete changes
//! to related rows are outside this receipt.

use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use appwrite_core::database::documents::sequence_text;
use appwrite_core::platform::params::ObserveWrite;
use hmac::{Hmac, Mac};
use utopia_database::database::CommitOutcome;
use utopia_database::value::to_text;
use utopia_database::{Database, Document, Result, Value};

use crate::api::Parents;

const COMMITTED: &str = "databases.writes.committed";

struct Receipt {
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
            self.log(time, "committed", row);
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
    row_id: Option<&str>,
    confirmed: impl Fn(Option<&str>) + Send + Sync + 'static,
) -> Result<T> {
    let context = context.write_observation();
    if context.config.edition != "cloud" || context.shadow || appwrite_core::shadow::dry_run().is_some() {
        return write.await;
    }
    let receipt = Arc::new(Receipt {
        build: context.config.version.clone(),
        correlation: row_id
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
                    confirmed(observer.correlation.as_deref());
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
}
