use serde_json::{Map, Value, json};
use utopia_http::Method;
use utopia_image::OutputFormat;
use utopia_validators::Number;

use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params, route};

use crate::http::avatars::params::{
    Decimal, Headers, ImageFormat, Integer, NEGOTIATED, Permissions, Phrase, PublicUrl, Switch, Theme, Timezone,
};
use crate::http::avatars::{AUTH, CACHE_CONTROL, GROUPS, LOCATION_AUTH};
use crate::remote::remote;
use crate::render;

params! { Params {
    url: param!("url", PublicUrl(Some("https://example.com")), "Website URL which you want to capture."),
    headers: param!("headers", Headers, "HTTP headers to send with the browser request. Only Accept and Accept-Language are allowed. Defaults to empty."),
    viewport_width: param!("viewportWidth", Integer(1280, 1, 1920, "1920"), "Browser viewport width. Pass an integer between 1 to 1920. Defaults to 1280."),
    viewport_height: param!("viewportHeight", Integer(720, 1, 1080, "1080"), "Browser viewport height. Pass an integer between 1 to 1080. Defaults to 720."),
    scale: param!("scale", Decimal(1, Number::Float(0.1), Number::Int(3), "2"), "Browser scale factor. Pass a number between 0.1 to 3. Defaults to 1."),
    theme: param!("theme", Theme, "Browser theme. Pass \"light\" or \"dark\". Defaults to \"light\"."),
    user_agent: param!("userAgent", Phrase(512, "Mozilla/5.0 (iPhone; CPU iPhone OS 14_0 like Mac OS X) AppleWebKit/605.1.15"), "Custom user agent string. Defaults to browser default."),
    fullpage: param!("fullpage", Switch, "Capture full page scroll. Pass 0 for viewport only, or 1 for full page. Defaults to 0."),
    locale: param!("locale", Phrase(10, "en-US"), "Browser locale (e.g., \"en-US\", \"fr-FR\"). Defaults to browser default."),
    timezone: param!("timezone", Timezone, "IANA timezone identifier (e.g., \"America/New_York\", \"Europe/London\"). Defaults to browser default."),
    latitude: param!("latitude", Decimal(0, Number::Int(-90), Number::Int(90), "37.7749"), "Geolocation latitude. Pass a number between -90 to 90. Defaults to 0."),
    longitude: param!("longitude", Decimal(0, Number::Int(-180), Number::Int(180), "-122.4194"), "Geolocation longitude. Pass a number between -180 to 180. Defaults to 0."),
    accuracy: param!("accuracy", Decimal(0, Number::Int(0), Number::Int(100_000), "100"), "Geolocation accuracy in meters. Pass a number between 0 to 100000. Defaults to 0."),
    touch: param!("touch", Switch, "Enable touch support. Pass 0 for no touch, or 1 for touch enabled. Defaults to 0."),
    permissions: param!("permissions", Permissions, "Browser permissions to grant. Pass an array of permission names like [\"geolocation\", \"camera\", \"microphone\"]. Defaults to empty."),
    sleep: param!("sleep", Integer(0, 0, 10, "3"), "Wait time in seconds before taking the screenshot. Pass an integer between 0 to 10. Defaults to 0."),
    width: param!("width", Integer(0, 0, 2000, "800"), "Output image width. Pass 0 to use original width, or an integer between 1 to 2000. Defaults to 0 (original width)."),
    height: param!("height", Integer(0, 0, 2000, "600"), "Output image height. Pass 0 to use original height, or an integer between 1 to 2000. Defaults to 0 (original height)."),
    quality: param!("quality", Integer(-1, -1, 100, "85"), "Screenshot quality. Pass an integer between 0 to 100. Defaults to keep existing image quality."),
    output: param!("output", ImageFormat, "Output format type (jpeg, jpg, png, gif, webp, heic and avif). Pass auto to serve avif or webp when the Accept header of your request supports it, falling back to png."),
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
    remote.check(&params.url).await.map_err(|reason| Error::invalid_param("url", &reason))?;

    let mut config = json!({
        "url": params.url,
        "theme": params.theme,
        "headers": headers(params.headers)?,
        "sleep": params.sleep * 1000,
        "waitUntil": "load",
        "viewport": {"width": params.viewport_width, "height": params.viewport_height},
    });
    if params.scale != 1.0 {
        config["deviceScaleFactor"] = params.scale.into();
    }
    for (key, value) in [("userAgent", params.user_agent), ("locale", params.locale), ("timezoneId", params.timezone)] {
        if !value.is_empty() && value != "0" {
            config[key] = value.into();
        }
    }
    if params.fullpage {
        config["fullPage"] = true.into();
    }
    if params.latitude != 0.0 || params.longitude != 0.0 {
        config["geolocation"] =
            json!({"latitude": params.latitude, "longitude": params.longitude, "accuracy": params.accuracy});
    }
    if params.touch {
        config["hasTouch"] = true.into();
    }
    if params.permissions.as_array().is_some_and(|permissions| !permissions.is_empty()) {
        config["permissions"] = params.permissions;
    }

    let failed = |reason: String| {
        Error::with_message(ErrorType::AvatarRemoteUrlFailed, format!("Screenshot generation failed: {reason}"))
    };
    let screenshot = remote.screenshot(&config).await.map_err(failed)?;

    let (format, mime_type) = match params.output.name.as_str() {
        "jpg" | "jpeg" => (OutputFormat::Jpeg, "image/jpeg"),
        "webp" => (OutputFormat::Webp, "image/webp"),
        "heic" => (OutputFormat::Heic, "image/heic"),
        "avif" => (OutputFormat::Avif, "image/avif"),
        "gif" => (OutputFormat::Gif, "image/gif"),
        _ => (OutputFormat::Png, "image/png"),
    };
    let side = |side: i64| u32::try_from(side).unwrap_or_default();
    let (width, height) = (side(params.width), side(params.height));
    let quality = u8::try_from(params.quality).ok();
    let image = if width > 0 || height > 0 || quality.is_some() || !params.output.name.is_empty() {
        let limits = render::limits(ctx);
        let resize = move || render::resize(&screenshot, limits, width, height, format, quality);
        let resized = utopia_async::spawn_blocking(resize).await.map_err(|e| failed(e.to_string()))?;
        resized.map_err(|e| failed(e.to_string()))?
    } else {
        screenshot.to_vec()
    };

    ctx.metric("avatars.screenshotsGenerated", 1);
    let mut reply = ctx.image(mime_type, image, CACHE_CONTROL);
    if params.output.negotiated {
        reply.add_header("Vary", "Accept");
    }
    Ok(reply)
}
