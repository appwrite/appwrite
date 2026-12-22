use appwrite_compute::configuration::{Field, Nullable};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("functionId", ProjectUid, "Function ID."),
    param!("name", Field::Name, "Function name. Max length: 128 chars."),
    param!("runtime", Field::UpdatedRuntime, "Execution runtime."),
    param!("execute", Nullable(Field::Roles), "An array of role strings with execution permissions. By default no user is granted with any execute permissions. [learn more about roles](https://appwrite.io/docs/permissions#permission-roles). Maximum of 100 roles are allowed, each 64 characters long."),
    param!("events", Nullable(Field::Events), "Events list. Maximum of 100 events are allowed."),
    param!("schedule", Nullable(Field::Schedule), "Schedule CRON syntax. Cannot be combined with interval."),
    param!("timeout", Nullable(Field::FunctionTimeout), "Maximum execution time in seconds."),
    param!("enabled", Nullable(Field::Flag(false)), "Is function enabled? When set to 'disabled', users cannot access the function but Server SDKs with and API key can still access the function. No data is lost when this is toggled."),
    param!("logging", Nullable(Field::Flag(false)), "When disabled, executions will exclude logs and errors, and will be slightly faster."),
    param!("entrypoint", Nullable(Field::Text(1028)), "Entrypoint File. This path is relative to the \"providerRootDirectory\"."),
    param!("commands", Nullable(Field::Text(8192)), "Build Commands."),
    param!("scopes", Nullable(Field::Scopes), "List of scopes allowed for API Key auto-generated for every execution. Maximum of 200 scopes are allowed."),
    param!("installationId", Field::Text(128), "Appwrite Installation ID for VCS (Version Controle System) deployment."),
    param!("providerRepositoryId", Nullable(Field::Text(128)), "Repository ID of the repo linked to the function"),
    param!("providerBranch", Field::Text(128), "Production branch for the repo linked to the function"),
    param!("providerSilentMode", Nullable(Field::Flag(false)), "Is the VCS (Version Control System) connection in silent mode for the repo linked to the function? In silent mode, no comments or checks are posted to commits and pull requests."),
    param!("providerRootDirectory", Field::Directory, "Path to function code in the linked repo."),
    param!("providerBranches", Nullable(Field::Patterns), "List of branch name patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all branches."),
    param!("providerPaths", Nullable(Field::Patterns), "List of file path patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all file changes."),
    param!("buildSpecification", Nullable(Field::Specification("buildSpecifications")), "Build specification for the function deployments."),
    param!("runtimeSpecification", Nullable(Field::Specification("runtimeSpecifications")), "Runtime specification for the function executions."),
    param!("deploymentRetention", Nullable(Field::Retention), "Days to keep non-active deployments before deletion. Value 0 keeps all deployments unless the server applies a default retention."),
    param!("interval", Nullable(Field::Interval), "Minutes between scheduled executions. Appwrite picks when within each interval the function runs. Use 0 to disable. Cannot be combined with schedule. When omitted, the current interval is kept unless schedule is set."),
    param!("description", Nullable(Field::Text(1024)), "Optional description for the function."),
    param!("providerComments", Nullable(Field::Flag(false)), "Post a build summary on pull requests for the repo linked to the function. Commit statuses are still reported when disabled. Ignored in silent mode."),
    param!("providerDeployments", Nullable(Field::Flag(false)), "Deploy every push that matches the branch and path rules for the repo linked to the function. When disabled, deploy manually."),
    param!("providerStatuses", Nullable(Field::Flag(false)), "Report the build status on each commit for the repo linked to the function. Ignored in silent mode."),
    param!("framework", Nullable(Field::FunctionFramework), "Web framework the function runs, such as `express`. The function's code is then an app of that framework, listening on the `PORT` environment variable. Set to an empty string for a function written for the Appwrite runtime."),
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
    serve: Php,
);
