//! `GET /v1/users/:userId/targets`: `Modules/Users/Http/Users/Targets/XList.php`.

use utopia_database::PermissionType;
use utopia_database::Query;
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::documents::{self, Target};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::TargetListModel;
use appwrite_core::validators::uid;

use crate::READ;
use crate::base;

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/targets",
    name: "listUserTargets",
    sdk: "listTargets",
    scopes: READ,
    action: action
);

/// `GET /v1/users/:userId/targets`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let mut queries = context.queries(&collections::TARGETS)?;
    let include_total = context.optional_bool("total", true)?;
    base::user_or_404(context, &user_id).await?;
    queries.push(Query::equal("userId", [user_id.as_str()]));
    let db = context.db()?;
    base::resolve_cursor(&db, "targets", &mut queries, "Target").await?;
    let targets = db.find("targets", queries.clone(), PermissionType::Read).await?;
    let total = if include_total { db.count("targets", queries, Some(LIMIT_COUNT)).await? } else { 0 };
    let targets: Vec<Target> = documents::all(&targets);
    Ok(context.ok(&TargetListModel { total, targets: &targets }))
}
