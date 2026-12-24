use crate::http::videos::*;

params! { Params {
    queries: param!("queries", QueryList(&collections::VIDEOS, "VideosQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: bucketId, fileId, name, size, format, duration, width, height, videoCodec, videoBitRate, audioCodec, audioBitRate, search"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos",
    namespace: "videos", name: "listVideos", sdk: "list",
    scopes: READ, groups: GROUPS, labels: LABELS,
    summary: "List videos",
    description: "/docs/references/videos/list-videos.md",
    group: "videos", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(200, "videoList")],
    serve: Raw(action),
);

/// A listed video comes with its renditions, without its captions.
async fn action(context: &mut Context) -> Result<Response> {
    let Params { queries, total } = Params::read(context)?;
    let mut queries = queries.into_inner();
    let db = context.db()?;
    let trusted = access::trusted(context);
    let page = listing::page(&db, VIDEOS, &mut queries, total, "Video", |_| true, &["subQueryCaptions"]);
    let (videos, total) = if trusted { db.authorization().skip(page).await? } else { page.await? };
    model::respond_list(&model::VIDEO, total, &videos)
}
