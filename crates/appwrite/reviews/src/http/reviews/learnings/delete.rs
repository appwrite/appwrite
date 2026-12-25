use crate::http::reviews::GROUPS;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params, route};
use utopia_http::Method;

params! { Params {
    learning_id: param!("learningId", ProjectUid, "Learning ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/reviews/learnings/:learningId",
    namespace: "reviews", name: "deleteReviewLearning", sdk: "deleteLearning",
    scopes: &["reviews.write"], audit: Some(Audit { event: "learning.delete", resource: "learning/{request.learningId}" }), groups: GROUPS, labels: Labels::NONE,
    summary: "Delete learning",
    description: "Delete a learning. Later reviews and answers no longer follow it.",
    group: "learnings", auth: &["Admin", "Key"],
    preview_only: true, content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.db()?;
    let learning = db.get_document("reviewLearnings", &params.learning_id, Vec::new(), false).await?;
    if learning.is_empty() {
        return Err(Error::new(ErrorType::ReviewLearningNotFound));
    }

    ctx.commit();
    db.delete_document("reviewLearnings", learning.id()).await?;

    Ok(ctx.no_content())
}
