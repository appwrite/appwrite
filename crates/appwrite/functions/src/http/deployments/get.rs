//! `GET /v1/functions/:functionId/deployments/:deploymentId`:
//! `Modules/Functions/Http/Deployments/Get.php`.

use utopia_database::Value;
use utopia_http::Response;

use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::READ;
use appwrite_compute::model::{self, DEPLOYMENT};

pub const ROUTE: Route = route!(
    GET "/v1/functions/:functionId/deployments/:deploymentId",
    name: "getDeployment",
    sdk: "getDeployment",
    scopes: READ,
    usage: "function/{request.functionId}",
    action: action
);

/// `GET /v1/functions/:functionId/deployments/:deploymentId`: a deployment of the function
/// (untyped deployments predate Sites and are the function's).
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let function_id = context.required_str("functionId", &appwrite_core::validators::uid_for(&db))?;
    let deployment_id = context.required_str("deploymentId", &appwrite_core::validators::uid_for(&db))?;
    let function = db.get_document("functions", &function_id, Vec::new(), false).await?;
    if function.is_empty() {
        return Err(Error::new(ErrorType::FunctionNotFound));
    }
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
    model::one(context, &DEPLOYMENT, &deployment, &[])
}
