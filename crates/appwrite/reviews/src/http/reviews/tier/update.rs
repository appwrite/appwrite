use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{Context, Group, Reply, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result, route};
use utopia_database::Document;
use utopia_http::Method;
use utopia_validators::object::{Text, WhiteList};

use crate::service;

/// Merge confidence, best first.
pub(crate) const TIERS: &[&str] = &["S", "A", "B", "C", "D", "F"];

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/reviews/:reviewId/tier",
    namespace: "", name: "updateReviewTier", sdk: "",
    scopes: &["public"], groups: &[Group::Api], labels: service::LABELS,
    serve: Ready(action),
);

async fn action(context: &mut Context) -> Result<Reply> {
    let review_id = context.required_str("reviewId", &uid())?;
    let project_id = context.required_str("projectId", &uid())?;
    let tier = context.required_str("tier", &WhiteList::strict(TIERS))?;
    let reason = context.optional_str("tierReason", "", &Text::with_min(2048, 0))?.unwrap_or_default();
    service::authenticate(context)?;

    let platform = context.platform_db()?;
    let (_, db) = service::open(context, &platform, &project_id).await?;
    let review = service::review(&db, &review_id).await?;

    let status = review.string_or_empty("status");
    if status != "completed" {
        return Err(Error::with_message(
            ErrorType::ReviewStatusInvalid,
            format!("Review is {status}, only a completed review has a tier."),
        ));
    }

    let mut updates = Document::default();
    updates.put("tier", tier.as_str().into());
    updates.put("tierReason", reason.as_str().into());
    context.commit();
    db.authorization().skip(db.update_document("reviews", review.id(), updates)).await?;

    Ok(context.no_content())
}
