//! An alert's escalation timer: when the next step of its escalation is due. The time is kept on
//! the alert (`escalatesAt`) and in the alert's row in `schedules`, which the alerts scheduler
//! fires once when it is due. Moving `resourceUpdatedAt` re-arms that row.
//!
//! PHP: `Appwrite\Alert\Escalations`.
use appwrite_core::Result;
use appwrite_core::database::documents::Attributes;
use utopia_database::database::BATCH_SIZE;
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Query, Value};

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

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Step {
    #[serde(default)]
    pub delay: i64,
    #[serde(default)]
    pub roles: Vec<String>,
    #[serde(default)]
    pub user_ids: Vec<String>,
}

fn steps(document: &Document, attribute: &str) -> Result<Vec<Step>> {
    match document.json(attribute) {
        Some(steps) => serde_json::from_value(steps).map_err(|error| appwrite_core::Error::internal(error.to_string())),
        None => Ok(Vec::new()),
    }
}

pub(crate) async fn start(db: &Database, alert: Document, definition: &Document, now: Timestamp) -> Result<Document> {
    if is_escalating(&alert) {
        return Ok(alert);
    }
    let steps = steps(definition, "steps")?;
    let Some(first) = steps.first() else {
        return Ok(alert);
    };
    let next = if alert.get("acknowledgedAt").is_none() { now.add_seconds(first.delay).into() } else { Value::Null };
    let snapshot = serde_json::to_value(steps).map_err(|error| appwrite_core::Error::internal(error.to_string()))?;
    let mut changes = Document::default();
    changes
        .put("escalationId", definition.string_or_empty("escalationId").as_str().into())
        .put("escalationSteps", Value::from_json(&snapshot))
        .put("escalationRepeat", definition.get("repeat").cloned().unwrap_or_else(|| 0i64.into()))
        .put("escalationStep", 0i64.into())
        .put("escalationRound", 0i64.into())
        .put("escalatesAt", next);
    write(db, &alert, changes).await
}

pub(crate) async fn send_due(
    db: &Database,
    reading: &crate::evaluation::Reading<'_>,
    mut alert: Document,
    publications: &impl crate::evaluation::Publications,
) -> Result<Document> {
    use crate::evaluation::{Audience, Notice, Status};

    let steps = steps(&alert, "escalationSteps")?;
    let mut now = reading.at;
    let mut notified = false;
    while alert.get("acknowledgedAt").is_none() && alert.datetime("escalatesAt").is_some_and(|due| due <= now) {
        let index = alert.json("escalationStep").and_then(|value| value.as_u64()).unwrap_or_default() as usize;
        let round = alert.json("escalationRound").and_then(|value| value.as_i64()).unwrap_or_default();
        let Some(step) = steps.get(index) else {
            return stop(db, alert).await;
        };
        let key = format!("escalation:{}:{round}:{index}", alert.id());
        let audience = Audience { roles: &step.roles, users: &step.user_ids, key: &key };
        let notice = Notice {
            status: Status::Firing,
            at: alert.datetime("$createdAt").unwrap_or(now),
            audience: Some(audience),
        };
        let reached = publications.notify(reading, &alert, notice).await?;

        now = Timestamp::now();
        let repeat = alert.json("escalationRepeat").and_then(|value| value.as_i64()).unwrap_or_default();
        let mut changes = Document::default();
        if let Some(next) = steps.get(index + 1) {
            changes
                .put("escalationStep", (index as i64 + 1).into())
                .put("escalatesAt", now.add_seconds(next.delay).into());
        } else if round < repeat {
            let cooldown = reading.monitor.json("cooldown").and_then(|value| value.as_i64()).unwrap_or_default();
            changes
                .put("escalationStep", 0i64.into())
                .put("escalationRound", (round + 1).into())
                .put("escalatesAt", now.add_seconds(cooldown + steps[0].delay).into());
        } else {
            changes.put("escalationStep", (steps.len() as i64).into()).put("escalatesAt", Value::Null);
        }

        let mut members = alert.strings("escalationUserIds");
        for user in reached {
            if !members.contains(&user) {
                members.push(user);
            }
        }
        changes.put("escalationUserIds", utopia_database::value::list(members.iter().map(|user| user.as_str().into())));
        alert = write(db, &alert, changes).await?;
        notified = true;
    }

    if !notified && alert.get("escalatesAt").is_some() {
        schedule(db, &alert).await?;
    }
    Ok(alert)
}

pub(crate) async fn forget(db: &Database, alert_id: &str, region: &str) -> Result<()> {
    let queries = vec![
        Query::equal("region", [region]),
        Query::equal("resourceType", [ESCALATION]),
        Query::equal("resourceId", [alert_id]),
        Query::equal("active", [true]),
    ];
    let mut changes = Document::default();
    changes.put("active", false.into()).put("resourceUpdatedAt", Timestamp::now().into());
    db.authorization()
        .skip(db.skip_filters(
            Some(&["encrypt"]),
            db.update_documents(schedules::COLLECTION, changes, queries, BATCH_SIZE, None),
        ))
        .await?;
    Ok(())
}
