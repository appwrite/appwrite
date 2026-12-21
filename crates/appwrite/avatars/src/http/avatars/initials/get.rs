use crate::http::avatars::*;

params! { spec Params {
    param!("name", Text(128, ""), "Full Name. When empty, current user name or email will be used. Max length: 128 chars."),
    param!("width", Field::Dimension(500), "Image width. Pass an integer between 0 to 2000. Defaults to 100."),
    param!("height", Field::Dimension(500), "Image height. Pass an integer between 0 to 2000. Defaults to 100."),
    param!("background", Field::Background, "Changes background color. By default a random color will be picked and stay will persistent to the given name."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/avatars/initials",
    namespace: "avatars", name: "getInitials", sdk: "getInitials",
    scopes: &["avatars.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get user initials",
    description: "/docs/references/avatars/get-initials.md",
    auth: AUTH, method_type: "location", content_type: "image/png",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Php,
);
