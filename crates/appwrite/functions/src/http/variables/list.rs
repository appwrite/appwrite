//! `GET /v1/functions/:functionId/variables`: `Modules/Functions/Http/Variables/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;

use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::READ;
use appwrite_compute::model::{self, VARIABLE};
use appwrite_core::database::documents::resource_internal_id;
use appwrite_core::validators::uid_for;

pub const ROUTE: Route = route!(
    GET "/v1/functions/:functionId/variables",
    name: "listVariables",
    sdk: "listVariables",
    scopes: READ,
    usage: "function/{request.functionId}",
    action: action
);

/// `GET /v1/functions/:functionId/variables`: the function's variables, oldest first.
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let function_id = context.required_str("functionId", &uid_for(&db))?;
    let mut queries = context.queries(&collections::VARIABLES)?;
    let include_total = context.optional_bool("total", true)?;

    let function = db.get_document("functions", &function_id, Vec::new(), false).await?;
    if function.is_empty() {
        return Err(Error::new(ErrorType::FunctionNotFound));
    }
    queries.push(Query::equal("resourceType", ["function"]));
    queries.push(resource_internal_id(&function));
    queries.push(Query::order_asc("", None));
    if let Some(id) = cursor_id(&queries)? {
        let cursor = db
            .find_one(
                "variables",
                vec![
                    Query::equal("$id", [id.as_str()]),
                    Query::equal("resourceType", ["function"]),
                    resource_internal_id(&function),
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
