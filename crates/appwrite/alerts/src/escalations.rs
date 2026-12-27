//! An alert's escalation timer: when the next step of its escalation is due. The time is kept on
//! the alert (`escalatesAt`) and in the alert's row in `schedules`, which the alerts scheduler
//! fires once when it is due. Moving `resourceUpdatedAt` re-arms that row.
//!
//! PHP: `Appwrite\Alert\Escalations`.
use appwrite_core::Result;
use appwrite_core::database::documents::Attributes;
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Value};

use crate::schedules;

const ALERTS: &str = "monitorAlerts";
const ESCALATION: &str = "escalation";

fn is_escalating(alert: &Document) -> bool {
    !alert.string_or_empty("escalationId").is_empty()
}

/// Stops the escalation, as acknowledging or resolving the alert does. The step it reached is
/// kept, so a resumed escalation goes on from it.
pub async fn stop(db: &Database, alert: Document) -> Result<Document> {
    if !is_escalating(&alert) {
        return Ok(alert);
    }

    let mut changes = Document::default();
    changes.put("escalatesAt", Value::Null);
    write(db, &alert, changes).await
}

async fn write(db: &Database, alert: &Document, changes: Document) -> Result<Document> {
    let alert = db.authorization().skip(db.update_document(ALERTS, alert.id(), changes)).await?;
    schedule(db, &alert).await?;
    Ok(alert)
}

/// Creates or refreshes the alert's row in `schedules`: due at the alert's `escalatesAt`, or
/// inactive without one.
async fn schedule(db: &Database, alert: &Document) -> Result<()> {
    let at = alert.get("escalatesAt").cloned();
    let schedule = schedules::find(db, ESCALATION, alert).await?;
    if schedule.is_empty() && at.is_none() {
        return Ok(());
    }

    let mut changes = if schedule.is_empty() { schedules::row(ESCALATION, alert) } else { Document::default() };
    changes.put("active", at.is_some().into());
    changes.put("schedule", at.unwrap_or_else(|| "".into()));
    changes.put("resourceUpdatedAt", Timestamp::now().into());

    let authorization = db.authorization();
    if schedule.is_empty() {
        authorization.skip(db.create_document(schedules::COLLECTION, changes)).await?;
    } else {
        authorization.skip(db.update_document(schedules::COLLECTION, schedule.id(), changes)).await?;
    }
    Ok(())
}

/// Undoing an acknowledgement starts the pending step's delay again.
pub async fn resume(db: &Database, alert: Document) -> Result<Document> {
    if !is_escalating(&alert) || alert.get("escalatesAt").is_some() {
        return Ok(alert);
    }
    let index = alert.json("escalationStep").and_then(|v| v.as_u64()).unwrap_or_default() as usize;
    let steps = alert.json("escalationSteps");
    let Some(step) = steps.as_ref().and_then(|steps| steps.get(index)) else {
        return Ok(alert);
    };
    let delay = step.get("delay").and_then(|v| v.as_i64()).unwrap_or_default();
    let mut changes = Document::default();
    changes.put("escalatesAt", Timestamp::now().add_seconds(delay).into());
    write(db, &alert, changes).await
}
