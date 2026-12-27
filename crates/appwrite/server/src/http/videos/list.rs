use crate::http::videos::*;

params! { spec Params {
    param!("queries", StaticQueries("VideosQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: bucketId, fileId, name, size, format, duration, width, height, videoCodec, videoBitRate, audioCodec, audioBitRate, search"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos",
    namespace: "videos", name: "listVideos", sdk: "list",
    scopes: &["videos.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List videos",
    description: "/docs/references/videos/list-videos.md",
    group: "videos", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(200, "videoList")],
    serve: Php,
);
