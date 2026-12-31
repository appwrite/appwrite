use super::inputs::{
    Cron, Directory, Duration, Flag, Framework, OptionalText, Runtime, Specification, StringList, TemplateText,
};
use super::schedule::Schedule;
use super::selection::{self, Selection};
use appwrite_core::config::env_int;
use appwrite_core::platform::params::{ProjectCustomId, RequiredText};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response, StatusCode};

use crate::{GROUPS, LABELS};

params! { Params {
    function_id: param!("functionId", ProjectCustomId, "Function ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", RequiredText(128), "Function name. Max length: 128 chars."),
    runtime: param!("runtime", Runtime::Create, "Execution runtime."),
    execute: param!("execute", StringList::Execute, "An array of role strings with execution permissions. By default no user is granted with any execute permissions. [learn more about roles](https://appwrite.io/docs/permissions#permission-roles). Maximum of 100 roles are allowed, each 64 characters long."),
    events: param!("events", StringList::Events, "Events list. Maximum of 100 events are allowed."),
    schedule: param!("schedule", Cron, "Schedule CRON syntax. Cannot be combined with interval."),
    timeout: param!("timeout", Duration::Timeout, "Function maximum execution time in seconds."),
    enabled: param!("enabled", Flag(true), "Is function enabled? When set to 'disabled', users cannot access the function but Server SDKs with and API key can still access the function. No data is lost when this is toggled."),
    logging: param!("logging", Flag(false), "Deprecated: on Appwrite Cloud, read code output in runtime logs instead. When disabled, executions will exclude logs and errors, and will be slightly faster. Disabled by default."),
    entrypoint: param!("entrypoint", OptionalText(1028), "Entrypoint File. This path is relative to the \"providerRootDirectory\"."),
    commands: param!("commands", OptionalText(8192), "Build Commands."),
    scopes: param!("scopes", StringList::Scopes, "List of scopes allowed for API key auto-generated for every execution. Maximum of 200 scopes are allowed."),
    installation_id: param!("installationId", OptionalText(128), "Appwrite Installation ID for VCS (Version Control System) deployment."),
    provider_repository_id: param!("providerRepositoryId", OptionalText(128), "Repository ID of the repo linked to the function."),
    provider_branch: param!("providerBranch", OptionalText(128), "Production branch for the repo linked to the function."),
    provider_silent_mode: param!("providerSilentMode", Flag(false), "Is the VCS (Version Control System) connection in silent mode for the repo linked to the function? In silent mode, no comments or checks are posted to commits and pull requests."),
    provider_root_directory: param!("providerRootDirectory", Directory::Provider, "Path to function code in the linked repo."),
    provider_branches: param!("providerBranches", StringList::Patterns, "List of branch name patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all branches."),
    provider_paths: param!("providerPaths", StringList::Patterns, "List of file path patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all file changes."),
    build_specification: param!("buildSpecification", Specification("buildSpecifications"), "Build specification for the function deployments."),
    runtime_specification: param!("runtimeSpecification", Specification("runtimeSpecifications"), "Runtime specification for the function executions."),
    template_repository: param!("templateRepository", TemplateText, "Repository name of the template."),
    template_owner: param!("templateOwner", TemplateText, "The name of the owner of the template."),
    template_root_directory: param!("templateRootDirectory", Directory::Template, "Path to function code in the template repo."),
    template_version: param!("templateVersion", TemplateText, "Version (tag) for the repo linked to the function template."),
    deployment_retention: param!("deploymentRetention", Duration::Retention, "Days to keep non-active deployments before deletion. Value 0 keeps all deployments unless the server applies a default retention."),
    interval: param!("interval", Duration::Interval, "Minutes between scheduled executions. Appwrite picks when within each interval the function runs. Use 0 to disable. Cannot be combined with schedule."),
    description: param!("description", OptionalText(1024), "Optional description for the function."),
    provider_comments: param!("providerComments", Flag(true), "Post a build summary on pull requests for the repo linked to the function. Commit statuses are still reported when disabled. Ignored in silent mode."),
    provider_deployments: param!("providerDeployments", Flag(true), "Deploy every push that matches the branch and path rules for the repo linked to the function. When disabled, deploy manually."),
    provider_statuses: param!("providerStatuses", Flag(true), "Report the build status on each commit for the repo linked to the function. Ignored in silent mode."),
    framework: param!("framework", Framework, "Web framework the function runs, such as `express`. The function's code is then an app of that framework, listening on the `PORT` environment variable. Leave empty for a function written for the Appwrite runtime."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/functions",
    namespace: "functions",
    name: "createFunction",
    sdk: "create",
    scopes: &["functions.write"],
    event: Some("functions.[functionId].create"),
    audit: Some(Audit { event: "function.create", resource: "function/{response.$id}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{response.$id}", ..LABELS },
    summary: "Create function",
    description: "Create a new function. You can pass a list of [permissions](https://appwrite.io/docs/permissions) to allow different project users or team with access to execute the function using the client API.",
    group: "functions",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "function")],
    serve: Rust(action),
);

impl Params {
    /// PHP charges every caller after scope and schedule checks, even when a
    /// subsequent runtime or installation check refuses the request.
    pub(crate) async fn prepare(&self, context: &mut ActionContext<'_>) -> Result<Selection> {
        super::check_scopes(context, &[], &self.scopes)?;
        let schedule = Schedule::create(self.schedule.clone(), self.interval).ok_or_else(selection::conflict)?;
        // A provider or legacy template deployment must be handed over before
        // charging the creation limit. PHP will charge it exactly once.
        let template = context.render().before(1, 7, 0)
            && [&self.template_repository, &self.template_owner, &self.template_root_directory, &self.template_version]
                .iter()
                .all(|part| selection::present(part));
        if selection::present(&self.provider_repository_id) || template {
            return Err(context.refuse(super::provider::ProviderWork));
        }
        let key = format!("projectId:{},url:/v1/functions", context.project().id);
        let limit = env_int("_APP_FUNCTIONS_CREATION_ABUSE_LIMIT", 50);
        context.check_action_limit(key, limit, 86_400).await?;

        let mut selected = Selection {
            runtime: self.runtime.clone(),
            framework: self.framework.clone(),
            entrypoint: self.entrypoint.clone(),
            commands: self.commands.clone(),
            schedule,
            installation: None,
        };
        selected.validate_runtime(context, None, false)?;
        selected.installation = selection::installation(context, &self.installation_id).await?;
        selection::check_owner(context, selected.installation.as_ref())?;
        Ok(selected)
    }
}

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let function = params.save(context).await?;
    let mut response = super::write::response(context, &function)?;
    response.set_status(StatusCode::CREATED);
    Ok(response)
}
