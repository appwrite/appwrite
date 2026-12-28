use appwrite_core::database::documents::Attributes;
use serde::Serialize;
use utopia_database::Document;

const CONSOLE: &str = "console";
const USERS: &str = "users";
const ALERTS: &str = "alerts";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notification {
    #[serde(rename = "$id")]
    pub id: String,
    #[serde(rename = "$createdAt")]
    created_at: Option<String>,
    #[serde(rename = "$updatedAt")]
    updated_at: Option<String>,
    message_id: Option<String>,
    #[serde(rename = "type")]
    kind: String,
    channel: String,
    resource_type: String,
    pub resource_id: String,
    parent_resource_type: String,
    parent_resource_id: String,
    project_id: Option<String>,
    team_id: String,
    subject_type: String,
    pub subject_id: String,
    status: String,
    title: String,
    body: String,
    read: Option<bool>,
    first_seen: Option<String>,
    last_seen: Option<String>,
}

impl Notification {
    /// A team's notifications have no single owner.
    pub fn is_owned(&self) -> bool {
        self.channel == CONSOLE && self.resource_type == USERS && !self.resource_id.is_empty()
    }

    pub fn is_read_alert(&self) -> bool {
        self.read == Some(true) && self.subject_type == ALERTS && !self.subject_id.is_empty()
    }
}

impl From<&Document> for Notification {
    fn from(document: &Document) -> Self {
        let date = |key| document.datetime(key).map(|at| at.format_tz());
        Self {
            id: document.id().to_owned(),
            created_at: date("$createdAt"),
            updated_at: date("$updatedAt"),
            message_id: document.string("messageId"),
            kind: document.string("type").unwrap_or_else(|| "info".to_owned()),
            channel: document.string_or_empty("channel"),
            resource_type: document.string_or_empty("resourceType"),
            resource_id: document.string_or_empty("resourceId"),
            parent_resource_type: document.string_or_empty("parentResourceType"),
            parent_resource_id: document.string_or_empty("parentResourceId"),
            project_id: document.string("projectId"),
            team_id: document.string_or_empty("teamId"),
            subject_type: document.string_or_empty("subjectType"),
            subject_id: document.string_or_empty("subjectId"),
            status: document.string_or_empty("status"),
            title: document.string_or_empty("title"),
            body: document.string_or_empty("body"),
            read: document.boolean("read"),
            first_seen: date("firstSeen"),
            last_seen: date("lastSeen"),
        }
    }
}

#[derive(Serialize)]
pub struct NotificationList {
    pub total: i64,
    pub notifications: Vec<Notification>,
}
