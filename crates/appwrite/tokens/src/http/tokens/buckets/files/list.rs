use crate::http::tokens::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/tokens/buckets/:bucketId/files/:fileId",
    namespace: "tokens", name: "listFileTokens", sdk: "list",
    scopes: &["tokens.read"], groups: GROUPS, labels: Labels { usage_resource: FILE_PATH, ..Labels::NONE },
    summary: "List tokens",
    description: "List all the tokens created for a specific file or bucket. You can use the query params to filter your results.",
    group: "files", auth: AUTH, params: List, responses: &[ok!("resourceTokenList")],
    serve: Ready(action),
);

struct Row(Document);

impl From<&Document> for Row {
    fn from(row: &Document) -> Self {
        Self(row.clone())
    }
}

async fn action(ctx: &mut ActionContext<'_>, params: List) -> Result<Reply> {
    use utopia_database::Query;
    let db = ctx.db()?;
    let source = super::File::load(ctx, &db, &params.bucket_id, &params.file_id).await?;
    let mut queries = params.queries;
    queries.push(Query::equal("resourceType", ["files"]));
    queries.push(Query::equal("resourceInternalId", [source.internal_id()]));
    queries.resolve_cursor::<Row>(&db, COLLECTION, "File token", |_| true).await?;
    let (rows, total) = ctx.search_page::<Row>(&db, COLLECTION, queries, params.total).await?;
    let tokens = rows.iter().map(|row| Token::render(ctx, &row.0)).collect::<Result<Vec<_>>>()?;
    Ok(ctx.ok(&crate::model::TokenList { total, tokens }))
}
