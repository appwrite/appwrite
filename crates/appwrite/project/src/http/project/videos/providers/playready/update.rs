use crate::http::project::inputs::UpdatedText;
use crate::http::project::*;
use appwrite_core::platform::params::Uid;

params! { spec Params {
    param!("providerId", Uid, "Video provider unique ID."),
    param!("name", UpdatedText(128, 1), "Video provider name. Max length: 128 chars."),
    param!("endpoint", Field::UpdatedEndpoint, "PlayReady licence server URL, carrying the content key as `{key:base64}` or `{key:hex}`. It may also carry `{kid}`, `{kid:base64}` and `{type}`. Pass an empty string to clear it."),
    param!("enabled", Field::NullableFlag, "Whether the provider licenses protected videos."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/videos/providers/playready/:providerId",
    namespace: "project",
    name: "updatePlayReadyVideoProvider", sdk: "updatePlayReadyVideoProvider",
    scopes: &["project.videos.drm.providers.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update PlayReady video provider",
    description: "Update a PlayReady video provider. Leave out what should stay as it is.",
    group: "providers", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("videoProvider")],
    serve: Php,
);
