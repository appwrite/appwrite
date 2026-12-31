use super::inputs::{
    Directory, Duration, OptionalText, Runtime, StringList, UpdatedCron, UpdatedDuration, UpdatedFlag,
    UpdatedFramework, UpdatedList, UpdatedSpecification,
};
use super::schedule::Schedule;
use super::selection::{self, Selection};
use appwrite_compute::variables::UpdatedText;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::params::{ProjectUid, RequiredText};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Error, ErrorType, Result, params};
use utopia_database::Document;
use utopia_database::datetime::Timestamp;
use utopia_http::{Method, Response};

use crate::{GROUPS, LABELS};

params! { Params {
    function_id: param!("functionId", ProjectUid, "Function ID."),
    name: param!("name", RequiredText(128), "Function name. Max length: 128 chars."),
    runtime: param!("runtime", Runtime::Update, "Execution runtime."),
    execute: param!("execute", UpdatedList(StringList::Execute), "An array of role strings with execution permissions. By default no user is granted with any execute permissions. [learn more about roles](https://appwrite.io/docs/permissions#permission-roles). Maximum of 100 roles are allowed, each 64 characters long."),
    events: param!("events", UpdatedList(StringList::Events), "Events list. Maximum of 100 events are allowed."),
    schedule: param!("schedule", UpdatedCron, "Schedule CRON syntax. Cannot be combined with interval."),
    timeout: param!("timeout", UpdatedDuration(Duration::Timeout), "Maximum execution time in seconds."),
    enabled: param!("enabled", UpdatedFlag, "Is function enabled? When set to 'disabled', users cannot access the function but Server SDKs with and API key can still access the function. No data is lost when this is toggled."),
    logging: param!("logging", UpdatedFlag, "Deprecated: on Appwrite Cloud, read code output in runtime logs instead. When disabled, executions will exclude logs and errors, and will be slightly faster."),
    entrypoint: param!("entrypoint", UpdatedText(1028), "Entrypoint File. This path is relative to the \"providerRootDirectory\"."),
    commands: param!("commands", UpdatedText(8192), "Build Commands."),
    scopes: param!("scopes", UpdatedList(StringList::Scopes), "List of scopes allowed for API Key auto-generated for every execution. Maximum of 200 scopes are allowed."),
    installation_id: param!("installationId", OptionalText(128), "Appwrite Installation ID for VCS (Version Controle System) deployment."),
    provider_repository_id: param!("providerRepositoryId", UpdatedText(128), "Repository ID of the repo linked to the function"),
    provider_branch: param!("providerBranch", OptionalText(128), "Production branch for the repo linked to the function"),
    provider_silent_mode: param!("providerSilentMode", UpdatedFlag, "Is the VCS (Version Control System) connection in silent mode for the repo linked to the function? In silent mode, no comments or checks are posted to commits and pull requests."),
    provider_root_directory: param!("providerRootDirectory", Directory::Provider, "Path to function code in the linked repo."),
    provider_branches: param!("providerBranches", UpdatedList(StringList::Patterns), "List of branch name patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all branches."),
    provider_paths: param!("providerPaths", UpdatedList(StringList::Patterns), "List of file path patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all file changes."),
    build_specification: param!("buildSpecification", UpdatedSpecification("buildSpecifications"), "Build specification for the function deployments."),
    runtime_specification: param!("runtimeSpecification", UpdatedSpecification("runtimeSpecifications"), "Runtime specification for the function executions."),
    deployment_retention: param!("deploymentRetention", UpdatedDuration(Duration::Retention), "Days to keep non-active deployments before deletion. Value 0 keeps all deployments unless the server applies a default retention."),
    interval: param!("interval", UpdatedDuration(Duration::Interval), "Minutes between scheduled executions. Appwrite picks when within each interval the function runs. Use 0 to disable. Cannot be combined with schedule. When omitted, the current interval is kept unless schedule is set."),
    description: param!("description", UpdatedText(1024), "Optional description for the function."),
    provider_comments: param!("providerComments", UpdatedFlag, "Post a build summary on pull requests for the repo linked to the function. Commit statuses are still reported when disabled. Ignored in silent mode."),
    provider_deployments: param!("providerDeployments", UpdatedFlag, "Deploy every push that matches the branch and path rules for the repo linked to the function. When disabled, deploy manually."),
    provider_statuses: param!("providerStatuses", UpdatedFlag, "Report the build status on each commit for the repo linked to the function. Ignored in silent mode."),
    framework: param!("framework", UpdatedFramework, "Web framework the function runs, such as `express`. The function's code is then an app of that framework, listening on the `PORT` environment variable. Set to an empty string for a function written for the Appwrite runtime."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/functions/:functionId",
    namespace: "functions",
    name: "updateFunction",
    sdk: "update",
    scopes: &["functions.write"],
    event: Some("functions.[functionId].update"),
    audit: Some(Audit { event: "function.update", resource: "function/{response.$id}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{response.$id}", ..LABELS },
    summary: "Update function",
    description: "Update function by its unique ID.",
    group: "functions",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(200, "function")],
    serve: Rust(action),
);

impl Params {
    /// Resolve omitted scopes and authorize additions before installation lookup or writes.
    pub(crate) async fn load_for_update(&self, context: &mut ActionContext<'_>) -> Result<(Document, Vec<String>)> {
        let db = context.db()?;
        // PHP may have just repaired an incomplete link. Decide handover on a fresh row.
        let function = super::write::load_for_write(&db, &self.function_id).await?;
        if function.is_empty() {
            return Err(Error::new(ErrorType::FunctionNotFound));
        }
        let stored = function.strings("scopes");
        let Some(requested) = &self.scopes else {
            return Ok((function, stored));
        };
        super::check_scopes(context, &stored, requested)?;
        Ok((function, requested.clone()))
    }
}

impl Params {
    pub(crate) async fn select(&self, context: &mut ActionContext<'_>, function: &Document) -> Result<Selection> {
        let installation = selection::installation(context, &self.installation_id).await?;
        selection::check_repository(
            self.provider_repository_id.as_deref().unwrap_or_default(),
            &self.installation_id,
            &self.provider_branch,
        )?;
        let stored_schedule = Schedule {
            cron: function.string_or_empty("schedule"),
            interval: function.get("interval").map(utopia_database::value::to_long).unwrap_or_default(),
        };
        let schedule = stored_schedule.update(self.schedule.clone(), self.interval).ok_or_else(selection::conflict)?;
        let stored = function.string_or_empty("runtime");
        let mut selected = Selection {
            // Clients written before a migration send the version it moved the function from.
            runtime: if selection::present(&self.runtime)
                && !context.runtime_stages().migrated(&self.runtime, &stored, Timestamp::now())
            {
                self.runtime.clone()
            } else {
                stored.clone()
            },
            framework: self.framework.clone().unwrap_or_else(|| function.string_or_empty("framework")),
            entrypoint: self.entrypoint.clone().unwrap_or_else(|| function.string_or_empty("entrypoint")),
            commands: self.commands.clone().unwrap_or_else(|| function.string_or_empty("commands")),
            schedule,
            installation,
        };
        selected.validate_runtime(context, Some(&stored), self.framework.is_none())?;
        selection::check_owner(context, selected.installation.as_ref())?;
        Ok(selected)
    }
}

/// Values resolved before updating the function or its schedule.
pub(crate) struct Prepared {
    pub function: Document,
    pub scopes: Vec<String>,
    pub selected: Selection,
    pub provider: super::provider::Settings,
    pub live: bool,
    pub logging: bool,
    pub runtime_specification: String,
    pub build_specification: String,
}

#[derive(Clone, Copy)]
pub(super) enum UpdateWork {
    ScheduleRepair,
    ColdStart,
    BuildCache,
}

impl appwrite_core::unported::Reason for UpdateWork {
    fn name(self) -> &'static str {
        match self {
            Self::ScheduleRepair => "functionScheduleRepair",
            Self::ColdStart => "functionColdStart",
            Self::BuildCache => "functionBuildCache",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Self::ScheduleRepair => "PHP repairs missing function schedules.",
            Self::ColdStart => "PHP stops the deployed runtime before changing its specifications or logging.",
            Self::BuildCache => "PHP checks the previous build cache after a runtime change.",
        }
    }
}

impl Params {
    pub(crate) async fn prepare(&self, context: &mut ActionContext<'_>) -> Result<Prepared> {
        let (function, scopes) = self.load_for_update(context).await?;
        let mut selected = self.select(context, &function).await?;
        let provider = self.provider(context, &function, &mut selected).await?;

        // PHP supplies the default on save but compares missing stored specifications
        // with an empty string when deciding whether to stop the active runtime.
        let specification = |key: &str, requested: &Option<String>| {
            requested
                .clone()
                .or_else(|| function.string(key))
                .unwrap_or_else(|| appwrite_compute::model::SPECIFICATION_DEFAULT.to_owned())
        };
        let runtime_specification = specification("runtimeSpecification", &self.runtime_specification);
        let build_specification = specification("buildSpecification", &self.build_specification);
        let previous_logging = function.boolean("logging").unwrap_or(true);
        let logging = self.logging.unwrap_or(previous_logging);

        if selection::present(&function.string_or_empty("deploymentId"))
            && (function.string_or_empty("runtimeSpecification") != runtime_specification
                || function.string_or_empty("buildSpecification") != build_specification
                || previous_logging != logging)
        {
            return Err(context.refuse(UpdateWork::ColdStart));
        }

        // Even without a deployment, a different runtime can leave an image-specific
        // cache behind. Keep the whole update on PHP, including its post-save cleanup.
        if function.string("runtime").as_ref() != Some(&selected.runtime) {
            return Err(context.refuse(UpdateWork::BuildCache));
        }

        let live = function.string("name").as_ref() == Some(&self.name)
            && function.string("entrypoint").as_ref() == Some(&selected.entrypoint)
            && function.string("commands").as_ref() == Some(&selected.commands)
            && function.string_or_empty("framework") == selected.framework
            && function.string("providerRootDirectory").as_ref() == Some(&provider.root);

        Ok(Prepared { function, scopes, selected, provider, live, logging, runtime_specification, build_specification })
    }
}

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let function = params.save(context).await?;
    super::write::response(context, &function)
}
