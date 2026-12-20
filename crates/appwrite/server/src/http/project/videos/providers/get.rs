use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/videos/providers/:providerId",
    namespace: "project",
    name: "getVideoProvider", sdk: "getVideoProvider",
    scopes: &["project.videos.drm.providers.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get video provider",
    description: "Get a video DRM provider by its unique ID. Credentials are never returned.",
    group: "providers", auth: &["Admin","Key"],
    params: GetVideoProviderParams, responses: &[ok!("videoProvider")],
    serve: Php,
);
