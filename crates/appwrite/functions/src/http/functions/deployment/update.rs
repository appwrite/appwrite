use appwrite_compute::activation;
use appwrite_compute::model::{self, FUNCTION};
use appwrite_core::database::documents::{Attributes, is_text};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Error, ErrorType, Result, params};
use utopia_database::value::to_plain;
use utopia_database::{Document, Value, datetime};
use utopia_http::{Method, Response};

use crate::http::find_function;
use crate::http::functions::get::FunctionId;
use crate::{GROUPS, LABELS};

params! { Params {
    function_id: param!("functionId", FunctionId, "Function ID."),
    deployment_id: param!("deploymentId", ProjectUid, "Deployment ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/functions/:functionId/deployment",
    namespace: "functions",
    aliases: &["/v1/functions/:functionId/deployments/:deploymentId"],
    name: "updateFunctionDeployment",
    sdk: "updateFunctionDeployment",
    scopes: &["functions.write"],
    event: Some("functions.[functionId].deployments.[deploymentId].update"),
    audit: Some(Audit { event: "deployment.update", resource: "function/{request.functionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Update function's deployment",
    description: "Update the function active deployment. Use this endpoint to switch the code deployment that should be used when visitor opens your function.",
    group: "functions",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(200, "function")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { function_id, deployment_id } = params;
    let db = context.db()?;
    let function = find_function(&db, &function_id).await?;
    let deployment = db.get_document("deployments", &deployment_id, Vec::new(), false).await?;
    let kind = deployment.string_or_empty("resourceType");
    // Untyped deployments predate Sites and belong to Functions.
    if !is_text(&deployment, "resourceId", function.id()) || !matches!(kind.as_str(), "functions" | "" | "0") {
        return Err(Error::new(ErrorType::DeploymentNotFound));
    }
    if !is_text(&deployment, "status", "ready") {
        return Err(Error::new(ErrorType::BuildNotReady));
    }

    let mut fields = Document::empty();
    fields.put("deploymentInternalId", Value::from(deployment.sequence_text().as_str()));
    fields.put("deploymentId", Value::from(deployment.id()));
    fields.put("deploymentCreatedAt", deployment.created_at().map_or(Value::Null, Value::from));
    context.commit();
    let function = db.update_document("functions", function.id(), fields).await?;

    // The scheduler runs the function from now on, if it has a schedule.
    let scheduled = |key: &str| function.get(key).is_some_and(|value| to_plain(value).truthy());
    let interval = function.get("interval").filter(|interval| !matches!(interval, Value::Null));
    let mut fields = Document::empty();
    fields.put("resourceUpdatedAt", Value::from(datetime::now().as_str()));
    fields.put("schedule", function.get("schedule").cloned().unwrap_or(Value::Null));
    fields.put("interval", interval.cloned().unwrap_or(Value::Int(0)));
    fields.put("active", Value::Bool((scheduled("schedule") || scheduled("interval")) && scheduled("deploymentId")));
    let platform = context.platform_db()?;
    let schedule =
        platform.get_document("schedules", &function.string_or_empty("scheduleId"), Vec::new(), false).await?;
    platform.authorization().skip(platform.update_document("schedules", schedule.id(), fields)).await?;

    activation::point_rules(context, "function", &function, &deployment).await?;

    context.event_param("functionId", function.id());
    context.event_param("deploymentId", deployment.id());

    model::render_one(context.render(), &FUNCTION, &function, context.function_attributes())
}
