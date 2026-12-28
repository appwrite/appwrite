use crate::http::avatars::{AUTH, DRAWN_CACHE_CONTROL, GROUPS, LOCATION_AUTH};
use crate::render;
use appwrite_core::avatars::{AvatarRange, Background, Unavailable};
use appwrite_core::platform::params::Text;
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, params, route};
use utopia_http::Method;
use utopia_image::OutputFormat;

params! { Params {
    name: param!("name", Text(128, ""), "Full Name. When empty, current user name or email will be used. Max length: 128 chars."),
    width: param!("width", AvatarRange(500, 0, 2000), "Image width. Pass an integer between 0 to 2000. Defaults to 100."),
    height: param!("height", AvatarRange(500, 0, 2000), "Image height. Pass an integer between 0 to 2000. Defaults to 100."),
    background: param!("background", Background, "Changes background color. By default a random color will be picked and stay will persistent to the given name."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/avatars/initials",
    namespace: "avatars", name: "getInitials", sdk: "getInitials",
    scopes: &["avatars.read"], groups: GROUPS, labels: Labels { cache_resource: "avatar/initials", ..Labels::NONE },
    summary: "Get user initials",
    description: "/docs/references/avatars/get-initials.md",
    auth: AUTH, method_type: "location", content_type: "image/png",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        name,
        width,
        height,
        background,
    } = params;

    let label = if name.is_empty() || name == "0" {
        ctx.user().and_then(|user| user.name.as_deref().or(user.email.as_deref())).unwrap_or_default()
    } else {
        &name
    };
    let label = label.to_owned();
    let Some(font) = ctx.avatar_font() else {
        return Err(ctx.refuse(Unavailable));
    };
    let image = utopia_async::spawn_blocking(move || {
        render::initials(render::letters(&label, &font)?, font, width, height, &background)?
            .encode(OutputFormat::Png, None)
    });

    match image.await {
        Ok(Ok(bytes)) => Ok(ctx.image("image/png", bytes, DRAWN_CACHE_CONTROL)),
        _ => Err(ctx.refuse(Unavailable)),
    }
}
