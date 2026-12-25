use appwrite_core::database::documents;
use appwrite_core::platform::{Context, Group, Reply, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Result, route};
use serde::Serialize;
use utopia_http::Method;

use super::super::pull_number;
use crate::service::{self, ReviewRecord};

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews/repositories/:repositoryId/pulls/:pullNumber/reviews",
    namespace: "", name: "listPullReviews", sdk: "",
    scopes: &["public"], groups: &[Group::Api], labels: service::LABELS,
    serve: Ready(action),
);

#[derive(Serialize)]
struct ReviewRecords {
    reviews: Vec<ReviewRecord>,
}

async fn action(context: &mut Context) -> Result<Reply> {
    let repository_id = context.required_str("repositoryId", &uid())?;
    let pull = pull_number(context)?;
    let project_id = context.required_str("projectId", &uid())?;
    service::authenticate(context)?;

    let platform = context.platform_db()?;
    let (_, db) = service::open(context, &platform, &project_id).await?;
    let repository = service::repository(&platform, &repository_id, &project_id).await?;
    let reviews = service::pull_reviews(&db, &repository, pull, Vec::new()).await?;

    Ok(context.ok(&ReviewRecords { reviews: documents::all(&reviews) }))
}
