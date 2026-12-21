use appwrite_compute::configuration::Field;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("functionId", Field::Id, "Function ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Field::Name, "Function name. Max length: 128 chars."),
    param!("runtime", Field::Runtime, "Execution runtime."),
    param!("execute", Field::Roles, "An array of role strings with execution permissions. By default no user is granted with any execute permissions. [learn more about roles](https://appwrite.io/docs/permissions#permission-roles). Maximum of 100 roles are allowed, each 64 characters long."),
    param!("events", Field::Events, "Events list. Maximum of 100 events are allowed."),
    param!("schedule", Field::Schedule, "Schedule CRON syntax. Cannot be combined with interval."),
    param!("timeout", Field::FunctionTimeout, "Function maximum execution time in seconds."),
    param!("enabled", Field::Flag(true), "Is function enabled? When set to 'disabled', users cannot access the function but Server SDKs with and API key can still access the function. No data is lost when this is toggled."),
    param!("logging", Field::Flag(false), "When disabled, executions will exclude logs and errors, and will be slightly faster. Disabled by default."),
    param!("entrypoint", Field::Text(1028), "Entrypoint File. This path is relative to the \"providerRootDirectory\"."),
    param!("commands", Field::Text(8192), "Build Commands."),
    param!("scopes", Field::Scopes, "List of scopes allowed for API key auto-generated for every execution. Maximum of 200 scopes are allowed."),
    param!("installationId", Field::Text(128), "Appwrite Installation ID for VCS (Version Control System) deployment."),
    param!("providerRepositoryId", Field::Text(128), "Repository ID of the repo linked to the function."),
    param!("providerBranch", Field::Text(128), "Production branch for the repo linked to the function."),
    param!("providerSilentMode", Field::Flag(false), "Is the VCS (Version Control System) connection in silent mode for the repo linked to the function? In silent mode, no comments or checks are posted to commits and pull requests."),
    param!("providerRootDirectory", Field::Directory, "Path to function code in the linked repo."),
    param!("providerBranches", Field::Patterns, "List of branch name patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all branches."),
    param!("providerPaths", Field::Patterns, "List of file path patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all file changes."),
    param!("buildSpecification", Field::Specification("buildSpecifications"), "Build specification for the function deployments."),
    param!("runtimeSpecification", Field::Specification("runtimeSpecifications"), "Runtime specification for the function executions."),
    param!("templateRepository", Field::TemplateText, "Repository name of the template."),
    param!("templateOwner", Field::TemplateText, "The name of the owner of the template."),
    param!("templateRootDirectory", Field::TemplateDirectory, "Path to function code in the template repo."),
    param!("templateVersion", Field::TemplateText, "Version (tag) for the repo linked to the function template."),
    param!("deploymentRetention", Field::Retention, "Days to keep non-active deployments before deletion. Value 0 keeps all deployments unless the server applies a default retention."),
    param!("interval", Field::Interval, "Minutes between scheduled executions. Appwrite picks when within each interval the function runs. Use 0 to disable. Cannot be combined with schedule."),
    param!("description", Field::Text(1024), "Optional description for the function."),
    param!("providerComments", Field::Flag(true), "Post a build summary on pull requests for the repo linked to the function. Commit statuses are still reported when disabled. Ignored in silent mode."),
    param!("providerDeployments", Field::Flag(true), "Deploy every push that matches the branch and path rules for the repo linked to the function. When disabled, deploy manually."),
    param!("providerStatuses", Field::Flag(true), "Report the build status on each commit for the repo linked to the function. Ignored in silent mode."),
    param!("framework", Field::FunctionFramework, "Web framework the function runs, such as `express`. The function's code is then an app of that framework, listening on the `PORT` environment variable. Leave empty for a function written for the Appwrite runtime."),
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
    serve: Php,
);
