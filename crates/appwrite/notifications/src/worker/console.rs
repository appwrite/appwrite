use appwrite_core::Result;
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::list_cache::md5;
use appwrite_core::database::{Project, unique_id};
use appwrite_core::platform::State;
use serde_json::Value as Json;
use utopia_database::value::list;
use utopia_database::{Database, Document, Kind, Query, Value};

use crate::acknowledgements;
use crate::model::Notification;

use super::{Message, Recipient, ledger};

pub async fn deliver(
    state: &State,
    database: &Database,
    project: &Project,
    message: &Message<'_>,
    recipient: &Recipient,
) -> Result<()> {
    recipient.validate_console()?;
    let push = &message.payload["push"]["data"];
    let data = if push["type"] == "alert" { push } else { &Json::Null };
    let subject = data["alertId"].as_str().unwrap_or_default();
    let status = data["status"].as_str().unwrap_or_default();
    let parent_team = (recipient.parent_resource_type == "teams").then_some(recipient.parent_resource_id.as_str());
    let team = data["organizationId"].as_str().filter(|id| !id.is_empty()).or(parent_team);
    let internal_team =
        parent_team.filter(|parent| Some(*parent) == team).map(|_| recipient.parent_resource_internal_id.as_str());
    let key = ledger::recipient_key(recipient);
    let hash = if message.id.is_some() { ledger::recipient_hash(recipient) } else { md5(&key)[..16].to_owned() };
    let id = if !subject.is_empty() {
        md5(&format!("alerts:{subject}:{key}"))
    } else if let Some(message_id) = &message.id {
        ledger::id(message_id, recipient)
    } else {
        unique_id()
    };
    let kind = message.payload["type"]
        .as_str()
        .filter(|kind| !kind.is_empty())
        .or_else(|| data["severity"].as_str().filter(|kind| !kind.is_empty()))
        .unwrap_or("info");
    let mut row = Document::default();
    row.put("$id", id.as_str().into())
        .put(
            "$permissions",
            list(ledger::permissions(recipient, project).iter().map(|permission| permission.as_str().into())),
        )
        .put("messageId", message.id.as_deref().map(Value::from).unwrap_or(Value::Null))
        .put("recipientHash", hash.as_str().into())
        .put("type", kind.into())
        .put("teamId", team.map(Value::from).unwrap_or(Value::Null))
        .put("teamInternalId", internal_team.map(Value::from).unwrap_or(Value::Null))
        .put("subjectType", if subject.is_empty() { "".into() } else { "alerts".into() })
        .put("subjectId", subject.into())
        .put("status", status.into());
    ledger::fields(&mut row, message, recipient, project);

    match database.authorization().skip(database.create_document(ledger::COLLECTION, row.clone())).await {
        Ok(created) => broadcast(state, "create", &Notification::from(&created)).await,
        Err(error) if error.is_a(Kind::Duplicate) => {
            if !subject.is_empty() {
                advance(state, database, &id, &row).await?;
            }
        }
        Err(error) => return Err(error.into()),
    }

    if status == "firing" {
        let alert =
            database.authorization().skip(database.get_document("monitorAlerts", subject, Vec::new(), false)).await?;
        if alert.get("acknowledgedAt").is_some_and(|value| *value != Value::Null) {
            let reader = alert.string_or_empty("acknowledgedBy");
            acknowledge(state, database, subject, (reader == recipient.resource_id).then_some(reader.as_str())).await?;
        }
    }
    Ok(())
}

async fn advance(state: &State, database: &Database, id: &str, row: &Document) -> Result<()> {
    let current =
        database.authorization().skip(database.get_document(ledger::COLLECTION, id, Vec::new(), false)).await?;
    if current.is_empty() || current.get("messageId").unwrap_or(&Value::Null) == row.get_or("messageId", &Value::Null) {
        return Ok(());
    }
    let progress = ["firing", "acknowledged", "resolved"];
    let from = progress.iter().position(|value| *value == current.string_or_empty("status"));
    let to = progress.iter().position(|value| *value == row.string_or_empty("status"));
    if matches!((from, to), (Some(from), Some(to)) if to < from) {
        return Ok(());
    }

    let mut changes = Document::default();
    for field in ["messageId", "type", "teamId", "teamInternalId", "title", "body", "status"] {
        changes.put(field, row.get_or(field, &Value::Null).clone());
    }
    changes.put("read", false.into());
    let updated = database.authorization().skip(database.update_document(ledger::COLLECTION, id, changes)).await?;
    broadcast(state, "update", &Notification::from(&updated)).await;
    Ok(())
}

async fn acknowledge(state: &State, database: &Database, subject: &str, reader: Option<&str>) -> Result<()> {
    let scope = [Query::equal("subjectType", ["alerts"]), Query::equal("subjectId", [subject])];
    let mut queries = scope.to_vec();
    queries.push(Query::equal("status", ["firing"]));
    let mut changes = Document::default();
    changes.put("status", "acknowledged".into());
    for row in acknowledgements::update(database, changes, queries).await? {
        broadcast(state, "update", &row).await;
    }

    let Some(reader) = reader.filter(|id| !id.is_empty()) else { return Ok(()) };
    let mut queries = scope.to_vec();
    queries.extend([
        Query::equal("status", ["acknowledged"]),
        Query::equal("channel", ["console"]),
        Query::equal("resourceType", ["users"]),
        Query::equal("resourceId", [reader]),
        Query::equal("read", [false]),
    ]);
    let mut changes = Document::default();
    changes.put("read", true.into());
    for row in acknowledgements::update(database, changes, queries).await? {
        broadcast(state, "update", &row).await;
    }
    Ok(())
}

async fn broadcast(state: &State, action: &str, notification: &Notification) {
    if !notification.is_owned() {
        return;
    }
    let pattern = format!("users.[userId].notifications.[notificationId].{action}");
    let params = [
        ("userId".to_owned(), notification.resource_id.clone()),
        ("notificationId".to_owned(), notification.id.clone()),
    ];
    state.console_event(&pattern, &params, &notification.resource_id, notification).await;
}
