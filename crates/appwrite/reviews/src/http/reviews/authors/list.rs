use crate::http::reviews::*;
use crate::report::AuthorList;
use appwrite_core::platform::{ActionContext, Reply};
use appwrite_core::{Result, ok};

params! { Params {
    range: param!("range", ReviewRange, "Date range of the reviews: whole days, today included."),
    repository_id: param!("repositoryId", OptionalUid, "Count only the reviews of this repository."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews/authors",
    namespace: "reviews", name: "listReviewAuthors", sdk: "listAuthors",
    scopes: &["reviews.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List review authors",
    description: "List the authors of the project's reviewed pull requests with how their pull requests fared in review over a range: pull requests and reviews, findings by severity, findings fixed and dismissed, approvals, and the average merge confidence tier. Authors with the most reviewed pull requests come first.",
    group: "authors", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[ok!("reviewAuthorList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        range,
        repository_id,
    } = params;

    let db = ctx.db()?;
    let list = AuthorList::load(&db, range, &repository_id).await?;

    Ok(ctx.ok(&list))
}
