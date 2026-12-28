use appwrite_compute::deployments::Field;
use appwrite_core::platform::params::{ProjectUid, SdkOptions, Text};
use appwrite_core::platform::{Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("siteId", ProjectUid, "Site ID."),
    param!("deploymentId", ProjectUid, "Deployment ID."),
    param!("type", Field::DownloadType, "Deployment file to download. Can be: \"source\", \"output\"."),
    param!("token", Text(2048, ""), "Presigned source-download token for accessing this deployment without a session (jobs-service)."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/sites/:siteId/deployments/:deploymentId/download",
    namespace: "sites",
    name: "getDeploymentDownload",
    sdk: "getDeploymentDownload",
    scopes: &["public", "sites.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..LABELS },
    summary: "Get deployment download",
    description: "Get a site deployment content by its unique ID. The endpoint response return with a 'Content-Disposition: attachment' header that tells the browser to start downloading the file to user downloads directory.",
    group: "deployments",
    auth: &["Admin", "Key", "JWT"],
    method_type: "location",
    content_type: "*/*",
    params: Params,
    responses: &[(200, "none")],
    sdk_options: SdkOptions::LocationAuth(&["Project", "Environment", "ImpersonateUserId"]),
    serve: Php,
);
