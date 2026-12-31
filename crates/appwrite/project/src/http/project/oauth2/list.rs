use super::provider::{MissingCatalog, Provider, available, catalog};
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::database::collections::StaticSchema;
use appwrite_core::platform::params::StaticQueryList;
use appwrite_core::platform::{ActionContext, Reply};
use serde::Serialize;
use utopia_database::Attribute;

params! { Params {
    queries: param!("queries", StaticQueryList(&SCHEMA, "OAuth2ProvidersQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: $id, enabled"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/oauth2",
    namespace: "project",
    name: "listProjectOAuth2", sdk: "listOAuth2Providers",
    scopes: &["project.oauth2.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List project OAuth2 providers",
    description: "Get a list of all OAuth2 providers supported by the server, along with the project's configuration for each. Credential fields are write-only and always returned empty.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2ProviderList")],
    serve: Rust(action),
);

const SCHEMA: StaticSchema =
    StaticSchema { collection: "providers", attributes: || vec![Attribute::boolean("enabled")] };

#[derive(Serialize)]
struct ProviderList<'a> {
    total: i64,
    providers: Vec<Provider<'a>>,
}

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        queries,
        total,
    } = params;

    let catalog = catalog().ok_or_else(|| ctx.refuse(MissingCatalog))?;

    let render = ctx.render();
    let providers = catalog
        .iter()
        .filter(|(id, config)| available(id, config))
        .map(|(id, _)| Provider::new(id, &ctx.project().oauth_providers, render))
        .collect();

    let (providers, total) = queries.page(providers, total, Provider::projection).await?;

    Ok(ctx.ok(&ProviderList { total, providers }))
}
