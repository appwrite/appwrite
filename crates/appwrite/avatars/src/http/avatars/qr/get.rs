use crate::http::avatars::*;

params! { spec Params {
    param!("text", RequiredText(512), "Plain text to be converted to QR code image."),
    param!("size", Field::Size, "QR code size. Pass an integer between 1 to 1000. Defaults to 400."),
    param!("margin", Field::Margin, "Margin from edge. Pass an integer between 0 to 10. Defaults to 1."),
    param!("download", Bool(false), "Return resulting image with 'Content-Disposition: attachment ' headers for the browser to start downloading it. Pass 0 for no header, or 1 for otherwise. Default value is set to 0."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/avatars/qr",
    namespace: "avatars", name: "getQR", sdk: "getQR",
    scopes: &["avatars.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get QR code",
    description: "/docs/references/avatars/get-qr.md",
    auth: AUTH, method_type: "location", content_type: "image/png",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Php,
);
