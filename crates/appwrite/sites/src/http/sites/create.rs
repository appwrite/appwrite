use appwrite_compute::configuration::Field;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("siteId", Field::Id, "Site ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Field::Name, "Site name. Max length: 128 chars."),
    param!("framework", Field::Framework, "Sites framework."),
    param!("enabled", Field::Flag(true), "Is site enabled? When set to 'disabled', users cannot access the site but Server SDKs with and API key can still access the site. No data is lost when this is toggled."),
    param!("logging", Field::Flag(true), "Deprecated: on Appwrite Cloud, read code output in runtime logs instead. When disabled, request logs will exclude logs and errors, and site responses will be slightly faster."),
    param!("timeout", Field::SiteTimeout, "Maximum request time in seconds."),
    param!("installCommand", Field::Text(8192), "Install Command."),
    param!("buildCommand", Field::Text(8192), "Build Command."),
    param!("startCommand", Field::Text(8192), "Custom start command. Leave empty to use default."),
    param!("outputDirectory", Field::Text(8192), "Output Directory for site."),
    param!("buildRuntime", Field::BuildRuntime, "Runtime to use during build step."),
    param!("adapter", Field::Adapter, "Framework adapter defining rendering strategy. Allowed values are: static, ssr"),
    param!("installationId", Field::Text(128), "Appwrite Installation ID for VCS (Version Control System) deployment."),
    param!("fallbackFile", Field::Text(255), "Fallback file for single page application sites."),
    param!("providerRepositoryId", Field::Text(128), "Repository ID of the repo linked to the site."),
    param!("providerBranch", Field::Text(128), "Production branch for the repo linked to the site."),
    param!("providerSilentMode", Field::Flag(false), "Is the VCS (Version Control System) connection in silent mode for the repo linked to the site? In silent mode, no comments or checks are posted to commits and pull requests."),
    param!("providerRootDirectory", Field::Directory, "Path to site code in the linked repo."),
    param!("providerBranches", Field::Patterns, "List of branch name patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all branches."),
    param!("providerPaths", Field::Patterns, "List of file path patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all file changes."),
    param!("buildSpecification", Field::Specification("buildSpecifications"), "Build specification for the site deployments."),
    param!("runtimeSpecification", Field::Specification("runtimeSpecifications"), "Runtime specification for the SSR executions."),
    param!("deploymentRetention", Field::Retention, "Days to keep non-active deployments before deletion. Value 0 keeps all deployments unless the server applies a default retention."),
    param!("scopes", Field::Scopes, "List of scopes allowed for API key auto-generated for every site build and SSR execution. Maximum of 200 scopes are allowed."),
    param!("description", Field::Text(1024), "Optional description for the site."),
    param!("providerComments", Field::Flag(true), "Post a build summary on pull requests for the repo linked to the site. Commit statuses are still reported when disabled. Ignored in silent mode."),
    param!("providerDeployments", Field::Flag(true), "Deploy every push that matches the branch and path rules for the repo linked to the site. When disabled, deploy manually."),
    param!("providerStatuses", Field::Flag(true), "Report the build status on each commit for the repo linked to the site. Ignored in silent mode."),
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
    serve: Php,
);
