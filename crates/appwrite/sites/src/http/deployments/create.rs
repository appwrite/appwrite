use appwrite_compute::deployments::{self, Archive, CodePart, Setting};
use appwrite_core::platform::params::{Bool, ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::{GROUPS, LABELS};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site ID."),
    install_command: param!("installCommand", Setting::Command, "Install Commands."),
    build_command: param!("buildCommand", Setting::Command, "Build Commands."),
    output_directory: param!("outputDirectory", Setting::Command, "Output Directory."),
    code: param!("code", Archive, "Tar or gzip-compressed tar file with your code package. When used with the Appwrite CLI, pass the path to your code directory, and the CLI will automatically package your code. Use a path that is within the current directory."),
    activate: param!("activate", Bool(false), "Automatically activate the deployment when it is finished building."),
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
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let site = crate::http::site(&context.db()?, &params.site_id).await?;
    crate::http::check_jobs(context)?;
    let settings = CodePart::Site {
        install: params.install_command,
        build: params.build_command,
        output: params.output_directory,
    };
    deployments::upload_code(context, &site, settings, params.code, params.activate).await
}
