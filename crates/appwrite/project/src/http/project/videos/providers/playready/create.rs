use crate::http::project::*;

params! { spec Params {
    param!("providerId", Field::VideoProviderId, "Video provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Field::VideoProviderName, "Video provider name. Max length: 128 chars."),
    param!("endpoint", Field::Endpoint, "PlayReady licence server URL, carrying the content key as `{key:base64}` or `{key:hex}`. It may also carry `{kid}`, `{kid:base64}` and `{type}`."),
    param!("enabled", Field::VideoProviderEnabled, "Whether the provider licenses protected videos."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/videos/providers/playready",
    namespace: "project",
    name: "createPlayReadyVideoProvider", sdk: "createPlayReadyVideoProvider",
    scopes: &["project.videos.drm.providers.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create PlayReady video provider",
    description: "Connect a PlayReady licence server, so protected videos play in Edge and on Windows, Xbox and smart TVs. Appwrite forwards each device's licence request to the server, and the endpoint hands it the video's key: Appwrite makes every key, so the endpoint has to carry `{key:base64}` or `{key:hex}`. It may also carry `{kid}`, `{kid:base64}` and `{type}`. All are filled in for each request.",
    group: "providers", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "videoProvider")],
    serve: Php,
);
