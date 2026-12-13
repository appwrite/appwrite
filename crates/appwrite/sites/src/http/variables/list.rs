//! `GET /v1/sites/:siteId/variables`: `Modules/Sites/Http/Variables/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;

use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};
use appwrite_functions::model::{self, VARIABLE};

use crate::READ;
use appwrite_core::database::documents::resource_internal_id;
use appwrite_core::validators::uid_for;

pub const ROUTE: Route = route!(
    GET "/v1/sites/:siteId/variables",
    name: "listVariables",
    sdk: "listVariables",
    scopes: READ,
    usage: "site/{request.siteId}",
    action: action
);

/// `GET /v1/sites/:siteId/variables`: the site's variables, oldest first.
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let site_id = context.required_str("siteId", &uid_for(&db))?;
    let mut queries = context.queries(&collections::VARIABLES)?;
    let include_total = context.optional_bool("total", true)?;

    let site = crate::http::site(&db, &site_id).await?;
    queries.push(Query::equal("resourceType", ["site"]));
    queries.push(resource_internal_id(&site));
    queries.push(Query::order_asc("", None));
    if let Some(id) = cursor_id(&queries)? {
        let cursor = db
            .find_one(
                "variables",
                vec![
                    Query::equal("$id", [id.as_str()]),
                    Query::equal("resourceType", ["site"]),
                    resource_internal_id(&site),
                ],
            )
            .await?;
        if cursor.is_empty() {
            return Err(Error::with_message(
                ErrorType::GeneralCursorNotFound,
                format!("Variable '{id}' for the 'cursor' value not found."),
            ));
        }
        set_cursor(&mut queries, cursor);
    }
    let filters = Query::group_by_type(&queries)?.filters;
    let variables = db.find("variables", queries, PermissionType::Read).await?;
    let total = if include_total { db.count("variables", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    model::list(context, &VARIABLE, total, &variables, &[], &[])
}
