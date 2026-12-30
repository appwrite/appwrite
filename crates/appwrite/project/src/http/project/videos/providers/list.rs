use crate::http::project::*;
use appwrite_core::platform::params::StaticQueries;

params! { spec Params {
    param!("queries", StaticQueries("VideoProviders"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, provider, enabled, search"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/videos/providers",
    namespace: "project",
    name: "listVideoProviders", sdk: "listVideoProviders",
    scopes: &["project.videos.drm.providers.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List video providers",
    description: "List the DRM providers connected to the project, which license its protected videos. Credentials are never returned.",
    group: "providers", auth: &["Admin","Key"], preview_only: true,
    params: Params, responses: &[ok!("videoProviderList")],
    serve: Php,
);
