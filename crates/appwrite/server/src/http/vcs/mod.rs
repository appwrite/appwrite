//! PHP-served version control SDK operations in service order.
use appwrite_core::platform::params::{Bool, Parameter, RequiredText, Text};
use appwrite_core::platform::{Group, Labels, Route};
use appwrite_core::{ok, param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

use crate::http::StaticQueries;

enum Field {
    Redirect,
    Private,
    Directory,
    Reference,
    DetectionType,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::Redirect => {
                json!({"validator":"Redirect","default":"","optional":true,"injections":["redirectValidator"]})
            }
            Self::Private => json!({"validator":"Boolean","loose":false,"default":""}),
            Self::Directory => json!({"validator":"Directory","max":256,"optional":true,"default":""}),
            Self::Reference => json!({"validator":"Text","max":256,"min":0,"optional":true,"default":""}),
            Self::DetectionType => {
                json!({"validator":"WhiteList","strict":false,"values":["runtime","framework"],"enum":{"name":"VCSDetectionType"},"default":""})
            }
        }
    }
}

params! { spec Authorize {
    param!("success", Field::Redirect, "URL to redirect back to console after a successful installation attempt."),
    param!("failure", Field::Redirect, "URL to redirect back to console after a failed installation attempt."),
} }
params! { spec External {
    param!("installationId", RequiredText(256), "Installation Id"),
    param!("repositoryId", RequiredText(256), "VCS Repository Id"),
    param!("providerPullRequestId", RequiredText(256), "GitHub Pull Request Id"),
} }
params! { spec Reuse {
    param!("installationId", RequiredText(256), "ID of the installation to reuse, from another project in the same organization."),
} }
params! { spec Installation {
    param!("installationId", RequiredText(256), "Installation Id"),
} }
params! { spec Installations {
    param!("queries", StaticQueries("Installations"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: provider, organization"),
    param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    param!("shared", Bool(false), "When set to true, lists GitHub organization installations of the other projects in this project's organization instead, which can be reused with the create installation endpoint."),
} }
params! { spec Namespaces {
    param!("installationId", RequiredText(256), "Installation Id"),
    param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    param!("queries", StaticQueries("LimitOffset"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Only supported methods are limit and offset"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }
params! { spec CreateRepository {
    param!("installationId", RequiredText(256), "Installation Id"),
    param!("name", RequiredText(256), "Repository name (slug)"),
    param!("private", Field::Private, "Mark repository public or private"),
    param!("providerNamespace", Text(256, ""), "Namespace of the git repository. Defaults to the installation's own namespace."),
} }
params! { spec Repository {
    param!("installationId", RequiredText(256), "Installation Id"),
    param!("providerRepositoryId", RequiredText(256), "Repository Id"),
} }
params! { spec Repositories {
    param!("installationId", RequiredText(256), "Installation Id"),
    param!("type", Field::DetectionType, "Detector type. Must be one of the following: runtime, framework"),
    param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    param!("queries", StaticQueries("VcsRepositories"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Only supported methods are limit, offset, and equal on namespace."),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }
params! { spec Branches {
    param!("installationId", RequiredText(256), "Installation Id"),
    param!("providerRepositoryId", RequiredText(256), "Repository Id"),
    param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    param!("queries", StaticQueries("Branches"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Only supported methods are limit, offset, cursorAfter, and cursorBefore"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }
params! { spec Contents {
    param!("installationId", RequiredText(256), "Installation Id"),
    param!("providerRepositoryId", RequiredText(256), "Repository Id"),
    param!("providerRootDirectory", Field::Directory, "Path to get contents of nested directory"),
    param!("providerReference", Field::Reference, "Git reference (branch, tag, commit) to get contents from"),
} }
params! { spec Detection {
    param!("installationId", RequiredText(256), "Installation Id"),
    param!("providerRepositoryId", RequiredText(256), "Repository Id"),
    param!("type", Field::DetectionType, "Detector type. Must be one of the following: runtime, framework"),
    param!("providerRootDirectory", Field::Directory, "Path to Root Directory"),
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
