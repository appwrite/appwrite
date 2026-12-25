use crate::http::reviews::{GROUPS, PlatformUid, Strength};
use crate::model::Repository;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_database::Document;
use utopia_http::Method;

params! { Params {
    repository_id: param!("repositoryId", PlatformUid, "Repository ID."),
    strength: param!("strength", Strength, "How hard pull requests are reviewed. Possible values: basic, normal, expert."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/reviews/repositories/:repositoryId/strength",
    namespace: "reviews", name: "updateReviewRepositoryStrength", sdk: "updateRepositoryStrength",
    scopes: &["reviews.write"], audit: Some(Audit { event: "repository.update", resource: "repository/{request.repositoryId}" }), groups: GROUPS, labels: Labels::NONE,
    summary: "Update repository strength",
    description: "Change how hard a repository's pull requests are reviewed, and what each review costs. basic reviews with cheaper models and reads the code only, normal is the default, expert reviews with stronger models and subagents. Reviews already queued keep the strength they were queued at.",
    group: "repositories", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[ok!("reviewRepository")],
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

    let mut updates = Document::default();
    updates.put("strength", params.strength.as_str().into());
    ctx.commit();
    let updated = authorization.skip(platform.update_document("repositories", row.id(), updates)).await?;

    Ok(ctx.ok(&Repository::from(&updated)))
}
