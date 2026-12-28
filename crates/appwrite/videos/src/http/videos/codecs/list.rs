use crate::http::videos::*;

params! { Params {
    queries: param!("queries", StaticQueryList(&collections::VIDEO_CODECS, "VideoCodecsQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, outputs"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/codecs",
    namespace: "videos", name: "listCodecs", sdk: "listCodecs",
    scopes: READ, groups: GROUPS, labels: LABELS,
    summary: "List video codecs",
    description: "/docs/references/videos/list-codecs.md",
    group: "codecs", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(200, "videoCodecList")],
    serve: Raw(action),
);

async fn action(context: &mut Context) -> Result<Response> {
    let Params { queries, total } = Params::read(context)?;
    let (codecs, total) = queries.find_page::<listing::Row>(codec::documents(), total).await?;
    let codecs: Vec<Document> = codecs.into_iter().map(|listing::Row(codec)| codec).collect();
    model::respond_list(&model::CODEC, total, &codecs)
}
