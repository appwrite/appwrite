use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ModelExtension;
use appwrite_core::response::Render;
use appwrite_core::{Error, Result};
use serde::Serialize;
use serde_json::{Value as Json, json};
use utopia_database::{Document, Value};

#[derive(Serialize)]
#[serde(untagged)]
pub enum Answer<T> {
    Default(T),
    Extended(serde_json::Map<String, Json>),
}

impl<T: Serialize> Answer<T> {
    fn new(model: T, row: &Document, extension: Option<&ModelExtension>) -> Result<Self> {
        let Some(extend) = extension else {
            return Ok(Self::Default(model));
        };
        let Json::Object(mut answer) =
            serde_json::to_value(model).map_err(|error| Error::internal(error.to_string()))?
        else {
            return Err(Error::internal("Expected a model object"));
        };
        extend(row, &mut answer);
        Ok(Self::Extended(answer))
    }
}

/// The first keys of `types`, `resources` and `metrics` in `app/config/alerts.json`, which the
/// models default to.
const TYPE: &str = "usage";
const RESOURCE_TYPE: &str = "project";
const METRIC: &str = "network.requests";

const CRITICAL: &str = "critical";

fn date(document: &Document, key: &str) -> Option<String> {
    document.datetime(key).map(|at| at.format_tz())
}

fn text(document: &Document, key: &str, default: &str) -> String {
    document.string(key).unwrap_or_else(|| default.to_owned())
}

fn integer(document: &Document, key: &str, default: i64) -> i64 {
    match document.get(key) {
        Some(Value::Int(number)) => *number,
        _ => default,
    }
}

fn float(document: &Document, key: &str) -> Option<f64> {
    match document.get(key) {
        Some(Value::Float(number)) => Some(*number),
        Some(Value::Int(number)) => Some(*number as f64),
        _ => None,
    }
}

/// Response formats before 2.8.0 read a `critical` flag where `severity` is now.
fn critical(render: Render, severity: &str) -> Option<bool> {
    render.before(2, 8, 0).then(|| severity == CRITICAL)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    monitor_id: String,
    project_id: String,
    name: String,
    status: String,
    resolved_at: Option<String>,
    acknowledged_at: Option<String>,
    acknowledged_by: String,
    acknowledged_by_name: String,
    escalation_id: String,
    escalation_step: i64,
    escalation_round: i64,
    escalates_at: Option<String>,
    rules: Vec<String>,
    severity: String,
    metric: String,
    comparator: String,
    threshold: f64,
    value: f64,
    peak: f64,
    #[serde(rename = "type")]
    kind: String,
    resource_type: String,
    resource_id: String,
    notifications: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    critical: Option<bool>,
}

impl Alert {
    pub fn answer(row: &Document, render: Render, extension: Option<&ModelExtension>) -> Result<Answer<Self>> {
        let mut model = Self::from(row);
        model.critical = critical(render, &model.severity);
        Answer::new(model, row, extension)
    }
}

impl From<&Document> for Alert {
    fn from(document: &Document) -> Self {
        Self {
            id: document.id().to_owned(),
            created_at: date(document, "$createdAt").unwrap_or_default(),
            updated_at: date(document, "$updatedAt").unwrap_or_default(),
            monitor_id: document.string_or_empty("monitorId"),
            project_id: document.string_or_empty("projectId"),
            name: document.string_or_empty("name"),
            status: text(document, "status", "firing"),
            resolved_at: date(document, "resolvedAt"),
            acknowledged_at: date(document, "acknowledgedAt"),
            acknowledged_by: document.string_or_empty("acknowledgedBy"),
            acknowledged_by_name: document.string_or_empty("acknowledgedByName"),
            escalation_id: document.string_or_empty("escalationId"),
            escalation_step: integer(document, "escalationStep", 0),
            escalation_round: integer(document, "escalationRound", 0),
            escalates_at: date(document, "escalatesAt"),
            rules: document.strings("rules"),
            severity: text(document, "severity", "warning"),
            metric: text(document, "metric", METRIC),
            comparator: text(document, "comparator", "greaterThan"),
            threshold: float(document, "threshold").unwrap_or_default(),
            value: float(document, "value").unwrap_or_default(),
            peak: float(document, "peak").unwrap_or_default(),
            kind: text(document, "type", TYPE),
            resource_type: text(document, "resourceType", RESOURCE_TYPE),
            resource_id: document.string_or_empty("resourceId"),
            notifications: integer(document, "notifications", 0),
            critical: None,
        }
    }
}

#[derive(Serialize)]
pub struct AlertList {
    pub total: i64,
    pub alerts: Vec<Answer<Alert>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Monitor {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    name: String,
    project_id: String,
    rules: Vec<String>,
    #[serde(rename = "type")]
    kind: String,
    resource_type: String,
    resource_id: String,
    window: i64,
    cooldown: i64,
    enabled: bool,
    notify: Vec<String>,
    escalation_id: String,
    severity: String,
    status: String,
    value: Option<f64>,
    evaluated_at: Option<String>,
    alert_id: String,
    triggered_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    critical: Option<bool>,
}

impl Monitor {
    pub fn answer(row: &Document, render: Render, extension: Option<&ModelExtension>) -> Result<Answer<Self>> {
        let mut model = Self::from(row);
        model.critical = critical(render, &model.severity);
        Answer::new(model, row, extension)
    }
}

impl From<&Document> for Monitor {
    fn from(document: &Document) -> Self {
        Self {
            id: chosen_id(document, "monitorId"),
            created_at: date(document, "$createdAt").unwrap_or_default(),
            updated_at: date(document, "$updatedAt").unwrap_or_default(),
            name: document.string_or_empty("name"),
            project_id: document.string_or_empty("projectId"),
            rules: document.strings("rules"),
            kind: text(document, "type", TYPE),
            resource_type: text(document, "resourceType", RESOURCE_TYPE),
            resource_id: document.string_or_empty("resourceId"),
            window: integer(document, "window", 3600),
            cooldown: integer(document, "cooldown", 3600),
            enabled: document.boolean("enabled").unwrap_or(true),
            notify: match document.get("notify") {
                Some(Value::Array(_)) => document.strings("notify"),
                _ => vec!["owner".to_owned()],
            },
            escalation_id: document.string_or_empty("escalationId"),
            severity: text(document, "severity", "warning"),
            status: text(document, "status", "ok"),
            value: float(document, "value"),
            evaluated_at: date(document, "evaluatedAt"),
            alert_id: document.string_or_empty("alertId"),
            triggered_at: date(document, "triggeredAt"),
            critical: None,
        }
    }
}

#[derive(Serialize)]
pub struct MonitorList {
    pub total: i64,
    pub monitors: Vec<Answer<Monitor>>,
}

/// The ID a monitor or an escalation was created with, not the scoped one it is stored under.
fn chosen_id(document: &Document, key: &str) -> String {
    document.string(key).filter(|id| !id.is_empty()).unwrap_or_else(|| document.id().to_owned())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EscalationStep {
    delay: Json,
    roles: Json,
    user_ids: Json,
}

impl From<&Json> for EscalationStep {
    fn from(step: &Json) -> Self {
        let field = |key: &str, default: Json| match step.get(key) {
            None | Some(Json::Null) => default,
            Some(value) => value.clone(),
        };
        Self {
            delay: field("delay", json!(0)),
            roles: field("roles", json!([])),
            user_ids: field("userIds", json!([])),
        }
    }
}

#[derive(Serialize)]
pub struct Escalation {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    name: String,
    steps: Vec<EscalationStep>,
    repeat: i64,
}

impl From<&Document> for Escalation {
    fn from(document: &Document) -> Self {
        let steps = match document.json("steps") {
            Some(Json::Array(steps)) => steps.iter().map(EscalationStep::from).collect(),
            _ => Vec::new(),
        };
        Self {
            id: chosen_id(document, "escalationId"),
            created_at: date(document, "$createdAt").unwrap_or_default(),
            updated_at: date(document, "$updatedAt").unwrap_or_default(),
            name: document.string_or_empty("name"),
            steps,
            repeat: integer(document, "repeat", 0),
        }
    }
}

#[derive(Serialize)]
pub struct EscalationList {
    pub total: i64,
    pub escalations: Vec<Escalation>,
}
