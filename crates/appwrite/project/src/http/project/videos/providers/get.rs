use crate::http::project::*;
use appwrite_core::platform::params::Uid;

params! { spec Params {
    param!("providerId", Uid, "Video DRM provider unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/videos/providers/:providerId",
    namespace: "project",
    name: "getVideoDrmProvider", sdk: "getVideoDrmProvider",
    scopes: &["project.videos.drm.providers.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get video DRM provider",
    description: "Get a video DRM provider by its unique ID. Credentials are never returned.",
    group: "providers", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("videoDrmProvider")],
    serve: Php,
);
