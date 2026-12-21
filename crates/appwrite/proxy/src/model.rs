//! Public fields of Rule, RuleRecord and RuleRecordRegion. Internal project,
//! deployment and certificate identifiers stay on the platform documents.
use appwrite_core::Result;
use appwrite_core::database::documents::Attributes;
use appwrite_core::response::Render;
use serde::Serialize;
use utopia_database::{Database, Document, Value};

/// Keep the stored document until ownership has been checked and the certificate loaded.
pub(crate) struct RuleRow(pub Document);

impl From<&Document> for RuleRow {
    fn from(row: &Document) -> Self {
        Self(row.clone())
    }
}

#[derive(Serialize)]
pub(crate) struct RuleList {
    pub rules: Vec<RenderedRule>,
    pub total: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Rule {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    domain: String,
    #[serde(rename = "type")]
    kind: String,
    trigger: String,
    redirect_url: String,
    redirect_status_code: i64,
    deployment_id: String,
    deployment_resource_type: Option<String>,
    deployment_resource_id: String,
    deployment_vcs_provider_branch: String,
    status: String,
    logs: String,
    renew_at: String,
    expire_at: String,
    certificate_status: String,
    records: Option<Vec<Record>>,
}

#[derive(Serialize)]
#[serde(untagged)]
pub(crate) enum RenderedRule {
    Current(Rule),
    Legacy(LegacyRule),
}

/// V19::parseProxyRule keeps the remaining fields in order and appends the two resource fields.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LegacyRule {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    domain: String,
    redirect_url: String,
    status: String,
    logs: String,
    renew_at: String,
    expire_at: String,
    certificate_status: String,
    records: Option<Vec<Record>>,
    resource_type: String,
    resource_id: String,
}

#[derive(Serialize)]
struct Record {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    #[serde(rename = "type")]
    kind: String,
    name: String,
    expected: String,
    current: Vec<String>,
    regions: Vec<Region>,
    status: String,
    message: String,
    required: bool,
}

#[derive(Serialize)]
struct Region {
    id: String,
    name: String,
    status: String,
    current: Vec<String>,
}

fn date(row: &Document, key: &str) -> String {
    let value = row.string_or_empty(key);
    if value.as_bytes().get(10) == Some(&b' ') {
        return utopia_database::datetime::format_tz(Some(&value)).unwrap_or(value);
    }
    value
}

impl From<Document> for Region {
    fn from(row: Document) -> Self {
        Self {
            id: row.string_or_empty("id"),
            name: row.string_or_empty("name"),
            status: row.string_or_empty("status"),
            current: row.strings("current"),
        }
    }
}

impl Record {
    fn read(row: Document) -> Result<Self> {
        Ok(Self {
            id: row.id().to_owned(),
            created_at: date(&row, "$createdAt"),
            updated_at: date(&row, "$updatedAt"),
            kind: row.string_or_empty("type"),
            name: row.string_or_empty("name"),
            expected: row.string_or_empty("expected"),
            current: row.strings("current"),
            regions: row.documents("regions")?.into_iter().map(Region::from).collect(),
            status: row.string_or_empty("status"),
            message: row.string_or_empty("message"),
            required: row.boolean("required").unwrap_or(false),
        })
    }
}

pub(crate) fn belongs_to_project(row: &Document, project: &str) -> bool {
    !row.is_empty() && !project.is_empty() && row.string("projectInternalId").as_deref() == Some(project)
}

impl Rule {
    pub(crate) fn render(self, render: Render) -> RenderedRule {
        if !render.before(1, 7, 0) {
            return RenderedRule::Current(self);
        }
        RenderedRule::Legacy(LegacyRule {
            id: self.id,
            created_at: self.created_at,
            updated_at: self.updated_at,
            domain: self.domain,
            redirect_url: self.redirect_url,
            status: self.status,
            logs: self.logs,
            renew_at: self.renew_at,
            expire_at: self.expire_at,
            certificate_status: self.certificate_status,
            records: self.records,
            resource_type: self.deployment_resource_type.unwrap_or_default(),
            resource_id: self.deployment_resource_id,
        })
    }

    /// Called only after checking the project that owns the rule.
    pub(crate) async fn with_certificate(db: &Database, row: &Document) -> Result<Self> {
        let certificate_id = row.string_or_empty("certificateId");
        let certificate = if certificate_id.is_empty() {
            Document::default()
        } else {
            db.authorization().skip(db.get_document("certificates", &certificate_id, Vec::new(), false)).await?
        };
        Self::read(row, &certificate)
    }

    fn read(row: &Document, certificate: &Document) -> Result<Self> {
        let status = match row.string("status") {
            Some(value) if value != "created" => value,
            _ => "unverified".to_owned(),
        };
        // PHP empty() also treats the string "0" as empty.
        let logs = certificate
            .string("logs")
            .filter(|s| !s.is_empty() && s != "0")
            .unwrap_or_else(|| row.string_or_empty("logs"));
        let records = if row.is_set("records") {
            Some(row.documents("records")?.into_iter().map(Record::read).collect::<Result<Vec<_>>>()?)
        } else {
            None
        };
        Ok(Self {
            id: row.id().to_owned(),
            created_at: date(row, "$createdAt"),
            updated_at: date(row, "$updatedAt"),
            domain: row.string_or_empty("domain"),
            kind: row.string_or_empty("type"),
            trigger: row.string_or_empty("trigger"),
            redirect_url: row.string_or_empty("redirectUrl"),
            redirect_status_code: match row.get("redirectStatusCode") {
                Some(Value::Int(code)) => *code,
                _ => 301,
            },
            deployment_id: row.string_or_empty("deploymentId"),
            deployment_resource_type: row.string("deploymentResourceType").filter(|s| !s.is_empty()),
            deployment_resource_id: row.string_or_empty("deploymentResourceId"),
            deployment_vcs_provider_branch: row.string_or_empty("deploymentVcsProviderBranch"),
            status,
            logs,
            renew_at: date(certificate, "renewDate"),
            expire_at: date(certificate, "expireDate"),
            certificate_status: certificate.string_or_empty("status"),
            records,
        })
    }
}
