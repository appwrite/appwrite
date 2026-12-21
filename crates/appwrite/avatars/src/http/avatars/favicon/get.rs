use crate::http::avatars::*;

params! { spec Params {
    param!("url", Field::Url, "Website URL which you want to fetch the favicon from."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/avatars/favicon",
    namespace: "avatars", name: "getFavicon", sdk: "getFavicon",
    scopes: &["avatars.read"], groups: GROUPS, labels: REMOTE_IMAGE,
    summary: "Get favicon",
    description: "/docs/references/avatars/get-favicon.md",
    auth: AUTH, method_type: "location", content_type: "image/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Php,
);
