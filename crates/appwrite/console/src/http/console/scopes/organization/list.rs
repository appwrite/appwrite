use crate::http::console::scopes::MissingCatalog;
use appwrite_core::console;
use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, StaticQueryList};
use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

params! { Params {
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    queries: param!("queries", StaticQueryList(&collections::CONSOLE_SCOPES, "ScopesQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: description, category, deprecated"),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/console/scopes/organization",
    namespace: "console", name: "listConsoleOrganizationScopes", sdk: "listOrganizationScopes",
    scopes: &["public"], groups: &[Group::Api], labels: Labels::NONE,
    summary: "List organization scopes",
    description: "List all scopes available for organization API keys, along with a description for each scope.",
    group: "console", auth: &["Admin"], params: Params, responses: &[ok!("consoleKeyScopeList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        total,
        queries,
    } = params;

    let Some(catalog) = ctx.organization_scopes() else {
        return Err(ctx.refuse(MissingCatalog));
    };

    let list = console::list(catalog, queries, total).await?;

    Ok(ctx.ok(&list))
}
