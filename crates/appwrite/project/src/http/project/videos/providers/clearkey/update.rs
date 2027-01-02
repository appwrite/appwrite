use crate::http::project::inputs::UpdatedText;
use crate::http::project::*;
use appwrite_core::platform::params::Uid;

params! { spec Params {
    param!("providerId", Uid, "Video DRM provider unique ID."),
    param!("name", UpdatedText(128, 1), "Video DRM provider name. Max length: 128 chars."),
    param!("enabled", Field::NullableFlag, "Whether the provider licenses protected videos."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/videos/providers/clearkey/:providerId",
    namespace: "project",
    name: "updateClearKeyVideoDrmProvider", sdk: "updateClearKeyVideoDrmProvider",
    scopes: &["project.videos.drm.providers.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update Clear Key video DRM provider",
    description: "Update a Clear Key video DRM provider. Available in development mode only.",
    group: "providers", auth: &["Admin","Key"], preview_only: true,
    params: Params, responses: &[ok!("videoDrmProvider")],
    serve: Php,
);
