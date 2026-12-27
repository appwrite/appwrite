use appwrite_compute::deployments::Field;
use appwrite_core::platform::params::{Bool, ProjectUid, SdkOptions};
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("siteId", ProjectUid, "Site ID."),
    param!("installCommand", Field::BuildSetting, "Install Commands."),
    param!("buildCommand", Field::BuildSetting, "Build Commands."),
    param!("outputDirectory", Field::BuildSetting, "Output Directory."),
    param!("code", Field::Code, "Tar or gzip-compressed tar file with your code package. When used with the Appwrite CLI, pass the path to your code directory, and the CLI will automatically package your code. Use a path that is within the current directory."),
    param!("activate", Bool(false), "Automatically activate the deployment when it is finished building."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/sites/:siteId/deployments",
    namespace: "sites",
    name: "createDeployment",
    sdk: "createDeployment",
    scopes: &["sites.write"],
    event: Some("sites.[siteId].deployments.[deploymentId].create"),
    audit: Some(Audit { event: "deployment.create", resource: "site/{request.siteId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..LABELS },
    summary: "Create deployment",
    description: "Create a new site code deployment. Use this endpoint to upload a new version of your site code. To activate your newly uploaded code, you'll need to update the site's deployment to use your new deployment ID.",
    group: "deployments",
    auth: &["Admin", "Key"],
    method_type: "upload",
    params: Params,
    responses: &[(202, "deployment")],
    sdk_options: SdkOptions::PackageUpload,
    serve: Php,
);
