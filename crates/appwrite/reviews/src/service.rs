//! The internal API the review service (appwrite/hansi) reports through (`Reviews\Base`). The service
//! is not a project user: it proves itself with the secret both sides share, and names the project
//! in a parameter.
use std::borrow::Cow;

use appwrite_core::auth::hash_equals;
use appwrite_core::database::Project;
use appwrite_core::database::documents::{self, Attributes};
use appwrite_core::platform::{Context, Labels, Limit, Part};
use appwrite_core::validators::LIMIT_ARRAY_PARAMS_SIZE;
use appwrite_core::{Error, ErrorType, Result};
use serde::Serialize;
use serde_json::{Map, Value as Json};
use utopia_database::{Database, Document, PermissionType, Query, Value};
use utopia_validators::object::{ArrayList, Assoc, Validator};

use crate::model::{Repository, date};

const SECRET_HEADER: &str = "x-appwrite-reviews-secret";

/// `Database::INSERT_BATCH_SIZE`.
pub(crate) const BATCH_SIZE: i64 = 1000;

/// `APP_LIMIT_REVIEWS_PULL`.
const LIMIT_PULL_REVIEWS: i64 = 100;

/// Kept per address: the limit runs before the secret is checked, so any parameter would let an
/// unauthenticated caller pick a fresh count.
pub(crate) const LABELS: Labels = Labels { abuse: &[Limit::attempts(&[Part::Url, Part::Ip], 600, 60)], ..Labels::NONE };

/// An unset secret refuses every call rather than accepting an empty header.
pub(crate) fn authenticate(context: &Context) -> Result<()> {
    let secret = context.state.config.reviews_secret.expose();
    let provided = context.request.header_line_or(SECRET_HEADER, "");
    if secret.is_empty() || !hash_equals(secret, &provided) {
        return Err(Error::with_message(ErrorType::UserUnauthorized, "Invalid reviews secret."));
    }
    Ok(())
}

/// The project a call names, and its database.
pub(crate) async fn open(context: &mut Context, platform: &Database, id: &str) -> Result<(Project, Database)> {
    let authorization = platform.authorization();
    let project = authorization
        .skip(documents::get::<Project>(platform, "projects", id))
        .await?
        .ok_or_else(|| Error::new(ErrorType::ProjectNotFound))?;
    if context.request.method() != "GET" {
        let state = context.state.clone();
        state.hooks.project_write(context, &project).await?;
    }
    let db = context.project_db(&project)?;
    Ok((project, db))
}

/// A repository the project has code review on. Any other row is not found, so the secret cannot
/// reach the rest of the GitHub App's installations.
pub(crate) async fn repository(platform: &Database, id: &str, project: &str) -> Result<Document> {
    let authorization = platform.authorization();
    let repository = authorization.skip(platform.get_document("repositories", id, Vec::new(), false)).await?;
    if repository.is_empty()
        || !documents::is_text(&repository, "resourceType", Repository::RESOURCE_TYPE)
        || !documents::is_text(&repository, "projectId", project)
    {
        return Err(Error::new(ErrorType::RepositoryNotFound));
    }
    Ok(repository)
}

pub(crate) async fn review(db: &Database, id: &str) -> Result<Document> {
    let authorization = db.authorization();
    let review = authorization.skip(db.get_document("reviews", id, Vec::new(), false)).await?;
    if review.is_empty() {
        return Err(Error::new(ErrorType::ReviewNotFound));
    }
    Ok(review)
}

/// A required list of objects of at most `APP_LIMIT_ARRAY_PARAMS_SIZE` entries, each with its key.
pub(crate) fn objects(context: &Context, name: &str) -> Result<Vec<(String, Json)>> {
    entries(name, context.required(name, &object_list())?)
}

/// [`objects`], empty when the parameter was not sent.
pub(crate) fn optional_objects(context: &Context, name: &str) -> Result<Vec<(String, Json)>> {
    entries(name, context.optional(name, Json::Array(Vec::new()), &object_list())?)
}

fn object_list() -> ArrayList<Assoc> {
    ArrayList::new(Assoc::default(), LIMIT_ARRAY_PARAMS_SIZE)
}

fn entries(name: &str, list: Json) -> Result<Vec<(String, Json)>> {
    let entries: Vec<(String, Json)> = match list {
        Json::Array(items) => items.into_iter().enumerate().map(|(index, item)| (index.to_string(), item)).collect(),
        Json::Object(items) => items.into_iter().collect(),
        _ => Vec::new(),
    };
    // PHP keeps an empty object inside a parameter as `stdClass`, which `Assoc` refuses.
    if entries.iter().any(|(_, entry)| entry.as_object().is_some_and(Map::is_empty)) {
        return Err(Error::invalid_param(name, &object_list().description()));
    }
    Ok(entries)
}

/// A string member of 1 to `size` bytes.
pub(crate) fn word<'a>(object: &'a Json, key: &str, size: usize) -> Option<&'a str> {
    object.get(key)?.as_str().filter(|text| !text.is_empty() && text.len() <= size)
}

/// `$object[$key] ?? null`: a member that is `null` was not sent.
pub(crate) fn member<'a>(object: &'a Json, key: &str) -> Option<&'a Json> {
    object.get(key).filter(|value| !value.is_null())
}

pub(crate) fn invalid(message: impl Into<Cow<'static, str>>) -> Error {
    Error::with_message(ErrorType::GeneralArgumentInvalid, message)
}

/// `$authorization->skip(fn () => $dbForProject->find($collection, $queries))`.
pub(crate) async fn find(db: &Database, collection: &str, queries: Vec<Query>) -> Result<Vec<Document>> {
    let authorization = db.authorization();
    Ok(authorization.skip(db.find(collection, queries, PermissionType::Read)).await?)
}

/// Reviews of a pull request, newest first.
pub(crate) async fn pull_reviews(
    db: &Database,
    repository: &Document,
    pull: i64,
    filters: Vec<Query>,
) -> Result<Vec<Document>> {
    let mut queries = vec![
        Query::equal("repositoryInternalId", [repository.sequence_text()]),
        Query::equal("providerPullRequestId", [pull.to_string()]),
    ];
    queries.extend(filters);
    queries.extend([Query::order_desc("$sequence", None), Query::limit(LIMIT_PULL_REVIEWS)]);
    find(db, "reviews", queries).await
}

/// A review as the review service reads it back (`ReviewRecord` in appwrite/hansi).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReviewRecord {
    id: String,
    status: Option<String>,
    trigger: Option<String>,
    head_sha: String,
    summary: String,
    tier_reason: String,
    walkthrough: Json,
    #[serde(skip_serializing_if = "Option::is_none")]
    verdict: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tier: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    completed_at: Option<String>,
}

impl From<&Document> for ReviewRecord {
    fn from(row: &Document) -> Self {
        Self {
            id: row.id().to_owned(),
            status: row.string("status"),
            trigger: row.string("trigger"),
            head_sha: row.string_or_empty("providerCommitHash"),
            summary: row.string_or_empty("summary"),
            tier_reason: row.string_or_empty("tierReason"),
            walkthrough: row.json("walkthrough").unwrap_or_else(|| Json::Array(Vec::new())),
            verdict: filled(row.string("verdict")),
            tier: filled(row.string("tier")),
            completed_at: filled(Some(date(row, "completedAt"))),
        }
    }
}

/// A finding as the review service reads it back (`FindingRecord` in appwrite/hansi).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FindingRecord {
    id: String,
    review_id: Option<String>,
    path: Option<String>,
    start_line: Option<i64>,
    end_line: Option<i64>,
    severity: Option<String>,
    category: Option<String>,
    title: Option<String>,
    body: Option<String>,
    suggestion: Option<String>,
    status: String,
    drop_reason: Option<String>,
    provider_comment_id: Option<CommentId>,
    created_at: String,
}

/// A number on GitHub, as the service has always read it, and a string on Origin.
#[derive(Serialize)]
#[serde(untagged)]
enum CommentId {
    Number(i64),
    Text(String),
}

impl CommentId {
    fn new(id: String) -> Option<Self> {
        if id.is_empty() {
            return None;
        }
        if id.bytes().all(|byte| byte.is_ascii_digit()) {
            // `(int)` stops at the largest integer.
            return Some(Self::Number(id.parse().unwrap_or(i64::MAX)));
        }
        Some(Self::Text(id))
    }
}

impl From<&Document> for FindingRecord {
    fn from(row: &Document) -> Self {
        let line = |key| match row.get(key) {
            Some(Value::Int(value)) => Some(*value),
            _ => None,
        };
        Self {
            id: row.id().to_owned(),
            review_id: row.string("reviewId"),
            path: row.string("path"),
            start_line: line("startLine"),
            end_line: line("endLine"),
            severity: row.string("severity"),
            category: row.string("category"),
            title: row.string("title"),
            body: row.string("body"),
            suggestion: filled(row.string("suggestion")),
            status: row.string("status").unwrap_or_else(|| "posted".to_owned()),
            drop_reason: filled(row.string("dropReason")),
            provider_comment_id: CommentId::new(row.string_or_empty("providerCommentId")),
            created_at: date(row, "$createdAt"),
        }
    }
}

/// The text unless PHP's `empty()` holds, which it does for `"0"` too.
fn filled(value: Option<String>) -> Option<String> {
    value.filter(|text| !text.is_empty() && text != "0")
}
