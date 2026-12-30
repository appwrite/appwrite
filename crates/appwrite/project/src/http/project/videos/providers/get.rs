use crate::http::project::*;
use appwrite_core::platform::params::Uid;

params! { spec Params {
    param!("providerId", Uid, "Video provider unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/videos/providers/:providerId",
    namespace: "project",
    name: "getVideoProvider", sdk: "getVideoProvider",
    scopes: &["project.videos.drm.providers.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get video provider",
    description: "Get a video DRM provider by its unique ID. Credentials are never returned.",
    group: "providers", auth: &["Admin","Key"], preview_only: true,
    params: Params, responses: &[ok!("videoProvider")],
    serve: Php,
);
