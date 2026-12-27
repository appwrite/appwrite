//! `GET /v1/functions/:functionId/deployments/:deploymentId`:
//! `Modules/Functions/Http/Deployments/Get.php`.

use utopia_database::Value;
use utopia_http::{Method, Response};

use appwrite_compute::model::{self, DEPLOYMENT};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params};

use crate::{GROUPS, LABELS, READ};

params! { Params {
    function_id: param!("functionId", ProjectUid, "Function ID."),
    deployment_id: param!("deploymentId", ProjectUid, "Deployment ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/functions/:functionId/deployments/:deploymentId",
    namespace: "functions",
    name: "getDeployment",
    sdk: "getDeployment",
    scopes: READ,
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Get deployment",
    description: "Get a function deployment by its unique ID.",
    group: "deployments",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("deployment")],
    serve: Rust(action),
);

/// `GET /v1/functions/:functionId/deployments/:deploymentId`: a deployment of the function
/// (untyped deployments predate Sites and are the function's).
async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        function_id,
        // The deployment must belong to this function.
        deployment_id,
    } = params;

    let db = context.db()?;
    let function = crate::http::find_function(&db, &function_id).await?;

    let deployment = db.get_document("deployments", &deployment_id, Vec::new(), false).await?;
    if deployment.is_empty() {
        return Err(Error::new(ErrorType::DeploymentNotFound));
    }
    let typed = match deployment.get("resourceType") {
        None | Some(Value::Null) => false,
        Some(value) => utopia_database::value::to_plain(value).truthy(),
    };
    if !appwrite_core::database::documents::is_text(&deployment, "resourceId", function.id())
        || (typed && !appwrite_core::database::documents::is_text(&deployment, "resourceType", "functions"))
    {
        return Err(Error::new(ErrorType::DeploymentNotFound));
    }

    model::render_one(context.render(), &DEPLOYMENT, &deployment, &[])
}
