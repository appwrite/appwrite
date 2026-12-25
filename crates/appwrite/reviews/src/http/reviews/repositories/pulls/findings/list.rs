use appwrite_core::database::documents::{self, Attributes};
use appwrite_core::platform::{Context, Group, Reply, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Result, route};
use serde::Serialize;
use utopia_database::Query;
use utopia_http::Method;
use utopia_validators::object::Range;

use super::super::pull_number;
use crate::service::{self, FindingRecord};

/// `APP_LIMIT_REVIEW_FINDINGS`.
const LIMIT_FINDINGS: i64 = 1000;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews/repositories/:repositoryId/pulls/:pullNumber/findings",
    namespace: "", name: "listPullFindings", sdk: "",
    scopes: &["public"], groups: &[Group::Api], labels: service::LABELS,
    serve: Ready(action),
);

#[derive(Serialize)]
struct FindingRecords {
    findings: Vec<FindingRecord>,
}

async fn action(context: &mut Context) -> Result<Reply> {
    let repository_id = context.required_str("repositoryId", &uid())?;
    let pull = pull_number(context)?;
    let project_id = context.required_str("projectId", &uid())?;
    let limit = context.optional("limit", LIMIT_FINDINGS.into(), &Range::new(1, LIMIT_FINDINGS))?;
    let limit = Range::value(&limit).unwrap_or(LIMIT_FINDINGS);
    service::authenticate(context)?;

    let platform = context.platform_db()?;
    let (_, db) = service::open(context, &platform, &project_id).await?;
    let repository = service::repository(&platform, &repository_id, &project_id).await?;

    let completed = vec![Query::equal("status", ["completed"])];
    let reviews = service::pull_reviews(&db, &repository, pull, completed).await?;
    let findings = if reviews.is_empty() {
        Vec::new()
    } else {
        let queries = vec![
            Query::equal("reviewInternalId", reviews.iter().map(Attributes::sequence_text).collect::<Vec<_>>()),
            Query::order_asc("$sequence", None),
            Query::limit(limit),
        ];
        service::find(&db, "reviewFindings", queries).await?
    };

    Ok(context.ok(&FindingRecords { findings: documents::all(&findings) }))
}
