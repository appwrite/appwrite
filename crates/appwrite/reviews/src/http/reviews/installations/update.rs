use crate::http::reviews::{GROUPS, PlatformUid};
use crate::model::Installation;
use appwrite_core::database::documents::is_text;
use appwrite_core::platform::params::RequiredBool;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_database::{Document, Value};
use utopia_http::Method;
use utopia_validators::object::Boolean;

params! { Params {
    installation_id: param!("installationId", PlatformUid, "Installation ID."),
    new_repositories: param!("newRepositories", RequiredBool(Boolean::LOOSE), "Turn on code review for repositories added to the installation later."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/reviews/installations/:installationId",
    namespace: "reviews", name: "updateReviewInstallation", sdk: "updateInstallation",
    scopes: &["reviews.write"], audit: Some(Audit { event: "installation.update", resource: "installation/{request.installationId}" }), groups: GROUPS, labels: Labels::NONE,
    summary: "Update installation",
    description: "Choose whether code review is turned on for repositories added to a GitHub installation later. They are reviewed at normal strength, which can be changed per repository. A repository counts as added when it is picked in the installation's settings, or created in an account the installation covers in full. Repositories already in the installation keep their current setting. Reviews are only charged when they run.",
    group: "installations", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[ok!("installation")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    if ctx.config().reviews_secret.expose().is_empty() {
        return Err(Error::with_message(
            ErrorType::GeneralServiceDisabled,
            "Reviews are disabled on this instance. Set _APP_REVIEWS_SECRET and run the review service to enable them.",
        ));
    }

    let platform = ctx.platform_db()?;
    let authorization = platform.authorization();
    let installation =
        authorization.skip(platform.get_document("installations", &params.installation_id, Vec::new(), false)).await?;
    let project = &ctx.project().sequence;
    if installation.is_empty() || project.is_empty() || !is_text(&installation, "projectInternalId", project) {
        return Err(Error::new(ErrorType::InstallationNotFound));
    }
    if !is_text(&installation, "provider", "github") {
        return Err(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            "Code review supports GitHub repositories only.",
        ));
    }

    let mut updates = Document::default();
    updates.put("reviewNewRepositories", Value::Bool(params.new_repositories));
    ctx.commit();
    let updated = authorization.skip(platform.update_document("installations", installation.id(), updates)).await?;

    Ok(ctx.ok(&Installation::from(&updated)))
}
