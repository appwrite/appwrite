//! `GET /v1/messaging/messages`: `Modules/Messaging/Http/Messages/XList.php`.

use utopia_http::Response;

use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, QueryList, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::MESSAGES_READ;
use crate::model::{Message, MessageList};

params! { Params {
    queries: param!("queries", QueryList(&collections::MESSAGES, "Messages"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: scheduledAt, deliveredAt, deliveredTotal, status, description, providerType, users, targets"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/messaging/messages",
    name: "listMessages",
    scopes: MESSAGES_READ,
    resource: "messages",
    summary: "List messages",
    description: "Get a list of all messages from the current Appwrite project.",
    group: "messages",
    params: Params,
    responses: &[ok!("messageList")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let mut queries = params.queries;
    queries.search(&params.search);
    let list = context.observe_compute_list(&db);
    db.authorization().skip(queries.resolve_cursor::<Message>(&db, "messages", "Message", |_| true)).await?;
    let (messages, total) = context.search_page::<Message>(&db, "messages", queries, params.total).await?;
    drop(list);
    let messages = messages.into_iter().map(|message| message.for_reader(context)).collect::<Result<_>>()?;
    Ok(context.ok(&MessageList { total, messages }))
}
