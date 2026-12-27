//! A monitor's row in `schedules`, which the alerts scheduler evaluates the monitor from. The
//! scheduler syncs on `resourceUpdatedAt`, so every write moves it.
//!
//! PHP: `Appwrite\Alert\Schedules`.
use appwrite_core::Result;
use appwrite_core::database::documents::Attributes;
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Query, Value};

pub const COLLECTION: &str = "schedules";

const MONITOR: &str = "monitor";

/// The row of the monitor or alert `resource`, empty when it has none.
pub async fn find(db: &Database, kind: &str, resource: &Document) -> Result<Document> {
    let queries = vec![
        Query::equal("region", [resource.string_or_empty("region")]),
        Query::equal("resourceType", [kind]),
        Query::equal("projectId", [resource.string_or_empty("projectId")]),
        Query::equal("resourceId", [resource.id()]),
    ];
    Ok(db.authorization().skip(db.find_one(COLLECTION, queries)).await?)
}

/// What a new row says of the monitor or alert it is for.
pub fn row(kind: &str, resource: &Document) -> Document {
    let mut row = Document::default();
    row.put("region", resource.string_or_empty("region").as_str().into());
    row.put("resourceType", kind.into());
    row.put("resourceId", resource.id().into());
    row.put("resourceInternalId", resource.sequence_text().as_str().into());
    row.put("projectId", resource.string_or_empty("projectId").as_str().into());
    // An ID column, which takes no empty string for a monitor without a project.
    let project = resource.get("projectInternalId").filter(|sequence| sequence.truthy()).cloned();
    row.put("projectInternalId", project.unwrap_or(Value::Null));
    row
}

/// Creates or refreshes the monitor's schedule: active while the monitor is enabled.
pub async fn write(db: &Database, monitor: &Document) -> Result<()> {
    let schedule = find(db, MONITOR, monitor).await?;
    let is_active = monitor.boolean("enabled").unwrap_or(false);
    let now = Timestamp::now();

    if schedule.is_empty() {
        let mut row = row(MONITOR, monitor);
        row.put("schedule", "".into());
        row.put("active", is_active.into());
        row.put("resourceUpdatedAt", now.into());
        db.authorization().skip(db.create_document(COLLECTION, row)).await?;
    } else {
        let mut changes = Document::default();
        changes.put("active", is_active.into());
        changes.put("resourceUpdatedAt", now.into());
        db.authorization().skip(db.update_document(COLLECTION, schedule.id(), changes)).await?;
    }
    Ok(())
}

/// Stops a deleted monitor's schedule. The schedules sweep removes the row once the monitor is
/// gone.
pub async fn stop(db: &Database, monitor: &Document) -> Result<()> {
    let schedule = find(db, MONITOR, monitor).await?;
    if schedule.is_empty() {
        return Ok(());
    }

    let mut changes = Document::default();
    changes.put("active", false.into());
    changes.put("resourceUpdatedAt", Timestamp::now().into());
    db.authorization().skip(db.update_document(COLLECTION, schedule.id(), changes)).await?;
    Ok(())
}
