use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/vcs/github/installations/:installationId/detections",
    namespace: "vcs", aliases: &["/v1/vcs/github/installations/:installationId/providerRepositories/:providerRepositoryId/detection"],
    name: "createRepositoryDetection", sdk: "createRepositoryDetection",
    scopes: &["vcs.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create repository detection",
    description: "/docs/references/vcs/create-repository-detection.md",
    group: "repositories", auth: &["Admin"],
    params: Detection, responses: &[ok!("detectionRuntime"), ok!("detectionFramework")],
    serve: Php,
);
