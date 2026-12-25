use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{Context, Group, Reply, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result, route};
use serde_json::Value as Json;
use utopia_database::{Document, Value, datetime};
use utopia_http::Method;
use utopia_validators::object::{AnyOf, Range, Text, WhiteList};

use crate::finding::Finding;
use crate::http::reviews::tier::update::TIERS;
use crate::service::{self, invalid, word};
use crate::usage;

const STATUSES: &[&str] = &["processing", "completed", "skipped", "failed"];
const VERDICTS: &[&str] = &["approve", "request_changes", "comment"];

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/reviews/:reviewId/status",
    namespace: "", name: "updateReviewStatus", sdk: "",
    scopes: &["public"], groups: &[Group::Api], labels: service::LABELS,
    serve: Ready(action),
);

async fn action(context: &mut Context) -> Result<Reply> {
    let review_id = context.required_str("reviewId", &uid())?;
    let project_id = context.required_str("projectId", &uid())?;
    let status = context.required_str("status", &WhiteList::strict(STATUSES))?;
    let head = context.optional_str("headSha", "", &Text::new(64))?.unwrap_or_default();
    let base = context.optional_str("baseSha", "", &Text::new(64))?.unwrap_or_default();
    let outcome = Outcome {
        verdict: context.optional_str("verdict", "", &WhiteList::strict(VERDICTS))?.unwrap_or_default(),
        tier: context.optional_str("tier", "", &WhiteList::strict(TIERS))?.unwrap_or_default(),
        tier_reason: context.optional_str("tierReason", "", &Text::with_min(2048, 0))?.unwrap_or_default(),
        summary: context.optional_str("summary", "", &Text::with_min(65535, 0))?.unwrap_or_default(),
        walkthrough: service::optional_objects(context, "walkthrough")?,
    };
    let findings = service::optional_objects(context, "findings")?;
    // A number, or a string on providers whose IDs are strings.
    let provider = AnyOf::new(vec![Box::new(Range::new(0, i64::MAX)), Box::new(Text::with_min(64, 0))]);
    let provider_review_id = context.optional_str("providerReviewId", "0", &provider)?.unwrap_or_default();
    let reason = context.optional_str("reason", "", &Text::with_min(2048, 0))?.unwrap_or_default();
    service::authenticate(context)?;

    let platform = context.platform_db()?;
    let (project, db) = service::open(context, &platform, &project_id).await?;
    let review = service::review(&db, &review_id).await?;
    open(&review)?;

    let mut updates = Document::default();
    match status.as_str() {
        "processing" => {
            if head.is_empty() || base.is_empty() {
                return Err(invalid("Param \"headSha\" and \"baseSha\" are required when the status is processing."));
            }
            updates.put("providerCommitHash", head.as_str().into());
            updates.put("providerBaseCommitHash", base.as_str().into());
            updates.put("startedAt", datetime::now().as_str().into());
        }
        "completed" => {
            outcome.apply(&mut updates)?;
            let provider = if provider_review_id == "0" { "" } else { provider_review_id.as_str() };
            updates.put("providerReviewId", provider.into());
            updates.put("completedAt", datetime::now().as_str().into());
        }
        _ => {
            updates.put("reason", reason.as_str().into());
            updates.put("completedAt", datetime::now().as_str().into());
            // A skipped review names the head it found reviewed already.
            if status == "skipped" && !head.is_empty() {
                updates.put("providerCommitHash", head.as_str().into());
            }
        }
    }
    updates.put("status", status.as_str().into());

    let findings: Vec<Document> = if status == "completed" {
        Finding::read_all(&findings)?.iter().map(|finding| finding.row(&review)).collect()
    } else {
        Vec::new()
    };

    // One transaction, so a failed status write leaves no findings behind for a retry to duplicate.
    // The row lock makes the move to an end state happen once: of two overlapping reports, the
    // second finds the review ended, so a completed review is counted once.
    context.commit();
    let current = db
        .authorization()
        .skip(Box::pin(db.with_transaction(|| {
            let db = db.clone();
            let findings = findings.clone();
            let updates = updates.clone();
            let id = review.id().to_owned();
            async move {
                let current = db.get_document("reviews", &id, Vec::new(), true).await?;
                // Returned, not failed: `with_transaction()` runs again after errors it does not know.
                if open(&current).is_err() {
                    return Ok(current);
                }
                if !findings.is_empty() {
                    db.create_documents("reviewFindings", findings, service::BATCH_SIZE, None).await?;
                }
                db.update_document("reviews", &id, updates).await?;
                Ok(current)
            }
        })))
        .await?;
    open(&current)?;

    // Completed reviews are what a project is billed for, at the rate of the strength each ran at;
    // skipped ones are not counted. The model tokens any review spent are metered separately, as
    // the service reports them.
    let metrics = match status.as_str() {
        "completed" => {
            let strength = review.string("strength").unwrap_or_else(|| "normal".to_owned());
            vec![("reviews".to_owned(), 1), (format!("reviews.{strength}"), 1)]
        }
        "failed" => vec![("reviews.failed".to_owned(), 1)],
        _ => Vec::new(),
    };
    usage::publish(context, &project, &review, metrics).await;

    Ok(context.no_content())
}

/// Only a review that has not ended moves. `processing` may repeat: a job redelivered after a crash
/// starts again.
fn open(review: &Document) -> Result<()> {
    let status = review.string_or_empty("status");
    if matches!(status.as_str(), "queued" | "processing") {
        return Ok(());
    }
    Err(Error::with_message(ErrorType::ReviewStatusInvalid, format!("Review is already {status}.")))
}

/// What a completed review found out.
struct Outcome {
    verdict: String,
    tier: String,
    tier_reason: String,
    summary: String,
    walkthrough: Vec<(String, Json)>,
}

impl Outcome {
    fn apply(&self, updates: &mut Document) -> Result<()> {
        if self.verdict.is_empty() || self.tier.is_empty() {
            return Err(invalid("Param \"verdict\" and \"tier\" are required when the status is completed."));
        }
        let mut walkthrough = Vec::with_capacity(self.walkthrough.len());
        for (index, entry) in &self.walkthrough {
            let (Some(path), Some(change)) =
                (word(entry, "path", usize::MAX), entry.get("change").and_then(Json::as_str))
            else {
                return Err(invalid(format!("Walkthrough entry {index} is invalid: it needs path and change.")));
            };
            walkthrough.push(serde_json::json!({ "path": path, "change": change }));
        }
        updates.put("verdict", self.verdict.as_str().into());
        updates.put("tier", self.tier.as_str().into());
        updates.put("tierReason", self.tier_reason.as_str().into());
        updates.put("summary", self.summary.as_str().into());
        updates.put("walkthrough", Value::from_json(&Json::Array(walkthrough)));
        Ok(())
    }
}
