//! `GET /v1/users/:userId/targets`: `Modules/Users/Http/Users/Targets/XList.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::collections;
use appwrite_core::database::documents::Target;
use appwrite_core::platform::params::{Bool, QueryList, Uid};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::TargetListModel;
use appwrite_core::{ok, params};

use crate::READ;
use crate::base;

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    queries: param!("queries", QueryList(&collections::TARGETS, "Targets"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: userId, providerId, identifier, providerType"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/targets",
    name: "listUserTargets",
    sdk: "listTargets",
    scopes: READ,
    summary: "List user targets",
    description: "List the messaging targets that are associated with a user.",
    group: "targets",
    auth: &["Key", "Admin"],
    params: Params,
    responses: &[ok!("targetList")],
    serve: Rust(action)
);

/// `GET /v1/users/:userId/targets`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_user(&db, &params.user_id).await?;
    let mut queries = params.queries;
    queries.push(user.target_filter());
    queries.resolve_cursor::<Target>(&db, "targets", "Target", |_| true).await?;
    let (targets, total) = queries.find_page::<Target>(&db, "targets", params.total).await?;
    Ok(context.ok(&TargetListModel { total, targets: &targets }))
}
