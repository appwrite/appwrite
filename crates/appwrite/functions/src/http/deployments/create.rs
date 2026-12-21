use appwrite_compute::deployments::Field;
use appwrite_core::platform::params::{RequiredBool, SdkOptions};
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;
use utopia_validators::object::Boolean;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("functionId", Field::UploadFunctionId, "Function ID."),
    param!("entrypoint", Field::Entrypoint, "Entrypoint File."),
    param!("commands", Field::BuildSetting, "Build Commands."),
    param!("code", Field::Code, "Tar or gzip-compressed tar file with your code package. When used with the Appwrite CLI, pass the path to your code directory, and the CLI will automatically package your code. Use a path that is within the current directory."),
    param!("activate", RequiredBool(Boolean::LOOSE), "Automatically activate the deployment when it is finished building."),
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
    serve: Php,
);
