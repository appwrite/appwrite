use appwrite_core::database::documents::Attributes;
use serde::Serialize;
use serde_json::{Map, Value};
use utopia_database::Document;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    app_id: String,
    #[serde(rename = "type")]
    kind: String,
    title: String,
    summary: String,
    target_type: String,
    target: String,
    categories: Vec<String>,
    pub insights: Vec<Insight>,
    analyzed_at: Option<String>,
    #[serde(skip)]
    pub sequence: String,
    #[serde(skip)]
    project: String,
}

impl Report {
    pub fn belongs_to(&self, project: &str) -> bool {
        self.project == project
    }
}

impl From<&Document> for Report {
    fn from(document: &Document) -> Self {
        Self {
            id: document.id().to_owned(),
            created_at: date(document, "$createdAt").unwrap_or_default(),
            updated_at: date(document, "$updatedAt").unwrap_or_default(),
            app_id: document.string_or_empty("appId"),
            kind: document.string_or_empty("type"),
            title: document.string_or_empty("title"),
            summary: document.string_or_empty("summary"),
            target_type: document.string_or_empty("targetType"),
            target: document.string_or_empty("target"),
            categories: document.strings("categories"),
            insights: Vec::new(),
            analyzed_at: date(document, "analyzedAt"),
            sequence: document.sequence_text(),
            project: document.string_or_empty("projectInternalId"),
        }
    }
}

#[derive(Serialize)]
pub struct ReportList {
    pub total: i64,
    pub reports: Vec<Report>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Insight {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    report_id: String,
    #[serde(rename = "type")]
    kind: String,
    severity: String,
    status: String,
    resource_type: String,
    resource_id: String,
    parent_resource_type: String,
    parent_resource_id: String,
    title: String,
    summary: String,
    ctas: Vec<Cta>,
    analyzed_at: Option<String>,
    dismissed_at: Option<String>,
    dismissed_by: Option<String>,
    #[serde(skip)]
    pub report: String,
    #[serde(skip)]
    project: String,
}

impl Insight {
    pub fn belongs_to(&self, project: &str, report: &Report) -> bool {
        self.project == project && self.report == report.sequence
    }
}

impl From<&Document> for Insight {
    fn from(document: &Document) -> Self {
        let ctas = match document.json("ctas") {
            Some(Value::Array(ctas)) => {
                ctas.iter().filter(|cta| cta.is_object() || cta.is_array()).map(Cta::from).collect()
            }
            _ => Vec::new(),
        };
        Self {
            id: document.id().to_owned(),
            created_at: date(document, "$createdAt").unwrap_or_default(),
            updated_at: date(document, "$updatedAt").unwrap_or_default(),
            report_id: document.string_or_empty("reportId"),
            kind: document.string_or_empty("type"),
            severity: document.string("severity").unwrap_or_else(|| "info".to_owned()),
            status: document.string("status").unwrap_or_else(|| "active".to_owned()),
            resource_type: document.string_or_empty("resourceType"),
            resource_id: document.string_or_empty("resourceId"),
            parent_resource_type: document.string_or_empty("parentResourceType"),
            parent_resource_id: document.string_or_empty("parentResourceId"),
            title: document.string_or_empty("title"),
            summary: document.string_or_empty("summary"),
            ctas,
            analyzed_at: date(document, "analyzedAt"),
            dismissed_at: date(document, "dismissedAt"),
            dismissed_by: document.string("dismissedBy"),
            report: document.string_or_empty("reportInternalId"),
            project: document.string_or_empty("projectInternalId"),
        }
    }
}

#[derive(Serialize)]
pub struct InsightList {
    pub total: i64,
    pub insights: Vec<Insight>,
}

/// A call to action, stored as JSON on its insight.
#[derive(Serialize)]
struct Cta {
    label: String,
    service: String,
    method: String,
    params: Value,
}

impl From<&Value> for Cta {
    fn from(cta: &Value) -> Self {
        let text = |key: &str| cta.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
        Self {
            label: text("label"),
            service: text("service"),
            method: text("method"),
            params: match cta.get("params") {
                None | Some(Value::Null) => Value::Object(Map::new()),
                Some(params) => params.clone(),
            },
        }
    }
}

fn date(document: &Document, key: &str) -> Option<String> {
    document.datetime(key).map(|at| at.format_tz())
}
