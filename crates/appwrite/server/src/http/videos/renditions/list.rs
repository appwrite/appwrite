use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("queries", StaticQueries("VideoRenditionsQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: profileId, name, status, output, codec, width, height, videoBitRate, audioBitRate, size, startedAt, endedAt"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/renditions",
    namespace: "videos", name: "listRenditions", sdk: "listRenditions",
    scopes: &["videos.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List renditions",
    description: "/docs/references/videos/list-renditions.md",
    group: "renditions", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(200, "videoRenditionList")],
    serve: Php,
);
