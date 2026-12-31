use crate::http::avatars::{AUTH, DRAWN_CACHE_CONTROL, GROUPS, LOCATION_AUTH};
use crate::qr;
use appwrite_core::avatars::{AvatarRange, Unavailable};
use appwrite_core::platform::params::{Bool, RequiredText};
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, params, route};
use utopia_http::Method;

params! { Params {
    text: param!("text", RequiredText(512), "Plain text to be converted to QR code image."),
    size: param!("size", AvatarRange(400, 1, 1000), "QR code size. Pass an integer between 1 to 1000. Defaults to 400."),
    margin: param!("margin", AvatarRange(1, 0, 10), "Margin from edge. Pass an integer between 0 to 10. Defaults to 1."),
    download: param!("download", Bool(false), "Return resulting image with 'Content-Disposition: attachment ' headers for the browser to start downloading it. Pass 0 for no header, or 1 for otherwise. Default value is set to 0."),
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
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        text,
        size,
        margin,
        download,
    } = params;

    let image = utopia_async::spawn_blocking(move || qr::render(&text, size, margin)).await;

    let Ok(Some(bytes)) = image else {
        return Err(ctx.refuse(Unavailable));
    };
    let mut reply = ctx.image("image/png", bytes, DRAWN_CACHE_CONTROL);
    if download {
        reply.set_header("Content-Disposition", r#"attachment; filename="qr.png""#);
    }
    Ok(reply)
}
