//! `GET /v1/functions/:functionId/deployments`: `Modules/Functions/Http/Deployments/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::database::cursor::resolve_cursor;
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};

use crate::READ;
use appwrite_compute::model::{self, DEPLOYMENT};

pub const ROUTE: Route = route!(
    GET "/v1/functions/:functionId/deployments",
    name: "listDeployments",
    sdk: "listDeployments",
    scopes: READ,
    usage: "function/{request.functionId}",
    action: action
);

/// `GET /v1/functions/:functionId/deployments`: the function's deployments, each with the
/// attributes a `select` names (`ListSelection`).
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let function_id = context.required_str("functionId", &appwrite_core::validators::uid_for(&db))?;
    let validator = collections::DEPLOYMENTS.validator_selecting(collections::DEPLOYMENTS_SELECTABLE);
    let mut queries = context.queries_validated(&validator)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;

    let function = db.get_document("functions", &function_id, Vec::new(), false).await?;
    if function.is_empty() {
        return Err(appwrite_core::Error::new(appwrite_core::ErrorType::FunctionNotFound));
    }
    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }
    queries.push(appwrite_core::database::documents::resource_internal_id(&function));
    queries.push(Query::equal("resourceType", ["functions"]));
    resolve_cursor(&db, "deployments", &mut queries, "Deployment").await?;
    let grouped = Query::group_by_type(&queries)?;
    let selected = selected(&grouped.selections);
    let deployments = db.find("deployments", queries, PermissionType::Read).await?;
    let total = if include_total { db.count("deployments", grouped.filters, Some(LIMIT_COUNT)).await? } else { 0 };
    model::list(context, &DEPLOYMENT, total, &deployments, &[], &selected)
}

/// The attributes the `select` queries name (`ListSelection`'s `$selected`).
fn selected(selections: &[Query]) -> Vec<String> {
    selections
        .iter()
        .flat_map(|query| query.values().values().map(appwrite_core::database::documents::query_text))
        .collect()
}
