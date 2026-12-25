use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{Context, Group, Reply, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Result, route};
use serde::Serialize;
use utopia_database::Query;
use utopia_http::Method;

use crate::service;

/// `APP_LIMIT_REVIEW_LEARNINGS`.
const LIMIT_LEARNINGS: i64 = 100;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews/repositories/:repositoryId/learnings",
    namespace: "", name: "listRepositoryLearnings", sdk: "",
    scopes: &["public"], groups: &[Group::Api], labels: service::LABELS,
    serve: Ready(action),
);

/// The learnings' texts, oldest first.
#[derive(Serialize)]
struct Bodies {
    learnings: Vec<Option<String>>,
}

async fn action(context: &mut Context) -> Result<Reply> {
    let repository_id = context.required_str("repositoryId", &uid())?;
    let project_id = context.required_str("projectId", &uid())?;
    service::authenticate(context)?;

    let platform = context.platform_db()?;
    let (_, db) = service::open(context, &platform, &project_id).await?;
    let repository = service::repository(&platform, &repository_id, &project_id).await?;

    let queries = vec![
        Query::equal("repositoryInternalId", [repository.sequence_text()]),
        Query::order_asc("$sequence", None),
        Query::limit(LIMIT_LEARNINGS),
    ];
    let learnings = service::find(&db, "reviewLearnings", queries).await?;

    Ok(context.ok(&Bodies { learnings: learnings.iter().map(|learning| learning.string("body")).collect() }))
}
