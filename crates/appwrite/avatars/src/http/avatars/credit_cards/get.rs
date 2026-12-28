use crate::http::avatars::{AUTH, GROUPS, LOCATION_AUTH};
use crate::render;
use appwrite_core::avatars::{AvatarRange, Code, Quality, Set};
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, params, route};
use utopia_http::Method;

params! { Params {
    code: param!("code", Code(Set::CreditCard), "Credit Card Code. Possible values: {codes}."),
    width: param!("width", AvatarRange(100, 0, 2000), "Image width. Pass an integer between 0 to 2000. Defaults to 100."),
    height: param!("height", AvatarRange(100, 0, 2000), "Image height. Pass an integer between 0 to 2000. Defaults to 100."),
    quality: param!("quality", Quality, "Image quality. Pass an integer between 0 to 100. Defaults to keep existing image quality."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/avatars/credit-cards/:code",
    namespace: "avatars", name: "getCreditCard", sdk: "getCreditCard",
    scopes: &["avatars.read"], groups: GROUPS,
    labels: Labels { cache: true, cache_resource: "avatar/credit-card", ..Labels::NONE },
    summary: "Get credit card icon",
    description: "/docs/references/avatars/get-credit-card.md",
    auth: AUTH, method_type: "location", content_type: "image/png",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        code,
        width,
        height,
        quality,
    } = params;

    render::png(ctx, code, width, height, quality).await
}
