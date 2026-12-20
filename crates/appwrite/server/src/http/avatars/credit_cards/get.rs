use crate::http::avatars::*;

params! { spec Params {
    param!("code", Field::CreditCard, "Credit Card Code. Possible values: {codes}."),
    param!("width", Field::Dimension(100), "Image width. Pass an integer between 0 to 2000. Defaults to 100."),
    param!("height", Field::Dimension(100), "Image height. Pass an integer between 0 to 2000. Defaults to 100."),
    param!("quality", Field::Quality, "Image quality. Pass an integer between 0 to 100. Defaults to keep existing image quality."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/avatars/credit-cards/:code",
    namespace: "avatars", name: "getCreditCard", sdk: "getCreditCard",
    scopes: &["avatars.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get credit card icon",
    description: "/docs/references/avatars/get-credit-card.md",
    auth: AUTH, method_type: "location", content_type: "image/png",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Php,
);
