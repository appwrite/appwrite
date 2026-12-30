use crate::http::project::*;
use appwrite_core::platform::params::Uid;

params! { spec Params {
    param!("providerId", Uid, "Video provider unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/project/videos/providers/:providerId",
    namespace: "project",
    name: "deleteVideoProvider", sdk: "deleteVideoProvider",
    scopes: &["project.videos.drm.providers.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete video provider",
    description: "Disconnect a video DRM provider and destroy its credentials. Protected videos stay encrypted: their keys are kept, so connecting a provider again licenses them again.",
    group: "providers", auth: &["Admin","Key"], preview_only: true, content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Php,
);
