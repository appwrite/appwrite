use crate::http::project::*;
use appwrite_core::platform::params::{CustomId, RequiredText};

params! { spec Params {
    param!("providerId", CustomId, "Video DRM provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", RequiredText(128), "Video DRM provider name. Max length: 128 chars."),
    param!("enabled", Field::VideoDrmProviderEnabled, "Whether the provider licenses protected videos."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/videos/providers/clearkey",
    namespace: "project",
    name: "createClearKeyVideoDrmProvider", sdk: "createClearKeyVideoDrmProvider",
    scopes: &["project.videos.drm.providers.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create Clear Key video DRM provider",
    description: "Connect the W3C Clear Key system, which hands keys to the browser in the open. Available in development mode only.",
    group: "providers", auth: &["Admin","Key"], preview_only: true,
    params: Params, responses: &[(201, "videoDrmProvider")],
    serve: Php,
);
