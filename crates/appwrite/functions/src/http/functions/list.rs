//! `GET /v1/functions`: `Modules/Functions/Http/Functions/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::database::cursor::resolve_cursor;
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};

use crate::READ;
use appwrite_compute::model::{self, FUNCTION};

pub const ROUTE: Route = route!(
    GET "/v1/functions",
    name: "listFunctions",
    sdk: "list",
    scopes: READ,
    usage: "",
    action: action
);

/// `GET /v1/functions`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let mut queries = context.queries(&collections::FUNCTIONS)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;
    crate::http::functions::refuse_old_formats(context)?;

    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }
    let db = context.db()?;
    resolve_cursor(&db, "functions", &mut queries, "Function").await?;
    let filters = Query::group_by_type(&queries)?.filters;
    let functions = db.find("functions", queries, PermissionType::Read).await?;
    let total = if include_total { db.count("functions", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    model::list(context, &FUNCTION, total, &functions, context.state.hooks.function_attributes(context), &[])
}
