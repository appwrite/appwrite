use appwrite_core::console::providers::Catalog;
use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, StaticQueryList};
use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

#[derive(Clone, Copy)]
struct MissingCatalog;

impl appwrite_core::unported::Reason for MissingCatalog {
    fn name(self) -> &'static str {
        "console-oauth2-catalog-unavailable"
    }

    fn message(self) -> &'static str {
        "The OAuth2 provider catalog is unavailable."
    }
}

params! { Params {
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    queries: param!("queries", StaticQueryList(&collections::CONSOLE_OAUTH2_PROVIDERS, "ConsoleOAuth2ProvidersQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: $id"),
} }
pub const ROUTE: Route = route!(
    Method::GET, "/v1/console/oauth2-providers",
    namespace: "console", name: "listOAuth2Providers", sdk: "listOAuth2Providers",
    scopes: &["public"], groups: &[Group::Api], labels: Labels::NONE,
    summary: "List OAuth2 providers",
    description: "List all OAuth2 providers supported by the Appwrite server, along with the parameters required to configure each provider. The response excludes mock providers but includes sandbox providers.",
    group: "console", auth: &["Admin"], params: Params, responses: &[ok!("consoleOAuth2ProviderList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        total,
        queries,
    } = params;

    let Some(catalog) = Catalog::load().await else {
        return Err(ctx.refuse(MissingCatalog));
    };

    let list = catalog.list(queries, total).await?;

    Ok(ctx.ok(&list))
}
