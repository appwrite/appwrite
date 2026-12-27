use crate::http::reviews::GROUPS;
use crate::model::Review;
use appwrite_core::database::documents;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_http::Method;

params! { Params {
    review_id: param!("reviewId", ProjectUid, "Review ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews/:reviewId",
    namespace: "reviews", name: "getReview", sdk: "get",
    scopes: &["reviews.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get review",
    description: "Get a code review by its unique ID, with the findings it posted.",
    group: "reviews", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[ok!("review")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.db()?;
    let mut review = documents::get::<Review>(&db, "reviews", &params.review_id)
        .await?
        .ok_or_else(|| Error::new(ErrorType::ReviewNotFound))?;

    review.load_findings(&db).await?;

    Ok(ctx.ok(&review))
}
