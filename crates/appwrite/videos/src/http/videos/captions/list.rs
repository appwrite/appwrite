use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    queries: param!("queries", QueryList(&collections::VIDEO_CAPTIONS, "VideoCaptionsQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, language, default, status, size, bucketId, fileId"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/captions",
    namespace: "videos", name: "listCaptions", sdk: "listCaptions",
    scopes: READ, groups: GROUPS, labels: VIDEO,
    summary: "List captions",
    description: "/docs/references/videos/list-captions.md",
    group: "captions", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(200, "videoCaptionList")],
    serve: Raw(action),
);

/// The API calls `language` what the row calls `code`.
fn store_language(query: &mut utopia_query::Query) {
    if query.attribute() == "language" {
        query.set_attribute("code");
    }
}

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, queries, total } = Params::read(context)?;
    let video = access::video(context, &video_id, false).await?;
    let mut queries = queries.into_inner();
    queries.iter_mut().for_each(|query| listing::each(query, store_language));
    let db = context.db()?;
    let (captions, total) = listing::children(&db, &video, crate::CAPTIONS, queries, total, "Caption").await?;
    model::respond_list(&model::CAPTION, total, &captions)
}
