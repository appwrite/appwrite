use crate::http::avatars::*;

params! { spec Params {
    param!("code", Field::Browser, "Browser Code."),
    param!("width", Field::Dimension(100), "Image width. Pass an integer between 0 to 2000. Defaults to 100."),
    param!("height", Field::Dimension(100), "Image height. Pass an integer between 0 to 2000. Defaults to 100."),
    param!("quality", Field::Quality, "Image quality. Pass an integer between 0 to 100. Defaults to keep existing image quality."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/avatars/browsers/:code",
    namespace: "avatars", name: "getBrowser", sdk: "getBrowser",
    scopes: &["avatars.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get browser icon",
    description: "/docs/references/avatars/get-browser.md",
    auth: AUTH, method_type: "location", content_type: "image/png",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Php,
);
