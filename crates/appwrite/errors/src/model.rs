//! Response models of the Errors routes.

use appwrite_core::database::documents::Attributes;
use appwrite_core::response::dt;
use serde::Serialize;
use serde_json::{Map, Value as Json};
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Value};

pub const ISSUES: &str = "errorIssues";
pub const RELEASES: &str = "errorReleases";
pub const ARTIFACTS: &str = "errorArtifacts";

fn integer(document: &Document, key: &str) -> Option<i64> {
    match document.get(key) {
        Some(Value::Int(number)) => Some(*number),
        _ => None,
    }
}

fn date(document: &Document, key: &str) -> Option<String> {
    document.datetime(key).map(|at| at.format_tz())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    title: String,
    culprit: String,
    level: String,
    platform: String,
    pub status: String,
    substatus: String,
    fingerprint: String,
    resolved_at: Option<String>,
    resolved_in_release: String,
    assignee_id: String,
    notes: String,
    ignore_until: Option<String>,
    ignore_count: Option<i64>,
    resource_type: String,
    resource_id: String,
    pub count: i64,
    user_count: i64,
    first_seen: String,
    last_seen: String,
    first_release: String,
    last_release: String,
    environments: Vec<String>,
}

impl From<&Document> for Issue {
    fn from(document: &Document) -> Self {
        Self {
            id: document.id().to_owned(),
            created_at: dt(&document.datetime("$createdAt")),
            updated_at: dt(&document.datetime("$updatedAt")),
            title: document.string_or_empty("title"),
            culprit: document.string_or_empty("culprit"),
            level: document.string("level").unwrap_or_else(|| "error".to_owned()),
            platform: document.string_or_empty("platform"),
            status: document.string("status").unwrap_or_else(|| crate::issue::UNRESOLVED.to_owned()),
            substatus: document.string("substatus").unwrap_or_else(|| "new".to_owned()),
            fingerprint: document.string_or_empty("fingerprint"),
            resolved_at: date(document, "resolvedAt"),
            resolved_in_release: document.string_or_empty("resolvedInRelease"),
            assignee_id: document.string_or_empty("assigneeId"),
            notes: document.string_or_empty("notes"),
            ignore_until: date(document, "ignoreUntil"),
            ignore_count: integer(document, "ignoreCount"),
            resource_type: document.string_or_empty("resourceType"),
            resource_id: document.string_or_empty("resourceId"),
            count: integer(document, "count").unwrap_or(0),
            user_count: integer(document, "userCount").unwrap_or(0),
            first_seen: dt(&document.datetime("firstSeen")),
            last_seen: dt(&document.datetime("lastSeen")),
            first_release: document.string_or_empty("firstRelease"),
            last_release: document.string_or_empty("lastRelease"),
            environments: document.strings("environments"),
        }
    }
}

#[derive(Serialize)]
pub struct IssueList {
    pub total: i64,
    pub issues: Vec<Issue>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    version: String,
    environment: String,
    deployment_id: String,
    commit: String,
    url: String,
    date_released: Option<String>,
    ordinal: i64,
    status: String,
    notes: String,
}

impl From<&Document> for Release {
    fn from(document: &Document) -> Self {
        Self {
            id: document.id().to_owned(),
            created_at: dt(&document.datetime("$createdAt")),
            updated_at: dt(&document.datetime("$updatedAt")),
            version: document.string_or_empty("version"),
            environment: document.string_or_empty("environment"),
            deployment_id: document.string_or_empty("deploymentId"),
            commit: document.string_or_empty("commit"),
            url: document.string_or_empty("url"),
            date_released: date(document, "dateReleased"),
            ordinal: integer(document, "ordinal").unwrap_or(0),
            status: document.string("status").unwrap_or_else(|| "active".to_owned()),
            notes: document.string_or_empty("notes"),
        }
    }
}

#[derive(Serialize)]
pub struct ReleaseList {
    pub total: i64,
    pub releases: Vec<Release>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    pub release_id: String,
    #[serde(rename = "type")]
    kind: String,
    name: String,
    debug_id: String,
    size: i64,
    checksum: String,
}

impl From<&Document> for Artifact {
    fn from(document: &Document) -> Self {
        Self {
            id: document.id().to_owned(),
            created_at: dt(&document.datetime("$createdAt")),
            updated_at: dt(&document.datetime("$updatedAt")),
            release_id: document.string_or_empty("releaseId"),
            kind: document.string_or_empty("type"),
            name: document.string_or_empty("name"),
            debug_id: document.string_or_empty("debugId"),
            size: integer(document, "size").unwrap_or(0),
            checksum: document.string_or_empty("checksum"),
        }
    }
}

#[derive(Serialize)]
pub struct ArtifactList {
    pub total: i64,
    pub artifacts: Vec<Artifact>,
}

/// An event as `errors_events` keeps it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    #[serde(rename = "$id")]
    id: String,
    issue_id: String,
    time: String,
    level: String,
    #[serde(rename = "type")]
    kind: String,
    message: String,
    culprit: String,
    transaction: String,
    handled: bool,
    mechanism: String,
    platform: String,
    sdk: String,
    sdk_version: String,
    environment: String,
    release: String,
    deployment_id: String,
    resource_type: String,
    resource_id: String,
    execution_id: String,
    user_id: String,
    user_email: String,
    ip: String,
    country: String,
    os: String,
    os_version: String,
    browser: String,
    browser_version: String,
    device: String,
    app_version: String,
    tags: Json,
    exception: Json,
    breadcrumbs: Json,
    request: Json,
    contexts: Json,
    extra: Json,
}

/// A ClickHouse `String` column; numbers and dates come as text too.
pub fn column(row: &Json, key: &str) -> String {
    match row.get(key) {
        Some(Json::String(text)) => text.clone(),
        Some(Json::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

/// A ClickHouse integer, which `FORMAT JSON` quotes from 64 bits up.
pub fn number(row: &Json, key: &str) -> i64 {
    match row.get(key) {
        Some(Json::Number(number)) => number.as_i64().unwrap_or(0),
        Some(Json::String(text)) => text.parse().unwrap_or(0),
        _ => 0,
    }
}

/// A ClickHouse `DateTime64` (UTC) in the API's format.
pub fn time(row: &Json, key: &str) -> String {
    dt(&Timestamp::parse(&column(row, key)))
}

/// A JSON blob column, `empty` when it is blank or not JSON.
fn blob(row: &Json, key: &str, empty: Json) -> Json {
    serde_json::from_str(&column(row, key)).ok().filter(|value: &Json| !value.is_null()).unwrap_or(empty)
}

impl From<&Json> for Event {
    fn from(row: &Json) -> Self {
        let object = || Json::Object(Map::new());
        Self {
            id: column(row, "eventId"),
            issue_id: column(row, "issueId"),
            time: time(row, "timestamp"),
            level: column(row, "level"),
            kind: column(row, "type"),
            message: column(row, "value"),
            culprit: column(row, "culprit"),
            transaction: column(row, "transaction"),
            handled: number(row, "handled") != 0,
            mechanism: column(row, "mechanism"),
            platform: column(row, "platform"),
            sdk: column(row, "sdk"),
            sdk_version: column(row, "sdkVersion"),
            environment: column(row, "environment"),
            release: column(row, "release"),
            deployment_id: column(row, "deploymentId"),
            resource_type: column(row, "resourceType"),
            resource_id: column(row, "resourceId"),
            execution_id: column(row, "executionId"),
            user_id: column(row, "userId"),
            user_email: column(row, "userEmail"),
            ip: column(row, "ip"),
            country: column(row, "country"),
            os: column(row, "os"),
            os_version: column(row, "osVersion"),
            browser: column(row, "browser"),
            browser_version: column(row, "browserVersion"),
            device: column(row, "device"),
            app_version: column(row, "appVersion"),
            tags: row.get("tags").filter(|tags| tags.is_object()).cloned().unwrap_or_else(object),
            exception: blob(row, "exception", Json::Array(Vec::new())),
            breadcrumbs: blob(row, "breadcrumbs", Json::Array(Vec::new())),
            request: blob(row, "request", object()),
            contexts: blob(row, "contexts", object()),
            extra: blob(row, "extra", object()),
        }
    }
}

#[derive(Serialize)]
pub struct EventList {
    pub total: i64,
    pub events: Vec<Event>,
}

#[derive(Serialize)]
pub struct Tag {
    pub key: String,
    pub total: i64,
}

#[derive(Serialize)]
pub struct TagList {
    pub total: i64,
    pub tags: Vec<Tag>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagValue {
    pub value: String,
    pub count: i64,
    pub first_seen: String,
    pub last_seen: String,
}

#[derive(Serialize)]
pub struct TagValueList {
    pub total: i64,
    pub values: Vec<TagValue>,
}

#[derive(Serialize)]
pub struct Metric {
    pub value: i64,
    pub date: String,
}

#[derive(Serialize)]
pub struct Usage {
    pub total: i64,
    pub series: Vec<Metric>,
}
