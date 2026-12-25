use std::collections::BTreeSet;

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{Context, Group, Reply, Route};
use appwrite_core::validators::{LIMIT_ARRAY_PARAMS_SIZE, uid};
use appwrite_core::{Result, route};
use serde_json::Value as Json;
use utopia_database::{Document, Query};
use utopia_http::Method;
use utopia_validators::object::{ArrayList, Text, WhiteList};

use super::super::super::pull_number;
use crate::service;

const STATUSES: &[&str] = &["posted", "dropped", "resolved", "dismissed"];
const FROM: &[&str] = &["", "posted", "dropped", "resolved", "dismissed"];

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/reviews/repositories/:repositoryId/pulls/:pullNumber/findings/status",
    namespace: "", name: "updatePullFindingsStatus", sdk: "",
    scopes: &["public"], groups: &[Group::Api], labels: service::LABELS,
    serve: Ready(action),
);

async fn action(context: &mut Context) -> Result<Reply> {
    let repository_id = context.required_str("repositoryId", &uid())?;
    let pull = pull_number(context)?;
    let project_id = context.required_str("projectId", &uid())?;
    let ids = context.required("findingIds", &ArrayList::new(uid(), LIMIT_ARRAY_PARAMS_SIZE))?;
    let status = context.required_str("status", &WhiteList::strict(STATUSES))?;
    let reason = context.optional_str("reason", "", &Text::with_min(2048, 0))?.unwrap_or_default();
    let from = context.optional_str("from", "", &WhiteList::strict(FROM))?.unwrap_or_default();
    service::authenticate(context)?;

    let platform = context.platform_db()?;
    let (_, db) = service::open(context, &platform, &project_id).await?;
    let repository = service::repository(&platform, &repository_id, &project_id).await?;

    let ids: BTreeSet<&str> = match &ids {
        Json::Array(ids) => ids.iter().filter_map(Json::as_str).collect(),
        Json::Object(ids) => ids.values().filter_map(Json::as_str).collect(),
        _ => BTreeSet::new(),
    };
    let reviews = service::pull_reviews(&db, &repository, pull, Vec::new()).await?;
    let findings = if reviews.is_empty() || ids.is_empty() {
        Vec::new()
    } else {
        let queries = vec![
            Query::equal("$id", ids.into_iter().collect::<Vec<_>>()),
            Query::equal("reviewInternalId", reviews.iter().map(Attributes::sequence_text).collect::<Vec<_>>()),
            Query::limit(LIMIT_ARRAY_PARAMS_SIZE as i64),
        ];
        service::find(&db, "reviewFindings", queries).await?
    };

    context.commit();
    for finding in findings {
        if !from.is_empty() && finding.string("status").as_deref().unwrap_or("posted") != from {
            continue;
        }
        let mut updates = Document::default();
        updates.put("status", status.as_str().into());
        updates.put("dropReason", reason.as_str().into());
        db.authorization().skip(db.update_document("reviewFindings", finding.id(), updates)).await?;
    }

    Ok(context.no_content())
}
