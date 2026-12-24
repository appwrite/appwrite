use utopia_http::{Method, StatusCode};
use utopia_image::OutputFormat;

use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params, route};

use crate::http::avatars::params::PublicUrl;
use crate::http::avatars::{AUTH, CACHE_CONTROL, FETCHES, GROUPS, LOCATION_AUTH};
use crate::remote::remote;
use crate::{icon, render, svg};

params! { Params {
    url: param!("url", PublicUrl(None), "Website URL which you want to fetch the favicon from."),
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

/// `APP_USERAGENT`.
fn user_agent() -> String {
    let version = utopia_system::env_or("_APP_VERSION", "UNKNOWN");
    let email = utopia_system::env("_APP_EMAIL_SECURITY")
        .or_else(|| utopia_system::env("_APP_SYSTEM_SECURITY_EMAIL_ADDRESS"))
        .unwrap_or_default();
    format!("Appwrite-Server v{version}. Please report abuse at {email}")
}

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { url } = params;
    let remote = remote()?;
    remote.check(&url).await.map_err(|reason| Error::invalid_param("url", &reason))?;

    let unreachable = |_: String| Error::new(ErrorType::AvatarRemoteUrlFailed);
    let user_agent = user_agent();
    // An error page may link an icon too, so its status does not matter.
    let (page, page_url) = remote.follow(&url, &user_agent).await.map_err(unreachable)?;
    let find = move || icon::find(&String::from_utf8_lossy(&page.body), &page_url);
    let icon = utopia_async::spawn_blocking(find).await.map_err(|e| Error::internal(e.to_string()))?;

    let (answer, _) = remote.follow(&icon.url, &user_agent).await.map_err(unreachable)?;
    if answer.status != StatusCode::OK {
        return Err(Error::new(ErrorType::AvatarIconNotFound));
    }
    let data = answer.body;

    if icon.extension == "ico" {
        // Served as it is, unless it is the page a server answers any path with.
        let starts = |prefix: &[u8]| data.get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(prefix));
        if data.is_empty() || data == b"0" || starts(b"<html") || starts(b"<!doc") {
            return Err(Error::with_message(ErrorType::AvatarIconNotFound, "Favicon not found"));
        }
        return Ok(ctx.image("image/x-icon", data, CACHE_CONTROL));
    }
    if icon.extension == "svg" {
        return match utopia_async::spawn_blocking(move || svg::sanitize(&data)).await {
            Ok(Some(svg)) => Ok(ctx.image("image/svg+xml", svg.into_bytes(), CACHE_CONTROL)),
            _ => Err(Error::new(ErrorType::AvatarSvgSanitizationFailed)),
        };
    }
    let limits = render::limits(ctx);
    let resize = move || render::resize(&data, limits, 56, 56, OutputFormat::Png, Some(80));
    match utopia_async::spawn_blocking(resize).await {
        Ok(Ok(image)) => Ok(ctx.image("image/png", image, CACHE_CONTROL)),
        _ => Err(Error::new(ErrorType::AvatarIconNotFound)),
    }
}
