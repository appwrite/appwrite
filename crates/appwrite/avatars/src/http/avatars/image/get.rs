use utopia_http::{Method, StatusCode};
use utopia_image::OutputFormat;

use appwrite_core::avatars::AvatarRange;
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params, route};

use crate::http::avatars::params::PublicUrl;
use crate::http::avatars::{AUTH, CACHE_CONTROL, FETCHES, GROUPS, LOCATION_AUTH};
use crate::remote::remote;
use crate::render;

params! { Params {
    url: param!("url", PublicUrl(None), "Image URL which you want to crop."),
    width: param!("width", AvatarRange(400, 0, 2000), "Resize preview image width, Pass an integer between 0 to 2000. Defaults to 400."),
    height: param!("height", AvatarRange(400, 0, 2000), "Resize preview image height, Pass an integer between 0 to 2000. Defaults to 400."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/avatars/image",
    namespace: "avatars", name: "getImage", sdk: "getImage",
    scopes: &["avatars.read"], groups: GROUPS, labels: Labels { abuse: FETCHES, cache: true, cache_resource: "avatar/image", ..Labels::NONE },
    summary: "Get image from URL",
    description: "/docs/references/avatars/get-image.md",
    auth: AUTH, method_type: "location", content_type: "image/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { url, width, height } = params;
    let remote = remote()?;
    remote.check(&url).await.map_err(|reason| Error::invalid_param("url", &reason))?;

    let answer = remote.get(&url).await.map_err(|_| Error::new(ErrorType::AvatarRemoteUrlFailed))?;
    if answer.status != StatusCode::OK {
        return Err(Error::new(ErrorType::AvatarImageNotFound));
    }

    let limits = render::limits(ctx);
    let resize = move || render::resize(&answer.body, limits, width, height, OutputFormat::Png, Some(80));
    match utopia_async::spawn_blocking(resize).await {
        Ok(Ok(image)) => Ok(ctx.image("image/png", image, CACHE_CONTROL)),
        _ => Err(Error::new(ErrorType::AvatarImageNotFound)),
    }
}
