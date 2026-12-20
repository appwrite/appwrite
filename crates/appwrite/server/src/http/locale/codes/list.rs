use appwrite_core::database::collections::LOCALE_CODES;
use appwrite_core::locale::codes;
use appwrite_core::platform::params::{Bool, StaticQueryList};
use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route, unported};
use utopia_http::Method;

params! { Params {
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    queries: param!("queries", StaticQueryList(&LOCALE_CODES, "LocaleCodesQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: code, name"),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/locale/codes",
    namespace: "locale", name: "listCodes", sdk: "listCodes",
    scopes: &["locale.read"], groups: &[Group::Api, Group::Locale], labels: Labels::NONE,
    summary: "List locale codes",
    description: "/docs/references/locale/list-locale-codes.md",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params, responses: &[ok!("localeCodeList")],
    serve: Rust(action),
);

#[derive(Clone, Copy)]
struct MissingCatalog;

impl unported::Reason for MissingCatalog {
    fn name(self) -> &'static str {
        "locale-codes-unavailable"
    }

    fn message(self) -> &'static str {
        "The locale code catalog is unavailable."
    }
}

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        total,
        queries,
    } = params;

    let Some(catalog) = ctx.locale_codes() else {
        return Err(ctx.refuse(MissingCatalog));
    };

    let list = codes::list(catalog, queries, total).await?;

    Ok(ctx.ok(&list))
}
