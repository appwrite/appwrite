use crate::http::reviews::*;
use crate::report::CategoryList;
use appwrite_core::platform::{ActionContext, Reply};
use appwrite_core::{Result, ok};

params! { Params {
    range: param!("range", ReviewRange, "Date range of the reviews: whole days, today included."),
    repository_id: param!("repositoryId", OptionalUid, "Count only the reviews of this repository."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews/categories",
    namespace: "reviews", name: "listReviewCategories", sdk: "listCategories",
    scopes: &["reviews.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List review categories",
    description: "List the categories of the findings posted on the project's pull requests over a range, with how many were fixed and how many were dismissed without a change. Categories with the most dismissed findings come first.",
    group: "categories", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[ok!("reviewCategoryList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        range,
        repository_id,
    } = params;

    let db = ctx.db()?;
    let list = CategoryList::load(&db, range, &repository_id).await?;

    Ok(ctx.ok(&list))
}
