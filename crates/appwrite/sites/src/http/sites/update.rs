//! `PUT /v1/sites/:siteId`: `Modules/Sites/Http/Sites/Update.php`.

use appwrite_compute::inputs::{
    Directory, Framework, KeptAdapter, KeptFlag, KeptPatterns, KeptRetention, KeptScopes, KeptSiteTimeout,
    KeptSpecification, KeptText, OptionalText, UpdatedBuildRuntime,
};
use appwrite_compute::model::{self, SITE};
use appwrite_compute::specifications::DEFAULT_SITE_BUILD;
use appwrite_compute::{cache, vcs};
use appwrite_core::database::documents::{Attributes, is_text, resource_internal_id, sequence_text, strings, text};
use appwrite_core::platform::params::{ProjectUid, RequiredText};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Error, Result, params, sites};
use appwrite_executor::Executor;
use appwrite_runtimes::DEFAULT_SPECIFICATION;
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, PermissionType, Query, Value};
use utopia_http::{Method, Response};

use super::{check_adapter, check_connection, check_owner, installation, internal_id, scope_not_held, supports};
use crate::unported::Unported;
use crate::{GROUPS, LABELS};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site ID."),
    name: param!("name", RequiredText(128), "Site name. Max length: 128 chars."),
    framework: param!("framework", Framework, "Sites framework."),
    enabled: param!("enabled", KeptFlag, "Is site enabled? When set to 'disabled', users cannot access the site but Server SDKs with and API key can still access the site. No data is lost when this is toggled."),
    logging: param!("logging", KeptFlag, "Deprecated: on Appwrite Cloud, read code output in runtime logs instead. When disabled, request logs will exclude logs and errors, and site responses will be slightly faster."),
    timeout: param!("timeout", KeptSiteTimeout, "Maximum request time in seconds."),
    install_command: param!("installCommand", KeptText(8192), "Install Command."),
    build_command: param!("buildCommand", KeptText(8192), "Build Command."),
    start_command: param!("startCommand", KeptText(8192), "Custom start command. Leave empty to use default."),
    output_directory: param!("outputDirectory", KeptText(8192), "Output Directory for site."),
    build_runtime: param!("buildRuntime", UpdatedBuildRuntime, "Runtime to use during build step."),
    adapter: param!("adapter", KeptAdapter, "Framework adapter defining rendering strategy. Allowed values are: static, ssr"),
    fallback_file: param!("fallbackFile", KeptText(255), "Fallback file for single page application sites."),
    installation_id: param!("installationId", OptionalText(128), "Appwrite Installation ID for VCS (Version Control System) deployment."),
    provider_repository_id: param!("providerRepositoryId", KeptText(128), "Repository ID of the repo linked to the site."),
    provider_branch: param!("providerBranch", OptionalText(128), "Production branch for the repo linked to the site."),
    provider_silent_mode: param!("providerSilentMode", KeptFlag, "Is the VCS (Version Control System) connection in silent mode for the repo linked to the site? In silent mode, no comments or checks are posted to commits and pull requests."),
    provider_root_directory: param!("providerRootDirectory", Directory, "Path to site code in the linked repo."),
    provider_branches: param!("providerBranches", KeptPatterns, "List of branch name patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all branches."),
    provider_paths: param!("providerPaths", KeptPatterns, "List of file path patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all file changes."),
    build_specification: param!("buildSpecification", KeptSpecification("buildSpecifications"), "Build specification for the site deployments."),
    runtime_specification: param!("runtimeSpecification", KeptSpecification("runtimeSpecifications"), "Runtime specification for the SSR executions."),
    deployment_retention: param!("deploymentRetention", KeptRetention, "Days to keep non-active deployments before deletion. Value 0 keeps all deployments unless the server applies a default retention."),
    scopes: param!("scopes", KeptScopes, "List of scopes allowed for API key auto-generated for every site build and SSR execution. Maximum of 200 scopes are allowed."),
    description: param!("description", KeptText(1024), "Optional description for the site."),
    provider_comments: param!("providerComments", KeptFlag, "Post a build summary on pull requests for the repo linked to the site. Commit statuses are still reported when disabled. Ignored in silent mode."),
    provider_deployments: param!("providerDeployments", KeptFlag, "Deploy every push that matches the branch and path rules for the repo linked to the site. When disabled, deploy manually."),
    provider_statuses: param!("providerStatuses", KeptFlag, "Report the build status on each commit for the repo linked to the site. Ignored in silent mode."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/sites/:siteId",
    namespace: "sites",
    name: "updateSite",
    sdk: "update",
    scopes: &["sites.write"],
    event: Some("sites.[siteId].update"),
    audit: Some(Audit { event: "sites.update", resource: "site/{response.$id}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{response.$id}", ..LABELS },
    summary: "Update site",
    description: "Update site by its unique ID.",
    group: "sites",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(200, "site")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    if let Some(adapter) = &params.adapter {
        check_adapter(context, &params.framework, adapter)?;
    }

    let db = context.db()?;
    let platform_db = context.platform_db()?;
    let site = crate::http::site(&db, &params.site_id).await?;

    // Scopes the site already has stay: only new ones need the key to hold them.
    let held = site.strings("scopes");
    if !context.may_grant(params.scopes.iter().flatten().filter(|scope| !held.contains(scope))) {
        return Err(scope_not_held());
    }

    let given = installation(&platform_db, &params.installation_id).await?;
    let requested = params.provider_repository_id.as_deref().unwrap_or_default();
    check_connection(requested, &params.installation_id, &params.provider_branch)?;

    // Clients send the build runtime again on every save, so only a switch is checked: a site stays
    // editable on a runtime that is no longer enabled or is deprecated. Clients written before a
    // migration send the version it moved the site from.
    let stored_runtime = site.string_or_empty("buildRuntime");
    let build_runtime = if params.build_runtime.is_empty()
        || context.runtime_stages().migrated(&params.build_runtime, &stored_runtime, Timestamp::now())
    {
        stored_runtime.clone()
    } else {
        params.build_runtime.clone()
    };
    let runtime_changed = build_runtime != stored_runtime;
    if runtime_changed {
        sites::check_runtime(&build_runtime, &context.config().sites_runtimes, context.runtime_stages())?;
    }
    check_owner(context, &given)?;

    let connection = connection(&platform_db, &site, given, &params).await?;
    if connection.connects {
        return Err(context.refuse(Unported::RepositoryConnection));
    }
    if connection.moves {
        crate::http::check_credentials(context, &connection.installation)?;
    }

    // Switching images removes the old build cache. Leave the entire update to PHP
    // when this service cannot do that, before disconnecting a repository.
    let stale_image =
        image(&stored_runtime).zip(image(&build_runtime)).filter(|(old, new)| old != new).map(|(old, _)| old);
    if stale_image.is_some()
        && (context.is_shadow()
            || appwrite_core::shadow::dry_run().is_some()
            || !appwrite_core::device::code_configured())
    {
        return Err(context.refuse(Unported::BuildCache));
    }

    let kept = |value: &Option<String>, key: &str, default: &str| {
        value.clone().or_else(|| site.string(key)).unwrap_or_else(|| default.to_owned())
    };
    let flag = |value: Option<bool>, key: &str, default: bool| value.or_else(|| site.boolean(key)).unwrap_or(default);
    let number =
        |value: Option<i64>, key: &str, default: i64| value.or_else(|| stored_number(&site, key)).unwrap_or(default);
    let list = |value: &Option<Vec<String>>, key: &str| strings(&value.clone().unwrap_or_else(|| site.strings(key)));

    let description = kept(&params.description, "description", "");
    let install_command = kept(&params.install_command, "installCommand", "");
    let build_command = kept(&params.build_command, "buildCommand", "");
    let start_command = kept(&params.start_command, "startCommand", "");
    let output_directory = kept(&params.output_directory, "outputDirectory", "");
    let build_specification = kept(&params.build_specification, "buildSpecification", DEFAULT_SITE_BUILD);
    let runtime_specification = kept(&params.runtime_specification, "runtimeSpecification", DEFAULT_SPECIFICATION);
    let logging = flag(params.logging, "logging", true);
    // A kept adapter the framework does not support is cleared, so the next build detects it again.
    let adapter = params.adapter.clone().unwrap_or_else(|| {
        let stored = site.string_or_empty("adapter");
        if supports(context, &params.framework, &stored) { stored } else { String::new() }
    });

    // Whether the active deployment still is what the site would build.
    let live = [
        ("name", &params.name),
        ("buildCommand", &build_command),
        ("installCommand", &install_command),
        ("startCommand", &start_command),
        ("outputDirectory", &output_directory),
        ("providerRootDirectory", &connection.root_directory),
        ("framework", &params.framework),
    ]
    .into_iter()
    .all(|(key, value)| is_text(&site, key, value))
        && !runtime_changed;

    // A runtime starts with its size and logging mode, so a change of either starts a new one.
    let deployment = site.string_or_empty("deploymentId");
    let restart = !deployment.is_empty()
        && (site.string_or_empty("runtimeSpecification") != runtime_specification
            || site.string_or_empty("buildSpecification") != build_specification
            || site.boolean("logging").unwrap_or(true) != logging);
    if restart
        && (context.config().executor_host.is_empty()
            || context.config().executor_secret.expose().is_empty()
            || context.is_shadow()
            || appwrite_core::shadow::dry_run().is_some())
    {
        return Err(context.refuse(Unported::RuntimeRestart));
    }

    context.commit();

    if connection.disconnects {
        disconnect(context, &platform_db, &site).await?;
    }
    if connection.moves {
        // Deployments of a push take their installation from the link, not from the site.
        let installation = &connection.installation;
        let adapter = vcs::adapter(context, installation).await?;
        let repository_id = connection.provider_repository_id.as_deref().unwrap_or_default();
        vcs::repository(adapter.as_ref(), installation, repository_id).await?;
        let update = Document::from_pairs([
            ("installationId", installation.id().into()),
            ("installationInternalId", internal_id(installation)),
        ])?;
        platform_db.update_document("repositories", &connection.repository_id, update).await?;
    }

    if restart {
        let config = context.config();
        Executor::new(config.executor_host.clone(), config.executor_secret.expose().clone())
            .for_request(context.executor_context())
            .delete_runtime(&context.project().id, &deployment)
            .await
            .map_err(|error| Error::internal(error.to_string()))?;
    }

    let search = [&params.site_id, &params.name, &description, &params.framework].map(String::as_str).join(" ");
    let update = Document::from_pairs([
        ("name", params.name.as_str().into()),
        ("description", description.as_str().into()),
        ("framework", params.framework.as_str().into()),
        ("enabled", flag(params.enabled, "enabled", true).into()),
        ("logging", logging.into()),
        ("live", live.into()),
        ("timeout", number(params.timeout, "timeout", 30).into()),
        ("deploymentRetention", number(params.deployment_retention, "deploymentRetention", 0).into()),
        ("installCommand", install_command.as_str().into()),
        ("buildCommand", build_command.as_str().into()),
        ("startCommand", start_command.as_str().into()),
        ("outputDirectory", output_directory.as_str().into()),
        ("installationId", connection.installation.id().into()),
        ("installationInternalId", internal_id(&connection.installation)),
        ("providerRepositoryId", text(connection.provider_repository_id.as_deref())),
        ("repositoryId", connection.repository_id.as_str().into()),
        ("repositoryInternalId", connection.repository_internal_id.as_str().into()),
        ("providerBranch", connection.branch.as_str().into()),
        ("providerRootDirectory", connection.root_directory.as_str().into()),
        ("providerSilentMode", connection.silent_mode.into()),
        ("providerComments", flag(params.provider_comments, "providerComments", true).into()),
        ("providerDeployments", flag(params.provider_deployments, "providerDeployments", true).into()),
        ("providerStatuses", flag(params.provider_statuses, "providerStatuses", true).into()),
        ("providerBranches", list(&params.provider_branches, "providerBranches")),
        ("providerPaths", list(&params.provider_paths, "providerPaths")),
        ("buildSpecification", build_specification.as_str().into()),
        ("runtimeSpecification", runtime_specification.as_str().into()),
        ("search", search.as_str().into()),
        ("buildRuntime", build_runtime.as_str().into()),
        ("adapter", adapter.as_str().into()),
        ("fallbackFile", kept(&params.fallback_file, "fallbackFile", "").as_str().into()),
        ("scopes", list(&params.scopes, "scopes")),
    ])?;
    let site = db.update_document("sites", site.id(), update).await?;
    if let Some(stale) = stale_image {
        cache::delete(context, site.id(), &stale).await;
    }
    context.event_param("siteId", site.id());

    model::render_one(context.render(), &SITE, &site, context.site_attributes())
}

/// The repository a site is linked to once updated.
struct Connection {
    installation: Document,
    provider_repository_id: Option<String>,
    repository_id: String,
    repository_internal_id: String,
    branch: String,
    root_directory: String,
    silent_mode: bool,
    /// The site is linked now, and the update unlinks it.
    disconnects: bool,
    /// The update links a site that is not linked now.
    connects: bool,
    /// The update moves the link to another installation.
    moves: bool,
}

async fn connection(db: &Database, site: &Document, given: Document, params: &Params) -> Result<Connection> {
    let linked = site.string_or_empty("providerRepositoryId");
    let is_linked = !linked.is_empty();
    let requested = params.provider_repository_id.as_deref();
    let connects = !is_linked && requested.is_some_and(|id| !id.is_empty());
    // Unlinking turns silent mode on, so a new link starts without it.
    let silent_mode = params
        .provider_silent_mode
        .unwrap_or_else(|| if connects { false } else { site.boolean("providerSilentMode").unwrap_or(false) });

    let mut connection = Connection {
        installation: given,
        provider_repository_id: params.provider_repository_id.clone(),
        repository_id: site.string_or_empty("repositoryId"),
        repository_internal_id: site.string_or_empty("repositoryInternalId"),
        branch: params.provider_branch.clone(),
        root_directory: params.provider_root_directory.clone(),
        silent_mode,
        disconnects: false,
        connects,
        moves: false,
    };
    if !is_linked {
        return Ok(connection);
    }

    match requested {
        // An update that does not name the repository keeps the link.
        None => {
            connection.provider_repository_id = Some(linked);
            if connection.branch.is_empty() {
                connection.branch = site.string_or_empty("providerBranch");
            }
            if connection.root_directory.is_empty() {
                connection.root_directory = site.string_or_empty("providerRootDirectory");
            }
            connection.installation =
                db.get_document("installations", &site.string_or_empty("installationId"), Vec::new(), false).await?;
        }
        Some("") => {
            return Ok(Connection {
                repository_id: String::new(),
                repository_internal_id: String::new(),
                branch: String::new(),
                root_directory: String::new(),
                silent_mode: true,
                disconnects: true,
                ..connection
            });
        }
        Some(_) => {}
    }

    if let Some(repository_id) = &connection.provider_repository_id
        && !connection.repository_id.is_empty()
        && !connection.installation.is_empty()
    {
        let repository = db.get_document("repositories", &connection.repository_id, Vec::new(), false).await?;
        connection.moves = !repository.is_empty()
            && is_text(&repository, "providerRepositoryId", repository_id)
            && !is_text(&repository, "installationInternalId", &sequence_text(&connection.installation));
    }
    Ok(connection)
}

/// Deletes the links of `site` to its repository.
async fn disconnect(context: &ActionContext<'_>, db: &Database, site: &Document) -> Result<()> {
    let queries = vec![
        Query::equal("projectInternalId", [context.project().sequence.as_str()]),
        resource_internal_id(site),
        Query::equal("resourceType", ["site"]),
        Query::limit(100),
    ];
    for repository in db.find("repositories", queries, PermissionType::Read).await? {
        db.delete_document("repositories", repository.id()).await?;
    }
    Ok(())
}

fn stored_number(site: &Document, key: &str) -> Option<i64> {
    match site.get(key) {
        Some(Value::Int(value)) => Some(*value),
        _ => None,
    }
}

/// The image `runtime` builds in, or `None` for one the catalog does not have.
fn image(runtime: &str) -> Option<String> {
    appwrite_core::runtimes::catalog().find(|entry| entry.id() == runtime).map(|entry| entry.image())
}
