use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    queries: param!("queries", QueryList(&collections::VIDEO_RENDITIONS, "VideoRenditionsQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: profileId, name, status, output, codec, width, height, videoBitRate, audioBitRate, size, startedAt, endedAt"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/renditions",
    namespace: "videos", name: "listRenditions", sdk: "listRenditions",
    scopes: READ, groups: GROUPS, labels: VIDEO,
    summary: "List renditions",
    description: "/docs/references/videos/list-renditions.md",
    group: "renditions", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(200, "videoRenditionList")],
    serve: Raw(action),
);

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, queries, total } = Params::read(context)?;
    let video = access::video(context, &video_id, false).await?;
    let mut queries = queries.into_inner();
    queries.iter_mut().for_each(|query| listing::each(query, listing::store_bit_rate));
    let db = context.db()?;
    let (renditions, total) = listing::children(&db, &video, crate::RENDITIONS, queries, total, "Rendition").await?;
    model::respond_list(&model::RENDITION, total, &renditions)
}
