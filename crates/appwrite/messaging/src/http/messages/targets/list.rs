//! `GET /v1/messaging/messages/:messageId/targets`:
//! `Modules/Messaging/Http/Messages/Targets/XList.php`.

use utopia_http::Response;

use appwrite_core::database::collections;
use appwrite_core::database::documents::Target;
use appwrite_core::platform::params::{Bool, ProjectUid, QueryList};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::TargetListModel;
use appwrite_core::{Result, ok, params};

use crate::MESSAGES_READ;
use crate::model::Message;

params! { Params {
    message_id: param!("messageId", ProjectUid, "Message ID."),
    queries: param!("queries", QueryList(&collections::TARGETS, "Targets"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: userId, providerId, identifier, providerType"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/messaging/messages/:messageId/targets",
    name: "listTargets",
    scopes: MESSAGES_READ,
    resource: "messages",
    summary: "List message targets",
    description: "Get a list of the targets associated with a message.",
    group: "messages",
    params: Params,
    responses: &[ok!("targetList")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let message = Message::load(&db, &params.message_id).await?;
    let Some(filter) = message.target_filter() else {
        return Ok(context.ok(&TargetListModel { total: 0, targets: &[] }));
    };
    let mut queries = params.queries;
    queries.push(filter);
    queries.resolve_cursor::<Target>(&db, "targets", "Target", |_| true).await?;
    let (targets, total) = queries.find_page::<Target>(&db, "targets", params.total).await?;
    Ok(context.ok(&TargetListModel { total, targets: &targets }))
}
