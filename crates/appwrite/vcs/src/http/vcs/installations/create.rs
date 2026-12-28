use crate::http::vcs::*;
use appwrite_core::database::documents::{self, Attributes, is_text};
use appwrite_core::platform::{ActionContext, Reply};
use appwrite_core::{Error, ErrorType, Result};
use sha2::{Digest, Sha256};
use utopia_database::{Document, Kind, Query, Value};

pub const ROUTE: Route = route!(
    Method::POST, "/v1/vcs/installations",
    namespace: "vcs",
    name: "createInstallation", sdk: "createInstallation",
    scopes: &["vcs.write"], groups: GROUPS, labels: super::LABELS,
    summary: "Create installation",
    description: "Connect a GitHub installation that another project in the same organization already has to this project. The provider app is not installed again, so its repository access stays as it is.",
    group: "installations", auth: &["Admin"],
    params: Reuse, responses: &[(201, "installation")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Reuse) -> Result<Reply> {
    let platform = ctx.platform_db()?;
    let source = platform.get_document("installations", &params.installation_id, Vec::new(), false).await?;
    if source.is_empty() || !is_text(&source, "provider", "github") || source.boolean("personal").unwrap_or_default() {
        return Err(Error::new(ErrorType::InstallationNotFound));
    }
    let project = ctx.project();
    let sibling = platform.get_document("projects", &source.string_or_empty("projectId"), Vec::new(), false).await?;
    if sibling.is_empty()
        || !is_text(&sibling, "teamInternalId", &project.team_internal_id)
        || !super::readable(&sibling, &super::roles(ctx))?
    {
        return Err(Error::new(ErrorType::InstallationNotFound));
    }

    let provider_id = source.string_or_empty("providerInstallationId");
    let mut installation = platform
        .find_one(
            "installations",
            vec![
                Query::equal("providerInstallationId", [provider_id.as_str()]),
                Query::equal("projectInternalId", [project.sequence.as_str()]),
                Query::equal("provider", ["github"]),
            ],
        )
        .await?;
    if installation.is_empty() {
        let digest = Sha256::digest(format!("{}:{provider_id}", project.sequence));
        let id = hex::encode(&digest[..16]);
        let permissions =
            appwrite_core::compute::permissions(project.team_id.as_deref().unwrap_or_default(), &project.id);
        let row = Document::from_pairs([
            ("$id", Value::from(id.as_str())),
            ("$permissions", documents::strings(&permissions)),
            ("providerInstallationId", Value::from(provider_id.as_str())),
            ("projectId", Value::from(project.id.as_str())),
            ("projectInternalId", Value::from(project.sequence.as_str())),
            ("provider", Value::from("github")),
            ("organization", Value::from(source.string_or_empty("organization").as_str())),
        ])?;
        ctx.commit();
        installation = match platform.create_document("installations", row).await {
            Ok(document) => document,
            Err(error) if error.is_a(Kind::Duplicate) => {
                platform.get_document("installations", &id, Vec::new(), false).await?
            }
            Err(error) => return Err(error.into()),
        };
    }
    Ok(ctx.created(&super::model::Installation::from(&installation)))
}
