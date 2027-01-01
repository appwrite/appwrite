use appwrite_core::Result;
use appwrite_core::platform::ActionContext;
use utopia_database::database::BATCH_SIZE;
use utopia_database::{Database, Document, Query};

use crate::{events, model::Notification};

/// Keep all copies of an alert in sync. Only newly read notifications clear devices.
pub async fn sync_alert(
    ctx: &ActionContext<'_>,
    db: &Database,
    id: &str,
    acknowledged: bool,
    reader: &str,
) -> Result<()> {
    let subject = [Query::equal("subjectType", ["alerts"]), Query::equal("subjectId", [id])];
    let (from, to) = if acknowledged { ("firing", "acknowledged") } else { ("acknowledged", "firing") };
    let mut queries = subject.to_vec();
    queries.push(Query::equal("status", [from]));
    let mut changes = Document::default();
    changes.put("status", to.into());
    let updated = update(db, changes, queries).await?;
    events::broadcast(ctx, &updated).await;

    if acknowledged && !reader.is_empty() {
        let mut queries = subject.to_vec();
        queries.extend([
            Query::equal("status", ["acknowledged"]),
            Query::equal("channel", ["console"]),
            Query::equal("resourceType", ["users"]),
            Query::equal("resourceId", [reader]),
            Query::equal("read", [false]),
        ]);
        let mut changes = Document::default();
        changes.put("read", true.into());
        let read = update(db, changes, queries).await?;
        events::updated(ctx, &read).await;
    }
    Ok(())
}

pub(super) async fn update(db: &Database, changes: Document, queries: Vec<Query>) -> Result<Vec<Notification>> {
    let mut updated = Vec::new();
    let mut collect = |(row, _): (Document, Option<Document>)| {
        updated.push(Notification::from(&row));
        Ok(())
    };
    db.authorization()
        .skip(db.update_documents("notifications", changes, queries, BATCH_SIZE, Some(&mut collect)))
        .await?;
    Ok(updated)
}
