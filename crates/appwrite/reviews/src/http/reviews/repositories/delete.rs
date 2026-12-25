use crate::http::reviews::{GROUPS, PlatformUid};
use crate::model::Repository;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params, route};
use utopia_http::Method;

params! { Params {
    repository_id: param!("repositoryId", PlatformUid, "Repository ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/reviews/repositories/:repositoryId",
    namespace: "reviews", name: "deleteReviewRepository", sdk: "deleteRepository",
    scopes: &["reviews.write"], audit: Some(Audit { event: "repository.delete", resource: "repository/{request.repositoryId}" }), groups: GROUPS, labels: Labels::NONE,
    summary: "Delete repository",
    description: "Turn off code review for a repository. Its past reviews stay in the project.",
    group: "repositories", auth: &["Admin", "Key"],
    preview_only: true, content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let platform = ctx.platform_db()?;
    let authorization = platform.authorization();
    let row =
        authorization.skip(platform.get_document("repositories", &params.repository_id, Vec::new(), false)).await?;
    if row.is_empty() || !Repository::from(&row).belongs_to(&ctx.project().sequence) {
        return Err(Error::new(ErrorType::RepositoryNotFound));
    }

    ctx.commit();
    authorization.skip(platform.delete_document("repositories", row.id())).await?;

    Ok(ctx.no_content())
}
