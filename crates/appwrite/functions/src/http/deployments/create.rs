use appwrite_compute::deployments::{self, Archive, CodePart, Setting};
use appwrite_core::platform::params::{RequiredBool, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};
use utopia_validators::object::Boolean;

use crate::{GROUPS, LABELS};

params! { Params {
    function_id: param!("functionId", deployments::FunctionId, "Function ID."),
    entrypoint: param!("entrypoint", Setting::Entrypoint, "Entrypoint File."),
    commands: param!("commands", Setting::Command, "Build Commands."),
    code: param!("code", Archive, "Tar or gzip-compressed tar file with your code package. When used with the Appwrite CLI, pass the path to your code directory, and the CLI will automatically package your code. Use a path that is within the current directory."),
    activate: param!("activate", RequiredBool(Boolean::LOOSE), "Automatically activate the deployment when it is finished building."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/functions/:functionId/deployments",
    namespace: "functions",
    name: "createDeployment",
    sdk: "createDeployment",
    scopes: &["functions.write"],
    event: Some("functions.[functionId].deployments.[deploymentId].create"),
    audit: Some(Audit { event: "deployment.create", resource: "function/{request.functionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Create deployment",
    description: "Create a new function code deployment. Use this endpoint to upload a new version of your code function. To execute your newly uploaded code, you'll need to update the function's deployment to use your new deployment UID.\n\nThis endpoint accepts a tar or tar.gz file containing your code. Make sure to include any dependencies your code has within the archive. You can learn more about code packaging in the [Appwrite Cloud Functions tutorial](https://appwrite.io/docs/functions).\n\nUse the \"command\" param to set the entrypoint used to execute your code.",
    group: "deployments",
    auth: &["Admin", "Key"],
    method_type: "upload",
    params: Params,
    responses: &[(202, "deployment")],
    sdk_options: SdkOptions::PackageUpload,
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let function = context.db()?.get_document("functions", &params.function_id, Vec::new(), false).await?;
    if function.is_empty() {
        return Err(appwrite_core::Error::new(appwrite_core::ErrorType::FunctionNotFound));
    }
    let config = context.config();
    if config.jobs_host.is_empty()
        || config.jobs_secret.expose().is_empty()
        || !appwrite_core::device::code_configured()
        || context.is_shadow()
        || appwrite_core::shadow::dry_run().is_some()
    {
        return Err(context.refuse(crate::unported::Unported::DeploymentAccess));
    }
    let settings = CodePart::Function { entrypoint: params.entrypoint, commands: params.commands };
    deployments::upload_code(context, &function, settings, params.code, params.activate).await
}
