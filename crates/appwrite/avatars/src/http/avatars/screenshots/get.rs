use crate::http::avatars::*;

params! { spec Params {
    param!("url", Field::ScreenshotUrl, "Website URL which you want to capture."),
    param!("headers", Field::Headers, "HTTP headers to send with the browser request. Only Accept and Accept-Language are allowed. Defaults to empty."),
    param!("viewportWidth", Field::ViewportWidth, "Browser viewport width. Pass an integer between 1 to 1920. Defaults to 1280."),
    param!("viewportHeight", Field::ViewportHeight, "Browser viewport height. Pass an integer between 1 to 1080. Defaults to 720."),
    param!("scale", Field::Scale, "Browser scale factor. Pass a number between 0.1 to 3. Defaults to 1."),
    param!("theme", Field::Theme, "Browser theme. Pass \"light\" or \"dark\". Defaults to \"light\"."),
    param!("userAgent", Field::UserAgent, "Custom user agent string. Defaults to browser default."),
    param!("fullpage", Field::BrowserFlag, "Capture full page scroll. Pass 0 for viewport only, or 1 for full page. Defaults to 0."),
    param!("locale", Field::Locale, "Browser locale (e.g., \"en-US\", \"fr-FR\"). Defaults to browser default."),
    param!("timezone", Field::Timezone, "IANA timezone identifier (e.g., \"America/New_York\", \"Europe/London\"). Defaults to browser default."),
    param!("latitude", Field::Latitude, "Geolocation latitude. Pass a number between -90 to 90. Defaults to 0."),
    param!("longitude", Field::Longitude, "Geolocation longitude. Pass a number between -180 to 180. Defaults to 0."),
    param!("accuracy", Field::Accuracy, "Geolocation accuracy in meters. Pass a number between 0 to 100000. Defaults to 0."),
    param!("touch", Field::BrowserFlag, "Enable touch support. Pass 0 for no touch, or 1 for touch enabled. Defaults to 0."),
    param!("permissions", Field::Permissions, "Browser permissions to grant. Pass an array of permission names like [\"geolocation\", \"camera\", \"microphone\"]. Defaults to empty."),
    param!("sleep", Field::Sleep, "Wait time in seconds before taking the screenshot. Pass an integer between 0 to 10. Defaults to 0."),
    param!("width", Field::Width, "Output image width. Pass 0 to use original width, or an integer between 1 to 2000. Defaults to 0 (original width)."),
    param!("height", Field::Height, "Output image height. Pass 0 to use original height, or an integer between 1 to 2000. Defaults to 0 (original height)."),
    param!("quality", Field::ScreenshotQuality, "Screenshot quality. Pass an integer between 0 to 100. Defaults to keep existing image quality."),
    param!("output", Field::ImageFormat, "Output format type (jpeg, jpg, png, gif, webp, heic and avif). Pass auto to serve avif or webp when the Accept header of your request supports it, falling back to png."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/avatars/screenshots",
    namespace: "avatars", name: "getScreenshot", sdk: "getScreenshot",
    scopes: &["avatars.read"], groups: GROUPS, labels: SCREENSHOT,
    summary: "Get webpage screenshot",
    description: "/docs/references/avatars/get-screenshot.md",
    auth: AUTH, method_type: "location", content_type: "image/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Php,
);
