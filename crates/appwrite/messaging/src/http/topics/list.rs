//! `GET /v1/messaging/topics`: `Modules/Messaging/Http/Topics/XList.php`.

use utopia_http::Response;

use appwrite_core::database::collections;
use appwrite_core::database::filters::TOPICS_SUBQUERIES;
use appwrite_core::platform::params::{Bool, QueryList, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::TOPICS_READ;
use crate::model::{Topic, TopicList};

params! { Params {
    queries: param!("queries", QueryList(&collections::TOPICS, "Topics"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, description, emailTotal, smsTotal, pushTotal"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/messaging/topics",
    name: "listTopics",
    scopes: TOPICS_READ,
    resource: "topics",
    summary: "List topics",
    description: "Get a list of all topics from the current Appwrite project.",
    group: "topics",
    params: Params,
    responses: &[ok!("topicList")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let mut queries = params.queries;
    queries.search(&params.search);
    db.authorization().skip(queries.resolve_cursor::<Topic>(&db, "topics", "Topic", |_| true)).await?;
    let (topics, total) = db
        .skip_filters(Some(TOPICS_SUBQUERIES), context.search_page::<Topic>(&db, "topics", queries, params.total))
        .await?;
    Ok(context.ok(&TopicList { total, topics }))
}
