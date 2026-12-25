use serde_json::{Map, Value};
use utopia_http::Method;
use utopia_image::OutputFormat;
use utopia_validators::Number;

use appwrite_core::avatars::{AvatarRange, Quality};
use appwrite_core::platform::params::{Bool, Text};
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Reply, Route};
use appwrite_core::response_cache::NEGOTIATED;
use appwrite_core::{Error, ErrorType, Result, params, route};

use crate::http::avatars::inputs::{Decimal, Format, Headers, ImageFormat, Permissions, PublicUrl, Theme, Timezone};
use crate::http::avatars::{AUTH, CACHE_CONTROL, GROUPS, LOCATION_AUTH};
use crate::remote::{Geolocation, Screenshot, Viewport, remote};
use crate::render;

params! { Params {
    url: param!("url", PublicUrl, "Website URL which you want to capture.", example: "https://example.com"),
    headers: param!("headers", Headers, "HTTP headers to send with the browser request. Only Accept and Accept-Language are allowed. Defaults to empty.", example: "{\"Accept-Language\":\"en-US,en;q=0.9\"}"),
    viewport_width: param!("viewportWidth", AvatarRange(1280, 1, 1920), "Browser viewport width. Pass an integer between 1 to 1920. Defaults to 1280.", example: "1920"),
    viewport_height: param!("viewportHeight", AvatarRange(720, 1, 1080), "Browser viewport height. Pass an integer between 1 to 1080. Defaults to 720.", example: "1080"),
    scale: param!("scale", Decimal(1, Number::Float(0.1), Number::Int(3)), "Browser scale factor. Pass a number between 0.1 to 3. Defaults to 1.", example: "2"),
    theme: param!("theme", Theme, "Browser theme. Pass \"light\" or \"dark\". Defaults to \"light\".", example: "dark"),
    user_agent: param!("userAgent", Text(512, ""), "Custom user agent string. Defaults to browser default.", example: "Mozilla/5.0 (iPhone; CPU iPhone OS 14_0 like Mac OS X) AppleWebKit/605.1.15"),
    fullpage: param!("fullpage", Bool(false), "Capture full page scroll. Pass 0 for viewport only, or 1 for full page. Defaults to 0.", example: "true"),
    locale: param!("locale", Text(10, ""), "Browser locale (e.g., \"en-US\", \"fr-FR\"). Defaults to browser default.", example: "en-US"),
    timezone: param!("timezone", Timezone, "IANA timezone identifier (e.g., \"America/New_York\", \"Europe/London\"). Defaults to browser default.", example: "America/New_York"),
    latitude: param!("latitude", Decimal(0, Number::Int(-90), Number::Int(90)), "Geolocation latitude. Pass a number between -90 to 90. Defaults to 0.", example: "37.7749"),
    longitude: param!("longitude", Decimal(0, Number::Int(-180), Number::Int(180)), "Geolocation longitude. Pass a number between -180 to 180. Defaults to 0.", example: "-122.4194"),
    accuracy: param!("accuracy", Decimal(0, Number::Int(0), Number::Int(100_000)), "Geolocation accuracy in meters. Pass a number between 0 to 100000. Defaults to 0.", example: "100"),
    touch: param!("touch", Bool(false), "Enable touch support. Pass 0 for no touch, or 1 for touch enabled. Defaults to 0.", example: "true"),
    permissions: param!("permissions", Permissions, "Browser permissions to grant. Pass an array of permission names like [\"geolocation\", \"camera\", \"microphone\"]. Defaults to empty.", example: "[\"geolocation\",\"notifications\"]"),
    sleep: param!("sleep", AvatarRange(0, 0, 10), "Wait time in seconds before taking the screenshot. Pass an integer between 0 to 10. Defaults to 0.", example: "3"),
    width: param!("width", AvatarRange(0, 0, 2000), "Output image width. Pass 0 to use original width, or an integer between 1 to 2000. Defaults to 0 (original width).", example: "800"),
    height: param!("height", AvatarRange(0, 0, 2000), "Output image height. Pass 0 to use original height, or an integer between 1 to 2000. Defaults to 0 (original height).", example: "600"),
    quality: param!("quality", Quality, "Screenshot quality. Pass an integer between 0 to 100. Defaults to keep existing image quality.", example: "85"),
    output: param!("output", ImageFormat, "Output format type (jpeg, jpg, png, gif, webp, heic and avif). Pass auto to serve avif or webp when the Accept header of your request supports it, falling back to png.", example: "jpeg"),
} }

const SCREENSHOT: Labels = Labels {
    abuse: &[Limit::attempts(&[Part::Url, Part::Ip], 60, 3600)],
    cache: true,
    cache_resource: "avatar/screenshot",
    cache_negotiate: &[("output", NEGOTIATED)],
    ..Labels::NONE
};

pub const ROUTE: Route = route!(
    Method::GET, "/v1/avatars/screenshots",
    namespace: "avatars", name: "getScreenshot", sdk: "getScreenshot",
    scopes: &["avatars.read"], groups: GROUPS, labels: SCREENSHOT,
    summary: "Get webpage screenshot",
    description: "/docs/references/avatars/get-screenshot.md",
    auth: AUTH, method_type: "location", content_type: "image/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Rust(action),
);

/// The headers a caller may set. The browser resolves the page's host itself, so a page could
/// turn out to be an internal service: only content negotiation is forwarded, never a header that
/// could unlock one. Keeping the browser from internal addresses is its own destination policy.
fn headers(headers: Vec<(String, Value)>) -> Result<Map<String, Value>> {
    const MAX_LENGTH: usize = 512;
    let refused = |reason: String| Error::with_message(ErrorType::GeneralArgumentInvalid, reason);
    for (key, value) in &headers {
        if !matches!(key.to_ascii_lowercase().as_str(), "accept" | "accept-language") {
            let allowed = "Allowed headers: Accept, Accept-Language.";
            return Err(refused(format!("Header '{key}' is not allowed. {allowed}")));
        }
        let printable = |value: &str| {
            !value.is_empty() && value.len() <= MAX_LENGTH && value.bytes().all(|byte| matches!(byte, b' '..=b'~'))
        };
        if !value.as_str().is_some_and(printable) {
            return Err(refused(format!(
                "Header '{key}' must be a non-empty printable ASCII string of at most {MAX_LENGTH} characters."
            )));
        }
    }
    Ok(headers.into_iter().collect())
}

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let remote = remote()?;
    remote.check(&params.url).await?;

    let given = |value: String| Some(value).filter(|value| !value.is_empty() && value != "0");
    let located = params.latitude != 0.0 || params.longitude != 0.0;
    let screenshot = Screenshot {
        url: params.url,
        theme: params.theme,
        headers: headers(params.headers)?,
        sleep: params.sleep * 1000,
        wait_until: "load",
        viewport: Viewport { width: params.viewport_width, height: params.viewport_height },
        device_scale_factor: Some(params.scale).filter(|scale| *scale != 1.0),
        user_agent: given(params.user_agent),
        locale: given(params.locale),
        timezone_id: given(params.timezone),
        full_page: params.fullpage.then_some(true),
        geolocation: located.then_some(Geolocation {
            latitude: params.latitude,
            longitude: params.longitude,
            accuracy: params.accuracy,
        }),
        has_touch: params.touch.then_some(true),
        permissions: params.permissions,
    };
    let mut image = remote.screenshot(&screenshot).await.map_err(failed)?;

    let (width, height, quality) = (params.width, params.height, params.quality);
    let Format { output, negotiated } = params.output;
    let format = output.unwrap_or(OutputFormat::Png);
    if width > 0 || height > 0 || quality.is_some() || output.is_some() {
        let limits = render::limits(ctx);
        let resize = move || render::resize(&image, limits, width, height, format, quality);
        image = utopia_async::spawn_blocking(resize).await.map_err(failed)?.map_err(failed)?.into();
    }

    ctx.metric("avatars.screenshotsGenerated", 1);
    let mut reply = ctx.image(format.mime_type(), image, CACHE_CONTROL);
    if negotiated {
        reply.add_header("Vary", "Accept");
    }
    Ok(reply)
}

fn failed(reason: impl std::fmt::Display) -> Error {
    Error::with_message(ErrorType::AvatarRemoteUrlFailed, format!("Screenshot generation failed: {reason}"))
}
