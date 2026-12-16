//! PHP publishes immediate messages as processing. Only scheduled jobs transition
//! on dequeue. Keep overlapping deliveries in one runner behind the same gate.
use appwrite_core::database::documents::Attributes;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use tokio::sync::Mutex as Gate;
use utopia_database::{Database, Document, Result, Value as Field};

type Key = (String, String);

#[derive(Default)]
pub struct Claims(Mutex<HashMap<Key, Weak<Gate<()>>>>);

impl Claims {
    pub async fn run<T>(&self, project: &str, id: &str, job: impl Future<Output = T>) -> T {
        let key = (project.to_owned(), id.to_owned());
        let gate = {
            let mut active = self.0.lock().unwrap();
            let slot = active.entry(key.clone()).or_default();
            slot.upgrade().unwrap_or_else(|| {
                let gate = Arc::new(Gate::new(()));
                *slot = Arc::downgrade(&gate);
                gate
            })
        };
        let guard = gate.lock().await;
        let result = job.await;
        drop(guard);
        let mut active = self.0.lock().unwrap();
        if Arc::strong_count(&gate) == 1 {
            active.remove(&key);
        }
        result
    }
}

pub async fn acquire(db: &Database, id: &str) -> Result<Option<Document>> {
    let observed = db.get_document("messages", id, vec![], false).await?;
    if observed.is_empty() {
        return Ok(None);
    }
    db.with_transaction(|| async {
        let row = db.get_document("messages", id, vec![], true).await?;
        if row.is_empty() || row.sequence() != observed.sequence() || row.string("status") != observed.string("status")
        {
            return Ok(None);
        }
        match row.string_or_empty("status").as_str() {
            "scheduled" => {
                let patch = Document::from_pairs([("status", Field::from("processing"))])?;
                Ok(Some(db.update_document("messages", id, patch).await?))
            }
            "processing" => Ok(Some(row)),
            _ => Ok(None),
        }
    })
    .await
}

/// A provider call never runs inside a retryable database transaction.
pub async fn complete(db: &Database, claimed: &Document, fields: &Value) -> Result<()> {
    db.with_transaction(|| async {
        let row = db.get_document("messages", claimed.id(), vec![], true).await?;
        if !row.is_empty() && row.sequence() == claimed.sequence() && row.string_or_empty("status") == "processing" {
            let patch = Document::from_pairs(
                fields.as_object().unwrap().iter().map(|(k, v)| (k.as_str(), Field::from_json(v))),
            )?;
            db.update_document("messages", claimed.id(), patch).await?;
        }
        Ok(())
    })
    .await
}
