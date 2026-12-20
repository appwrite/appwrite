use super::MissingCatalog;
use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

params! { Params {} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/locale",
    namespace: "locale", name: "get", sdk: "get",
    scopes: &["locale.read"], groups: &[Group::Api, Group::Locale], labels: Labels::NONE,
    summary: "Get user locale",
    description: "/docs/references/locale/get-locale.md",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params, responses: &[ok!("locale")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, _params: Params) -> Result<Reply> {
    let Some(locale) = ctx.user_locale().await else {
        return Err(ctx.refuse(MissingCatalog));
    };

    Ok(ctx.ok(&locale))
}
