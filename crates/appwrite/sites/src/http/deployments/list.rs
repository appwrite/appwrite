//! `GET /v1/sites/:siteId/deployments`: `Modules/Sites/Http/Deployments/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::database::cursor::resolve_cursor;
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_functions::model::{self, DEPLOYMENT};

use crate::READ;
use appwrite_core::database::documents::resource_internal_id;
use appwrite_core::validators::uid_for;

pub const ROUTE: Route = route!(
    GET "/v1/sites/:siteId/deployments",
    name: "listDeployments",
    sdk: "listDeployments",
    scopes: READ,
    usage: "site/{request.siteId}",
    action: action
);

/// `GET /v1/sites/:siteId/deployments`: the site's deployments, each with the attributes a
/// `select` names (`ListSelection`).
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let site_id = context.required_str("siteId", &uid_for(&db))?;
    let validator = collections::DEPLOYMENTS.validator_selecting(collections::DEPLOYMENTS_SELECTABLE);
    let mut queries = context.queries_validated(&validator)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;

    let site = crate::http::site(&db, &site_id).await?;
    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }
    queries.push(resource_internal_id(&site));
    queries.push(Query::equal("resourceType", ["sites"]));
    resolve_cursor(&db, "deployments", &mut queries, "Deployment").await?;
    let grouped = Query::group_by_type(&queries)?;
    let selected: Vec<String> = grouped
        .selections
        .iter()
        .flat_map(|query| query.values().values().map(appwrite_core::database::documents::query_text))
        .collect();
    let deployments = db.find("deployments", queries, PermissionType::Read).await?;
    let total = if include_total { db.count("deployments", grouped.filters, Some(LIMIT_COUNT)).await? } else { 0 };
    model::list(context, &DEPLOYMENT, total, &deployments, &[], &selected)
}
