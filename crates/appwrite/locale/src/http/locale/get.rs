use appwrite_core::platform::{Group, Labels, Route};
use appwrite_core::{ok, params, route};
use utopia_http::Method;

params! { spec Get {} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/locale",
    namespace: "locale", name: "get", sdk: "get",
    scopes: &["locale.read"], groups: &[Group::Api, Group::Locale], labels: Labels::NONE,
    summary: "Get user locale",
    description: "/docs/references/locale/get-locale.md",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Get, responses: &[ok!("locale")],
    serve: Php,
);
