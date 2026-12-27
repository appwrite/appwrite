//! Version control SDK operations in service order.
use appwrite_core::platform::params::{Bool, Parameter, RequiredText, Text};
use appwrite_core::platform::{Group, Labels, Route};
use appwrite_core::{ok, param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

mod authorize;
mod detection;
mod inputs;
use authorize::Redirect;
use inputs::{DetectionType, Directory, Page, Reference, RepositoryQueries};

enum Field {
    Private,
    Directory,
    DetectionType,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::Private => json!({"validator":"Boolean","loose":false,"default":""}),
            Self::Directory => json!({"validator":"Directory","max":256,"optional":true,"default":""}),
            Self::DetectionType => {
                json!({"validator":"WhiteList","strict":false,"values":["runtime","framework"],"enum":{"name":"VCSDetectionType"},"default":""})
            }
        }
    }
}

params! { Authorize {
    success: param!("success", Redirect, "URL to redirect back to console after a successful installation attempt."),
    failure: param!("failure", Redirect, "URL to redirect back to console after a failed installation attempt."),
} }
params! { spec External {
    param!("installationId", RequiredText(256), "Installation Id"),
    param!("repositoryId", RequiredText(256), "VCS Repository Id"),
    param!("providerPullRequestId", RequiredText(256), "GitHub Pull Request Id"),
} }
params! { Reuse {
    installation_id: param!("installationId", RequiredText(256), "ID of the installation to reuse, from another project in the same organization."),
} }
params! { Installation {
    installation_id: param!("installationId", RequiredText(256), "Installation Id"),
} }
params! { Namespaces {
    installation_id: param!("installationId", RequiredText(256), "Installation Id"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    queries: param!("queries", Page(false), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Only supported methods are limit and offset"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }
params! { spec CreateRepository {
    param!("installationId", RequiredText(256), "Installation Id"),
    param!("name", RequiredText(256), "Repository name (slug)"),
    param!("private", Field::Private, "Mark repository public or private"),
    param!("providerNamespace", Text(256, ""), "Namespace of the git repository. Defaults to the installation's own namespace."),
} }
params! { Repository {
    installation_id: param!("installationId", RequiredText(256), "Installation Id"),
    provider_repository_id: param!("providerRepositoryId", RequiredText(256), "Repository Id"),
} }
params! { Repositories {
    installation_id: param!("installationId", RequiredText(256), "Installation Id"),
    kind: param!("type", DetectionType, "Detector type. Must be one of the following: runtime, framework"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    queries: param!("queries", RepositoryQueries, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Only supported methods are limit, offset, and equal on namespace."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }
params! { Branches {
    installation_id: param!("installationId", RequiredText(256), "Installation Id"),
    provider_repository_id: param!("providerRepositoryId", RequiredText(256), "Repository Id"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    queries: param!("queries", Page(true), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Only supported methods are limit, offset, cursorAfter, and cursorBefore"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }
params! { Contents {
    installation_id: param!("installationId", RequiredText(256), "Installation Id"),
    provider_repository_id: param!("providerRepositoryId", RequiredText(256), "Repository Id"),
    provider_root_directory: param!("providerRootDirectory", Directory, "Path to get contents of nested directory"),
    provider_reference: param!("providerReference", Reference, "Git reference (branch, tag, commit) to get contents from"),
} }
params! { Detection {
    installation_id: param!("installationId", RequiredText(256), "Installation Id"),
    provider_repository_id: param!("providerRepositoryId", RequiredText(256), "Repository Id"),
    kind: param!("type", DetectionType, "Detector type. Must be one of the following: runtime, framework"),
    provider_root_directory: param!("providerRootDirectory", Directory, "Path to Root Directory"),
} }

const GROUPS: &[Group] = &[Group::Api, Group::Vcs];

pub mod bitbucket;
pub mod entire;
pub mod gitea;
pub mod github;
pub mod gitlab;
pub mod installations;
pub mod origin;

pub(crate) const ROUTES: &[Route] = &[
    github::authorize::get::ROUTE,
    github::installations::repositories::update::ROUTE,
    gitea::authorize::get::ROUTE,
    gitlab::authorize::get::ROUTE,
    bitbucket::authorize::get::ROUTE,
    origin::authorize::get::ROUTE,
    entire::authorize::get::ROUTE,
    installations::create::ROUTE,
    installations::get::ROUTE,
    installations::list::ROUTE,
    installations::delete::ROUTE,
    installations::namespaces::list::ROUTE,
    github::installations::provider_repositories::create::ROUTE,
    github::installations::provider_repositories::get::ROUTE,
    github::installations::provider_repositories::list::ROUTE,
    github::installations::provider_repositories::branches::list::ROUTE,
    github::installations::provider_repositories::contents::get::ROUTE,
    github::installations::detections::create::ROUTE,
];
