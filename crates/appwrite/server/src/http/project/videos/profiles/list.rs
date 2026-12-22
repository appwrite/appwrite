use crate::http::project::*;

params! { spec Params {
    param!("queries", Field::Profiles, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, codec, width, height, videoBitRate, audioBitRate, search"),
    param!("total", Field::Total, "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/videos/profiles",
    namespace: "project", aliases: &["/v1/projects/:projectId/videos/profiles"],
    name: "listVideoProfiles", sdk: "listVideoProfiles",
    scopes: &["project.videos.profiles.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List video profiles",
    description: "/docs/references/project/list-video-profiles.md",
    group: "profiles", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("videoProfileList")],
    serve: Php,
);
