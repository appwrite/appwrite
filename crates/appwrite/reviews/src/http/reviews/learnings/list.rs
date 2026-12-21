use crate::http::reviews::GROUPS;
use crate::model::{Learning, LearningList};
use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, QueryList};
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

params! { Params {
    queries: param!("queries", QueryList(&collections::REVIEW_LEARNINGS, "ReviewLearningsQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: repositoryId, author"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews/learnings",
    namespace: "reviews", name: "listReviewLearnings", sdk: "listLearnings",
    scopes: &["reviews.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List learnings",
    description: "List what the reviewer was asked to remember in conversations on GitHub. Later reviews and answers of the repository follow them. You can use the query params to filter your results.",
    group: "learnings", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[ok!("reviewLearningList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        mut queries,
        total,
    } = params;

    let db = ctx.db()?;

    queries.resolve_cursor::<Learning>(&db, "reviewLearnings", "Learning", |_| true).await?;

    let (learnings, total) = queries.find_page::<Learning>(&db, "reviewLearnings", total).await?;

    Ok(ctx.ok(&LearningList { learnings, total }))
}
