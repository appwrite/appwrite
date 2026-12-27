//! Public review models. Finding bodies are only returned by getReview.
use appwrite_core::Result;
use appwrite_core::database::documents::{self, Attributes};
use appwrite_core::database::filters::LIMIT_SUBQUERY;
use appwrite_core::validators::LIMIT_ARRAY_PARAMS_SIZE;
use serde::Serialize;
use std::collections::HashMap;
use utopia_database::{Database, Document, PermissionType, Query, Value};

const FINDINGS_CHUNK: usize = 50;
const SEVERITIES: [&str; 4] = ["info", "minor", "major", "critical"];

#[derive(Serialize)]
pub(crate) struct LearningList {
    pub total: i64,
    pub learnings: Vec<Learning>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Learning {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    repository_id: String,
    body: String,
    author: String,
    source_url: String,
}

impl From<&Document> for Learning {
    fn from(row: &Document) -> Self {
        Self {
            id: row.id().to_owned(),
            created_at: date(row, "$createdAt"),
            repository_id: row.string_or_empty("repositoryId"),
            body: row.string_or_empty("body"),
            author: row.string_or_empty("author"),
            source_url: row.string_or_empty("sourceUrl"),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct RepositoryList {
    pub total: i64,
    pub repositories: Vec<Repository>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Repository {
    #[serde(skip)]
    project_sequence: String,
    #[serde(skip)]
    resource_type: String,
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    installation_id: String,
    provider_repository_id: String,
    strength: String,
}

impl Repository {
    pub(crate) const RESOURCE_TYPE: &'static str = "reviews";

    pub(crate) fn belongs_to(&self, project: &str) -> bool {
        !project.is_empty() && self.project_sequence == project && self.resource_type == Self::RESOURCE_TYPE
    }
}

impl From<&Document> for Repository {
    fn from(row: &Document) -> Self {
        Self {
            project_sequence: row.string_or_empty("projectInternalId"),
            resource_type: row.string_or_empty("resourceType"),
            id: row.id().to_owned(),
            created_at: date(row, "$createdAt"),
            updated_at: date(row, "$updatedAt"),
            installation_id: row.string_or_empty("installationId"),
            provider_repository_id: row.string_or_empty("providerRepositoryId"),
            strength: row.string("strength").unwrap_or_else(|| "normal".to_owned()),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Installation {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    provider: String,
    organization: String,
    provider_installation_id: String,
    /// Only the installations' own routes ask the provider for it.
    organization_url: &'static str,
    personal: bool,
    review_new_repositories: bool,
}

impl From<&Document> for Installation {
    fn from(row: &Document) -> Self {
        Self {
            id: row.id().to_owned(),
            created_at: date(row, "$createdAt"),
            updated_at: date(row, "$updatedAt"),
            provider: row.string_or_empty("provider"),
            organization: row.string_or_empty("organization"),
            provider_installation_id: row.string_or_empty("providerInstallationId"),
            organization_url: "",
            personal: row.boolean("personal").unwrap_or_default(),
            review_new_repositories: row.boolean("reviewNewRepositories").unwrap_or_default(),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct EventList {
    pub total: i64,
    pub events: Vec<Event>,
}

#[derive(Serialize)]
pub(crate) struct Event {
    #[serde(skip)]
    review_sequence: String,
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "type")]
    kind: String,
    time: String,
    data: serde_json::Value,
}

impl From<&Document> for Event {
    fn from(row: &Document) -> Self {
        Self {
            review_sequence: row.string_or_empty("reviewInternalId"),
            id: row.id().to_owned(),
            created_at: date(row, "$createdAt"),
            kind: row.string_or_empty("type"),
            time: date(row, "time"),
            data: row.json("data").unwrap_or_else(|| serde_json::Value::Object(Default::default())),
        }
    }
}

impl Event {
    pub(crate) fn belongs_to(&self, review_sequence: &str) -> bool {
        !review_sequence.is_empty() && self.review_sequence == review_sequence
    }
}

#[derive(Serialize)]
pub(crate) struct ReviewList {
    pub total: i64,
    pub reviews: Vec<Review>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Review {
    #[serde(skip)]
    sequence: String,
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    repository_id: String,
    provider_repository_id: String,
    provider_repository_owner: String,
    provider_repository_name: String,
    provider_pull_request_id: String,
    provider_pull_request_author: String,
    provider_commit_hash: String,
    provider_base_commit_hash: String,
    trigger: String,
    status: String,
    strength: String,
    verdict: String,
    tier: String,
    tier_reason: String,
    summary: String,
    walkthrough: Vec<serde_json::Value>,
    reason: String,
    provider_review_id: String,
    started_at: String,
    completed_at: String,
    findings_total: usize,
    severity: &'static str,
    findings: Vec<Finding>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Finding {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    path: String,
    start_line: i64,
    end_line: i64,
    severity: String,
    category: String,
    title: String,
    body: String,
    suggestion: String,
    status: String,
    drop_reason: String,
    provider_comment_id: String,
}

impl From<&Document> for Finding {
    fn from(row: &Document) -> Self {
        let line = |key| match row.get(key) {
            Some(Value::Int(value)) => *value,
            _ => 0,
        };
        Self {
            id: row.id().to_owned(),
            created_at: date(row, "$createdAt"),
            path: row.string_or_empty("path"),
            start_line: line("startLine"),
            end_line: line("endLine"),
            severity: row.string_or_empty("severity"),
            category: row.string_or_empty("category"),
            title: row.string_or_empty("title"),
            body: row.string_or_empty("body"),
            suggestion: row.string_or_empty("suggestion"),
            status: row.string("status").unwrap_or_else(|| "posted".to_owned()),
            drop_reason: row.string_or_empty("dropReason"),
            provider_comment_id: row.string_or_empty("providerCommentId"),
        }
    }
}

#[derive(Default)]
struct Posted {
    total: usize,
    worst: Option<usize>,
}

impl Posted {
    fn add(&mut self, severity: &str) {
        self.total += 1;
        let rank = SEVERITIES.iter().position(|&level| level == severity);
        self.worst = self.worst.max(rank);
    }

    fn apply(&self, review: &mut Review) {
        review.findings_total = self.total;
        review.severity = self.worst.map_or("", |index| SEVERITIES[index]);
    }
}

pub(crate) fn date(row: &Document, key: &str) -> String {
    let value = row.string_or_empty(key);
    if value.as_bytes().get(10) == Some(&b' ') {
        return utopia_database::datetime::format_tz(Some(&value)).unwrap_or(value);
    }
    value
}

impl From<&Document> for Review {
    fn from(row: &Document) -> Self {
        Self {
            sequence: row.sequence_text(),
            id: row.id().to_owned(),
            created_at: date(row, "$createdAt"),
            updated_at: date(row, "$updatedAt"),
            repository_id: row.string_or_empty("repositoryId"),
            provider_repository_id: row.string_or_empty("providerRepositoryId"),
            provider_repository_owner: row.string_or_empty("providerRepositoryOwner"),
            provider_repository_name: row.string_or_empty("providerRepositoryName"),
            provider_pull_request_id: row.string_or_empty("providerPullRequestId"),
            provider_pull_request_author: row.string_or_empty("providerPullRequestAuthor"),
            provider_commit_hash: row.string_or_empty("providerCommitHash"),
            provider_base_commit_hash: row.string_or_empty("providerBaseCommitHash"),
            trigger: row.string_or_empty("trigger"),
            status: row.string_or_empty("status"),
            strength: row.string("strength").unwrap_or_else(|| "normal".to_owned()),
            verdict: row.string_or_empty("verdict"),
            tier: row.string_or_empty("tier"),
            tier_reason: row.string_or_empty("tierReason"),
            summary: row.string_or_empty("summary"),
            walkthrough: match row.json("walkthrough") {
                Some(serde_json::Value::Array(entries)) => entries,
                _ => Vec::new(),
            },
            reason: row.string_or_empty("reason"),
            provider_review_id: row.string_or_empty("providerReviewId"),
            started_at: date(row, "startedAt"),
            completed_at: date(row, "completedAt"),
            findings_total: 0,
            severity: "",
            findings: Vec::new(),
        }
    }
}

impl Review {
    pub(crate) async fn load_findings(&mut self, db: &Database) -> Result<()> {
        let queries = vec![Query::equal("reviewInternalId", [self.sequence.as_str()]), Query::limit(LIMIT_SUBQUERY)];
        self.findings = documents::find(db, "reviewFindings", queries).await?;
        let mut posted = Posted::default();
        for finding in &self.findings {
            if finding.status != "dropped" {
                posted.add(&finding.severity);
            }
        }
        posted.apply(self);
        Ok(())
    }

    pub(crate) async fn count_findings(db: &Database, reviews: &mut [Self]) -> Result<()> {
        for chunk in reviews.chunks_mut(FINDINGS_CHUNK) {
            let ids = chunk.iter().map(|review| review.sequence.as_str()).collect::<Vec<_>>();
            let queries = vec![
                Query::equal("reviewInternalId", ids),
                Query::not_equal("status", "dropped"),
                Query::select(["reviewInternalId", "severity"]),
                Query::limit((FINDINGS_CHUNK * LIMIT_ARRAY_PARAMS_SIZE) as i64),
            ];
            let findings = db.find("reviewFindings", queries, PermissionType::Read).await?;
            let mut counts = HashMap::<String, Posted>::new();
            for finding in findings {
                let Some(id) = finding.string("reviewInternalId") else { continue };
                counts.entry(id).or_default().add(&finding.string_or_empty("severity"));
            }
            for review in chunk {
                if let Some(posted) = counts.get(&review.sequence) {
                    posted.apply(review);
                }
            }
        }
        Ok(())
    }
}
