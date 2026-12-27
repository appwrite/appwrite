use appwrite_core::database::documents::{Attributes, is_text};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params};
use utopia_database::value::to_plain;
use utopia_database::{Database, Document, Kind, Query, Value};
use utopia_http::Method;

use crate::unported::Unported;
use crate::{GROUPS, LABELS};

params! { Params {
    function_id: param!("functionId", ProjectUid, "Function ID."),
    deployment_id: param!("deploymentId", ProjectUid, "Deployment ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/functions/:functionId/deployments/:deploymentId",
    namespace: "functions",
    name: "deleteDeployment",
    sdk: "deleteDeployment",
    scopes: &["functions.write"],
    event: Some("functions.[functionId].deployments.[deploymentId].delete"),
    audit: Some(Audit { event: "deployment.delete", resource: "function/{request.functionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Delete deployment",
    description: "Delete a code deployment by its unique ID.",
    group: "deployments",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = context.db()?;
    let function = crate::http::find_function(&db, &params.function_id).await?;
    let mut deployment = db.get_document("deployments", &params.deployment_id, Vec::new(), false).await?;
    // Untyped deployments predate Sites and belong to Functions.
    let typed = deployment.get("resourceType").is_some_and(|value| to_plain(value).truthy());
    if !is_text(&deployment, "resourceId", function.id())
        || (typed && !is_text(&deployment, "resourceType", "functions"))
    {
        return Err(Error::new(ErrorType::DeploymentNotFound));
    }

    // PHP accounts for untyped deployments separately and handles build and provider cleanup.
    if !typed
        || !matches!(deployment.string_or_empty("status").as_str(), "ready" | "failed" | "canceled")
        || !deployment.string_or_empty("providerCommitHash").is_empty()
        || !deployment.string_or_empty("providerCommentId").is_empty()
    {
        return Err(context.refuse(Unported::DeploymentCleanup));
    }

    context.commit();
    remove(&db, deployment.id()).await?;
    if is_text(&function, "latestDeploymentId", deployment.id()) {
        let latest = db
            .find_one(
                "deployments",
                vec![
                    Query::equal("resourceType", ["functions"]),
                    Query::equal("resourceInternalId", [function.sequence_text().as_str()]),
                    Query::order_desc("$createdAt", None),
                ],
            )
            .await?;
        let mut fields = Document::empty();
        fields.put("latestDeploymentCreatedAt", latest.created_at().map_or(Value::Null, Value::from));
        fields.put("latestDeploymentInternalId", Value::from(latest.sequence_text().as_str()));
        fields.put("latestDeploymentId", Value::from(latest.id()));
        fields.put("latestDeploymentStatus", Value::from(latest.string_or_empty("status").as_str()));
        db.update_document("functions", function.id(), fields).await?;
    }
    if is_text(&function, "deploymentId", deployment.id()) {
        let mut fields = Document::empty();
        fields.put("deploymentId", Value::from(""));
        fields.put("deploymentInternalId", Value::from(""));
        fields.put("deploymentCreatedAt", Value::from(""));
        db.update_document("functions", function.id(), fields).await?;
    }

    context.event_param("functionId", function.id());
    context.event_param("deploymentId", deployment.id());
    deployment.put("$sequence", Value::from(deployment.sequence_text().as_str()));
    context.enqueue_delete_required("document", php_std::Value::Array(deployment.plain_copy()).to_json()).await?;
    Ok(context.no_content())
}

async fn remove(db: &Database, id: &str) -> Result<()> {
    let mut attempts = 0;
    loop {
        attempts += 1;
        match db.delete_document("deployments", id).await {
            Ok(true) => return Ok(()),
            Ok(false) => {
                return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove deployment from DB"));
            }
            Err(error) if attempts < 3 && (error.is_a(Kind::Transaction) || error.is_a(Kind::Unconfirmed)) => {
                // A commit whose result was lost may already have removed the deployment.
                if db.get_document("deployments", id, Vec::new(), true).await?.is_empty() {
                    return Ok(());
                }
            }
            Err(error) => return Err(error.into()),
        }
    }
}
