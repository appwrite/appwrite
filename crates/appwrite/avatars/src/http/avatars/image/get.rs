use crate::http::avatars::*;

params! { spec Params {
    param!("url", Field::Url, "Image URL which you want to crop."),
    param!("width", Field::Dimension(400), "Resize preview image width, Pass an integer between 0 to 2000. Defaults to 400."),
    param!("height", Field::Dimension(400), "Resize preview image height, Pass an integer between 0 to 2000. Defaults to 400."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/avatars/image",
    namespace: "avatars", name: "getImage", sdk: "getImage",
    scopes: &["avatars.read"], groups: GROUPS, labels: REMOTE_IMAGE,
    summary: "Get image from URL",
    description: "/docs/references/avatars/get-image.md",
    auth: AUTH, method_type: "location", content_type: "image/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Php,
);
