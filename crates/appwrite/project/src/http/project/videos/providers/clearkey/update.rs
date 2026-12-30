use crate::http::project::inputs::UpdatedText;
use crate::http::project::*;
use appwrite_core::platform::params::Uid;

params! { spec Params {
    param!("providerId", Uid, "Video provider unique ID."),
    param!("name", UpdatedText(128, 1), "Video provider name. Max length: 128 chars."),
    param!("enabled", Field::NullableFlag, "Whether the provider licenses protected videos."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/videos/providers/clearkey/:providerId",
    namespace: "project",
    name: "updateClearKeyVideoProvider", sdk: "updateClearKeyVideoProvider",
    scopes: &["project.videos.drm.providers.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update Clear Key video provider",
    description: "Update a Clear Key video provider. Available in development mode only.",
    group: "providers", auth: &["Admin","Key"], preview_only: true,
    params: Params, responses: &[ok!("videoProvider")],
    serve: Php,
);
