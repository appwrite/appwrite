use appwrite_core::Result;
use appwrite_core::database::Project;
use appwrite_core::database::list_cache::md5;
use serde_json::Value as Json;
use utopia_database::{Database, Document, Kind, Permission, Role, Value};

use super::{Message, Recipient, project_sequence};

pub(super) const COLLECTION: &str = "notifications";

pub(super) fn permissions(recipient: &Recipient, project: &Project) -> Vec<String> {
    let owner = &recipient.resource_id;
    match recipient.resource_type.as_str() {
        "users" => {
            let user = Role::user(owner, "");
            vec![Permission::read(&user), Permission::update(&user), Permission::delete(&user)]
        }
        "teams" => {
            let team = Role::team(owner, "");
            let leader = Role::team(owner, "owner");
            let mut permissions =
                vec![Permission::read(&team), Permission::update(&leader), Permission::delete(&leader)];
            if !project.id.is_empty() {
                let owner = Role::team(owner, format!("project-{}-owner", project.id));
                permissions.extend([Permission::read(&owner), Permission::update(&owner), Permission::delete(&owner)]);
            }
            permissions
        }
        _ => Vec::new(),
    }
}

pub(super) fn recipient_key(recipient: &Recipient) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}:{}",
        recipient.address,
        recipient.resource_type,
        recipient.resource_id,
        recipient.resource_internal_id,
        recipient.parent_resource_type,
        recipient.parent_resource_id,
        recipient.parent_resource_internal_id
    )
}

pub(super) fn recipient_hash(recipient: &Recipient) -> String {
    md5(&format!("{}:{}", recipient.channel, recipient_key(recipient)))[..16].to_owned()
}

pub(super) fn id(message_id: &str, recipient: &Recipient) -> String {
    format!("{}_{}", &message_id[..19], recipient_hash(recipient))
}

pub(super) fn document(message: &Message<'_>, recipient: &Recipient, project: &Project) -> Document {
    let identity = message.id.as_deref().unwrap_or_default();
    let permissions = permissions(recipient, project);
    let permissions = if permissions.is_empty() {
        message.payload["permissions"].as_array().cloned().unwrap_or_default()
    } else {
        permissions.into_iter().map(Json::from).collect()
    };
    let kind = message.text("type");
    let mut row = Document::default();
    row.put("$id", id(identity, recipient).as_str().into())
        .put("$permissions", Value::from_json(&Json::Array(permissions)))
        .put("messageId", identity.into())
        .put("recipientHash", recipient_hash(recipient).as_str().into())
        .put("type", if kind.is_empty() { "info".into() } else { kind.as_str().into() })
        .put("read", false.into());
    fields(&mut row, message, recipient, project);
    row
}

pub(super) fn fields(row: &mut Document, message: &Message<'_>, recipient: &Recipient, project: &Project) {
    row.put("channel", recipient.channel.as_str().into())
        .put("projectId", project.id.as_str().into())
        .put("projectInternalId", project_sequence(project).into())
        .put("resourceType", recipient.resource_type.as_str().into())
        .put("resourceId", recipient.resource_id.as_str().into())
        .put("resourceInternalId", recipient.resource_internal_id.as_str().into())
        .put("parentResourceType", recipient.parent_resource_type.as_str().into())
        .put("parentResourceId", recipient.parent_resource_id.as_str().into())
        .put("parentResourceInternalId", recipient.parent_resource_internal_id.as_str().into())
        .put("title", message.title().as_str().into())
        .put("body", message.body().as_str().into());
}

pub(super) async fn exists(database: &Database, message_id: &str, recipient: &Recipient) -> Result<bool> {
    let row = database
        .authorization()
        .skip(database.get_document(COLLECTION, &id(message_id, recipient), Vec::new(), false))
        .await?;
    Ok(!row.is_empty())
}

/// Claims a delivery. Push writes before sending, while email and webhook
/// write after successful dispatch.
pub(super) async fn claim(database: &Database, row: Document) -> Result<bool> {
    match database.authorization().skip(database.create_document(COLLECTION, row)).await {
        Ok(_) => Ok(true),
        Err(error) if error.is_a(Kind::Duplicate) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

pub(super) async fn release(database: &Database, message_id: &str, recipient: &Recipient) -> Result<()> {
    database.authorization().skip(database.delete_document(COLLECTION, &id(message_id, recipient))).await?;
    Ok(())
}
