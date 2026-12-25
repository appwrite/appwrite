use appwrite_core::platform::{Context, Group, Reply, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Result, route};
use utopia_http::Method;

use crate::service;
use crate::usage::{self, Call};

pub const ROUTE: Route = route!(
    Method::POST, "/v1/reviews/:reviewId/usage",
    namespace: "", name: "createReviewUsage", sdk: "",
    scopes: &["public"], groups: &[Group::Api], labels: service::LABELS,
    serve: Ready(action),
);

async fn action(context: &mut Context) -> Result<Reply> {
    let review_id = context.required_str("reviewId", &uid())?;
    let project_id = context.required_str("projectId", &uid())?;
    let entries = service::objects(context, "usage")?;
    service::authenticate(context)?;

    let platform = context.platform_db()?;
    let (project, db) = service::open(context, &platform, &project_id).await?;
    let review = service::review(&db, &review_id).await?;

    let calls = Call::read_all(&entries)?;
    if !calls.is_empty() {
        let rows = calls.iter().map(|call| call.row("reviews", &review)).collect();
        context.commit();
        db.authorization().skip(db.create_documents("reviewUsage", rows, service::BATCH_SIZE, None)).await?;
        usage::publish_tokens(context, &project, &review, &calls).await;
    }

    Ok(context.no_content())
}
