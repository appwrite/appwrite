//! `POST /v1/sites`: `Modules/Sites/Http/Sites/Create.php`.

use appwrite_compute::inputs::{
    Adapter, BuildRuntime, Directory, Flag, Framework, OptionalText, Patterns, Retention, RuntimeSpecification, Scopes,
    SiteBuildSpecification, SiteTimeout,
};
use appwrite_compute::model::{self, SITE};
use appwrite_compute::vcs;
use appwrite_core::database::documents::{sequence_text, strings};
use appwrite_core::database::unique_id;
use appwrite_core::platform::params::{ProjectCustomId, RequiredText};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Error, ErrorType, Result, params, sites};
use utopia_database::{Document, Kind};
use utopia_http::{Method, Response, StatusCode};

use super::{check_adapter, check_connection, check_owner, installation, internal_id, scope_not_held};
use crate::{GROUPS, LABELS};

params! { Params {
    site_id: param!("siteId", ProjectCustomId, "Site ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", RequiredText(128), "Site name. Max length: 128 chars."),
    framework: param!("framework", Framework, "Sites framework."),
    enabled: param!("enabled", Flag(true), "Is site enabled? When set to 'disabled', users cannot access the site but Server SDKs with and API key can still access the site. No data is lost when this is toggled."),
    logging: param!("logging", Flag(true), "Deprecated: on Appwrite Cloud, read code output in runtime logs instead. When disabled, request logs will exclude logs and errors, and site responses will be slightly faster."),
    timeout: param!("timeout", SiteTimeout, "Maximum request time in seconds."),
    install_command: param!("installCommand", OptionalText(8192), "Install Command."),
    build_command: param!("buildCommand", OptionalText(8192), "Build Command."),
    start_command: param!("startCommand", OptionalText(8192), "Custom start command. Leave empty to use default."),
    output_directory: param!("outputDirectory", OptionalText(8192), "Output Directory for site."),
    build_runtime: param!("buildRuntime", BuildRuntime, "Runtime to use during build step."),
    adapter: param!("adapter", Adapter, "Framework adapter defining rendering strategy. Allowed values are: static, ssr"),
    installation_id: param!("installationId", OptionalText(128), "Appwrite Installation ID for VCS (Version Control System) deployment."),
    fallback_file: param!("fallbackFile", OptionalText(255), "Fallback file for single page application sites."),
    provider_repository_id: param!("providerRepositoryId", OptionalText(128), "Repository ID of the repo linked to the site."),
    provider_branch: param!("providerBranch", OptionalText(128), "Production branch for the repo linked to the site."),
    provider_silent_mode: param!("providerSilentMode", Flag(false), "Is the VCS (Version Control System) connection in silent mode for the repo linked to the site? In silent mode, no comments or checks are posted to commits and pull requests."),
    provider_root_directory: param!("providerRootDirectory", Directory, "Path to site code in the linked repo."),
    provider_branches: param!("providerBranches", Patterns, "List of branch name patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all branches."),
    provider_paths: param!("providerPaths", Patterns, "List of file path patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all file changes."),
    build_specification: param!("buildSpecification", SiteBuildSpecification, "Build specification for the site deployments."),
    runtime_specification: param!("runtimeSpecification", RuntimeSpecification, "Runtime specification for the SSR executions."),
    deployment_retention: param!("deploymentRetention", Retention, "Days to keep non-active deployments before deletion. Value 0 keeps all deployments unless the server applies a default retention."),
    scopes: param!("scopes", Scopes, "List of scopes allowed for API key auto-generated for every site build and SSR execution. Maximum of 200 scopes are allowed."),
    description: param!("description", OptionalText(1024), "Optional description for the site."),
    provider_comments: param!("providerComments", Flag(true), "Post a build summary on pull requests for the repo linked to the site. Commit statuses are still reported when disabled. Ignored in silent mode."),
    provider_deployments: param!("providerDeployments", Flag(true), "Deploy every push that matches the branch and path rules for the repo linked to the site. When disabled, deploy manually."),
    provider_statuses: param!("providerStatuses", Flag(true), "Report the build status on each commit for the repo linked to the site. Ignored in silent mode."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/sites",
    namespace: "sites",
    name: "createSite",
    sdk: "create",
    scopes: &["sites.write"],
    event: Some("sites.[siteId].create"),
    audit: Some(Audit { event: "site.create", resource: "site/{response.$id}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{response.$id}", ..LABELS },
    summary: "Create site",
    description: "Create a new site.",
    group: "sites",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "site")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    if !context.may_grant(&params.scopes) {
        return Err(scope_not_held());
    }
    check_adapter(context, &params.framework, &params.adapter)?;
    sites::check_runtime(&params.build_runtime, &context.config().sites_runtimes, context.runtime_stages())?;

    let installation = installation(&context.platform_db()?, &params.installation_id).await?;
    check_owner(context, &installation)?;
    check_connection(&params.provider_repository_id, &params.installation_id, &params.provider_branch)?;
    let connects = !params.provider_repository_id.is_empty();
    if connects {
        crate::http::check_credentials(context, &installation)?;
    }

    let id = if params.site_id == "unique()" { unique_id() } else { params.site_id };
    let search = [&id, &params.name, &params.description, &params.framework].map(String::as_str).join(" ");
    let site = Document::from_pairs([
        ("$id", id.as_str().into()),
        ("enabled", params.enabled.into()),
        ("live", true.into()),
        ("logging", params.logging.into()),
        ("name", params.name.as_str().into()),
        ("description", params.description.as_str().into()),
        ("framework", params.framework.as_str().into()),
        ("deploymentRetention", params.deployment_retention.into()),
        ("deploymentInternalId", "".into()),
        ("deploymentId", "".into()),
        ("timeout", params.timeout.into()),
        ("installCommand", params.install_command.as_str().into()),
        ("buildCommand", params.build_command.as_str().into()),
        ("startCommand", params.start_command.as_str().into()),
        ("outputDirectory", params.output_directory.as_str().into()),
        ("search", search.as_str().into()),
        ("fallbackFile", params.fallback_file.as_str().into()),
        ("installationId", installation.id().into()),
        ("installationInternalId", internal_id(&installation)),
        ("providerRepositoryId", params.provider_repository_id.as_str().into()),
        ("repositoryId", "".into()),
        ("repositoryInternalId", "".into()),
        ("providerBranch", params.provider_branch.as_str().into()),
        ("providerRootDirectory", params.provider_root_directory.as_str().into()),
        ("providerSilentMode", params.provider_silent_mode.into()),
        ("providerComments", params.provider_comments.into()),
        ("providerDeployments", params.provider_deployments.into()),
        ("providerStatuses", params.provider_statuses.into()),
        ("providerBranches", strings(&params.provider_branches)),
        ("providerPaths", strings(&params.provider_paths)),
        ("buildSpecification", params.build_specification.as_str().into()),
        ("runtimeSpecification", params.runtime_specification.as_str().into()),
        ("buildRuntime", params.build_runtime.as_str().into()),
        ("adapter", params.adapter.as_str().into()),
        ("scopes", strings(&params.scopes)),
    ])?;

    let db = context.db()?;
    context.commit();
    let provider = if connects {
        let adapter = vcs::adapter(context, &installation).await?;
        let repository = vcs::repository(adapter.as_ref(), &installation, &params.provider_repository_id).await?;
        Some((adapter, repository))
    } else {
        None
    };
    let mut site = db.create_document("sites", site).await.map_err(|error| {
        if error.is_a(Kind::Duplicate) { Error::new(ErrorType::SiteAlreadyExists) } else { error.into() }
    })?;
    if let Some((adapter, repository)) = provider {
        let id = &params.provider_repository_id;
        let link = match vcs::link(context, adapter.as_ref(), &installation, &site, "site", id, &repository).await {
            Ok(link) => link,
            Err(error) => {
                // Left behind, the site would look connected and refuse the same request when it is tried again.
                db.delete_document_if_sequence("sites", site.id(), &sequence_text(&site)).await?;
                return Err(error);
            }
        };
        let update = Document::from_pairs([
            ("repositoryId", link.id().into()),
            ("repositoryInternalId", sequence_text(&link).as_str().into()),
        ])?;
        site = db.update_document("sites", site.id(), update).await?;
    }
    context.event_param("siteId", site.id());

    let mut response = model::render_one(context.render(), &SITE, &site, context.site_attributes())?;
    response.set_status(StatusCode::CREATED);
    Ok(response)
}
