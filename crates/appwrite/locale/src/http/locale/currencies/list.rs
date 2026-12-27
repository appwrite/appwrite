use crate::http::locale::MissingCatalog;
use appwrite_core::database::collections::CURRENCIES;
use appwrite_core::locale::currencies;
use appwrite_core::platform::params::{Bool, StaticQueryList};
use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

params! { Params {
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    queries: param!("queries", StaticQueryList(&CURRENCIES, "CurrenciesQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: symbol, name, symbolNative, decimalDigits, rounding, code, namePlural"),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/locale/currencies",
    namespace: "locale", name: "listCurrencies", sdk: "listCurrencies",
    scopes: &["locale.read"], groups: &[Group::Api, Group::Locale], labels: Labels::NONE,
    summary: "List currencies",
    description: "/docs/references/locale/list-currencies.md",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params, responses: &[ok!("currencyList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        total,
        queries,
    } = params;

    let Some(catalog) = ctx.locale_currencies() else {
        return Err(ctx.refuse(MissingCatalog));
    };

    let list = currencies::list(catalog, queries, total).await?;

    Ok(ctx.ok(&list))
}
