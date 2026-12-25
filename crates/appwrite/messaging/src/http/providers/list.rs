//! `GET /v1/messaging/providers`: `Modules/Messaging/Http/Providers/XList.php`.

use utopia_http::Response;

use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, QueryList, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::PROVIDERS_READ;
use crate::model::{Provider, ProviderList};

params! { Params {
    queries: param!("queries", QueryList(&collections::PROVIDERS, "Providers"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, provider, type, enabled"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/messaging/providers",
    name: "listProviders",
    scopes: PROVIDERS_READ,
    resource: "providers",
    summary: "List providers",
    description: "Get a list of all providers from the current Appwrite project.",
    group: "providers",
    params: Params,
    responses: &[ok!("providerList")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let mut queries = params.queries;
    queries.search(&params.search);
    db.authorization().skip(queries.resolve_cursor::<Provider>(&db, "providers", "Provider", |_| true)).await?;
    let (providers, total) = context.search_page::<Provider>(&db, "providers", queries, params.total).await?;
    Ok(context.ok(&ProviderList { total, providers }))
}
