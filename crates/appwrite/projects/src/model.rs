//! Public project responses.
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::project::ONBOARDING;
use appwrite_core::response::dt;
use serde::Serialize;
use serde_json::Value;
use std::borrow::Cow;
use utopia_database::value::to_text;
use utopia_database::{Document, Value as Attribute};

#[derive(Serialize)]
pub(crate) struct StageList<'a> {
    stages: Vec<Stage<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stage<'a> {
    id: &'static str,
    sdk: &'static str,
    status: &'a str,
    at: Cow<'a, str>,
    actor_type: &'a str,
}

impl<'a> StageList<'a> {
    pub(crate) fn new(onboarding: Option<&'a Value>) -> Self {
        let stages = ONBOARDING
            .iter()
            .map(|&method| {
                let row = onboarding.and_then(|map| map.get(method));
                let field = |key: &str| row.and_then(|entry| entry.get(key)).and_then(Value::as_str);
                let at = field("at").unwrap_or_default();
                // PHP formats stored timestamps but leaves empty and ISO values alone.
                let at = if at.as_bytes().get(10) == Some(&b' ') {
                    Cow::Owned(utopia_database::datetime::format_tz(Some(at)).unwrap_or_default())
                } else {
                    Cow::Borrowed(at)
                };
                Stage {
                    id: method,
                    sdk: method,
                    status: field("status").unwrap_or("pending"),
                    at,
                    actor_type: field("actorType").unwrap_or_default(),
                }
            })
            .collect();
        Self { stages }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Schedule {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    resource_type: String,
    resource_id: String,
    resource_updated_at: String,
    project_id: String,
    schedule: String,
    interval: Option<i64>,
    data: Value,
    active: bool,
    region: String,
}

impl Schedule {
    pub(crate) fn belongs_to(row: &Document, project: &Document) -> bool {
        if row.string("projectId").as_deref() != Some(project.id()) {
            return false;
        }
        // Older schedules predate the internal project identifier.
        match row.get("projectInternalId") {
            None | Some(Attribute::Null) => true,
            Some(Attribute::Str(id)) if id.as_bytes().is_empty() => true,
            Some(id) => to_text(id) == project.sequence_text(),
        }
    }
}

impl From<&Document> for Schedule {
    fn from(row: &Document) -> Self {
        let data = match row.json("data") {
            None => Value::Object(Default::default()),
            Some(Value::Array(items)) if items.is_empty() => Value::Object(Default::default()),
            Some(value) => value,
        };
        Self {
            id: row.id().to_owned(),
            created_at: dt(&row.datetime("$createdAt")),
            updated_at: dt(&row.datetime("$updatedAt")),
            resource_type: row.string_or_empty("resourceType"),
            resource_id: row.string_or_empty("resourceId"),
            resource_updated_at: dt(&row.datetime("resourceUpdatedAt")),
            project_id: row.string_or_empty("projectId"),
            schedule: row.string_or_empty("schedule"),
            interval: row.json("interval").and_then(|v| v.as_i64()),
            data,
            active: row.boolean("active").unwrap_or_default(),
            region: row.string_or_empty("region"),
        }
    }
}
