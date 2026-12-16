//! Commit ownership before any provider or usage call. Never lease an uncertain
//! send back to another consumer. Only the owner may replace the pending result.
use appwrite_core::database::documents::Attributes;
use md5::{Digest, Md5};
use serde_json::{Value, json};
use utopia_database::{Database, Document, Kind, Result, Value as Field};

pub const PENDING: &str = "Delivery unconfirmed. Reconcile before resending.";

pub async fn acquire(db: &Database, id: &str) -> Result<Option<Document>> {
    db.with_transaction(|| async {
        let row = db.get_document("messages", id, vec![], true).await?;
        if row.is_empty()
            || !matches!(row.string_or_empty("status").as_str(), "scheduled" | "processing")
            || row.strings("deliveryErrors").iter().any(|e| e == PENDING)
        {
            return Ok(None);
        }
        let patch = Document::from_pairs([
            ("status", Field::from("processing")),
            ("deliveryErrors", Field::from_json(&json!([PENDING]))),
        ])?;
        Ok(Some(db.update_document("messages", id, patch).await?))
    })
    .await
}

/// A provider call never runs inside a retryable database transaction.
pub async fn complete(db: &Database, claimed: &Document, fields: &Value) -> Result<()> {
    db.with_transaction(|| async {
        let row = db.get_document("messages", claimed.id(), vec![], true).await?;
        if !row.is_empty()
            && row.sequence() == claimed.sequence()
            && row.string_or_empty("status") == "processing"
            && row.strings("deliveryErrors") == [PENDING]
        {
            let patch = Document::from_pairs(
                fields.as_object().unwrap().iter().map(|(k, v)| (k.as_str(), Field::from_json(v))),
            )?;
            db.update_document("messages", claimed.id(), patch).await?;
        }
        Ok(())
    })
    .await
}

#[derive(Clone, Copy)]
pub struct SmsJob<'a> {
    pub pid: &'a str,
    pub timestamp: i64,
    pub retention: u64,
}

impl SmsJob<'_> {
    // Cleanup is by access time. A receipt can never be older than the job.
    pub fn eligible(&self) -> bool {
        let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) else { return false };
        let Ok(timestamp) = u64::try_from(self.timestamp) else { return false };
        !self.pid.is_empty() && now.as_secs().saturating_sub(timestamp) < self.retention
    }
}

/// Internal SMS has no message row. Use a unique insert in the project's
/// database-backed cache index, never an in-process or evictable Redis lock.
/// The broker PID is stable across redelivery. No address or message is stored.
pub async fn reserve_sms(db: &Database, pid: &str) -> Result<bool> {
    let id = format!("sms-{:x}", Md5::digest(pid.as_bytes()));
    let doc = Document::from_pairs([
        ("$id", Field::from(id.as_str())),
        ("resourceType", Field::from("messaging")),
        ("resource", Field::from("internal-sms")),
        ("accessedAt", Field::from(utopia_database::datetime::now().as_str())),
    ])?;
    match db.create_document("cache", doc).await {
        Ok(_) => Ok(true),
        Err(e) if e.is_a(Kind::Duplicate) => Ok(false),
        Err(e) => Err(e),
    }
}
