use crate::http::reviews::GROUPS;
use crate::model::{Review, ReviewList};
use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, QueryList};
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

params! { Params {
    queries: param!("queries", QueryList(&collections::REVIEWS, "ReviewsQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: repositoryId, providerPullRequestId, providerPullRequestAuthor, providerCommitHash, trigger, status, verdict, tier"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews",
    namespace: "reviews", name: "listReviews", sdk: "list",
    scopes: &["reviews.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List reviews",
    description: "List the code reviews of the project. Reviews are returned without their findings, but with how many they posted and the severity of the worst one; get a review to read them. You can use the query params to filter your results.",
    group: "reviews", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[ok!("reviewList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        mut queries,
        total,
    } = params;

    let db = ctx.db()?;

    queries.resolve_cursor::<Review>(&db, "reviews", "Review", |_| true).await?;

    let (mut reviews, total) = queries.find_page::<Review>(&db, "reviews", total).await?;
    Review::count_findings(&db, &mut reviews).await?;

    Ok(ctx.ok(&ReviewList { reviews, total }))
}
