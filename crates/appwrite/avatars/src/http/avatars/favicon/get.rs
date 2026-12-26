use utopia_http::{Method, StatusCode};
use utopia_image::OutputFormat;

use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params, route};

use crate::http::avatars::inputs::PublicUrl;
use crate::http::avatars::{AUTH, CACHE_CONTROL, FETCHES, GROUPS, LOCATION_AUTH};
use crate::icon::Kind;
use crate::remote::remote;
use crate::{icon, render};

params! { Params {
    url: param!("url", PublicUrl, "Website URL which you want to fetch the favicon from."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/avatars/favicon",
    namespace: "avatars", name: "getFavicon", sdk: "getFavicon",
    scopes: &["avatars.read"], groups: GROUPS, labels: Labels { abuse: FETCHES, cache: true, cache_resource: "avatar/favicon", ..Labels::NONE },
    summary: "Get favicon",
    description: "/docs/references/avatars/get-favicon.md",
    auth: AUTH, method_type: "location", content_type: "image/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { url } = params;
    let remote = remote()?;
    let failed = |_| Error::new(ErrorType::AvatarRemoteUrlFailed);
    // An error page may link an icon too, so its status does not matter.
    let (page, page_url) = remote.follow(url.parse().map_err(failed)?).await?;
    let find = move || icon::find(&String::from_utf8_lossy(page.body()), &page_url);
    let icon = utopia_async::spawn_blocking(find).await.map_err(|e| Error::internal(e.to_string()))?;
    let icon = icon.map_err(|_| Error::new(ErrorType::AvatarRemoteUrlFailed))?;

    let (answer, _) = remote.follow(icon.url).await.map_err(|_| Error::new(ErrorType::AvatarRemoteUrlFailed))?;
    if answer.status() != StatusCode::OK {
        return Err(Error::new(ErrorType::AvatarIconNotFound));
    }
    let data = answer.into_body();

    match icon.kind {
        Kind::Ico if is_page(&data) => Err(Error::with_message(ErrorType::AvatarIconNotFound, "Favicon not found")),
        Kind::Ico => Ok(ctx.image("image/x-icon", data, CACHE_CONTROL)),
        Kind::Svg => match utopia_async::spawn_blocking(move || utopia_svg::sanitize(&data)).await {
            Ok(Ok(svg)) => Ok(ctx.image("image/svg+xml", svg, CACHE_CONTROL)),
            _ => Err(Error::new(ErrorType::AvatarSvgSanitizationFailed)),
        },
        Kind::Image => {
            let limits = render::limits(ctx);
            let resize = move || render::resize(&data, limits, 56, 56, OutputFormat::Png, Some(80));
            match utopia_async::spawn_blocking(resize).await {
                Ok(Ok(image)) => Ok(ctx.image("image/png", image, CACHE_CONTROL)),
                _ => Err(Error::new(ErrorType::AvatarIconNotFound)),
            }
        }
    }
}

/// Nothing, or the page a server answers any path with, which would be served as it is.
fn is_page(data: &[u8]) -> bool {
    let starts = |prefix: &[u8]| data.get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(prefix));
    data.is_empty() || data == b"0" || starts(b"<html") || starts(b"<!doc")
}
