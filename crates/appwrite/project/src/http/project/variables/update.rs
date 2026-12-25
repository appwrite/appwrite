use super::store;
use crate::http::project::inputs::{UpdatedFlag, UpdatedText, UpdatedVariableKey};
use crate::http::project::*;
use crate::model::{Variable, VariableRow};
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::Document;

params! { Params {
    variable_id: param!("variableId", ProjectUid, "Variable unique ID."),
    key: param!("key", UpdatedVariableKey, "Variable key. Letters, digits and underscores only, must not start with a digit. Max length: 255 chars."),
    value: param!("value", UpdatedText(8192, 0), "Variable value. Max length: 8192 chars."),
    secret: param!("secret", UpdatedFlag, "Secret variables can be updated or deleted, but only projects can read them during build and runtime."),
    description: param!("description", UpdatedText(1024, 0), "Optional description for the variable."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/variables/:variableId",
    namespace: "project",
    name: "updateProjectVariable", sdk: "updateVariable",
    scopes: &["project.write"],
    event: Some("variables.[variableId].update"),
    audit: Some(Audit { event: "project.variable.update", resource: "project.variable/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project variable",
    description: "Update variable by its unique ID.",
    group: "variables", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("variable")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { variable_id, key, value, secret, description } = params;

    let db = ctx.db()?;
    let changes_deployments = key.is_some() || value.is_some() || secret.is_some();
    let is_empty = !changes_deployments && description.is_none();

    let mut updates = Document::default();
    if let Some(key) = key {
        updates.put("key", key.as_str().into());
        updates.put("search", store::search_text(&variable_id, &key).as_str().into());
    }
    if let Some(value) = value {
        updates.put("value", value.as_str().into());
    }
    if let Some(secret) = secret {
        updates.put("secret", secret.into());
    }
    if let Some(description) = description {
        updates.put("description", description.as_str().into());
    }

    ctx.commit();
    let transaction = db.with_transaction(|| async {
        let variable = VariableRow(db.get_document(store::COLLECTION, &variable_id, Vec::new(), true).await?);
        if !variable.is_of_project() {
            return Ok(Err(ErrorType::VariableNotFound));
        }
        if secret == Some(false) && variable.0.boolean("secret") == Some(true) {
            return Ok(Err(ErrorType::VariableCannotUnsetSecret));
        }
        if is_empty {
            return Ok(Err(ErrorType::GeneralArgumentInvalid));
        }
        db.update_document(store::COLLECTION, variable.0.id(), updates.clone()).await.map(Ok)
    });
    let updated = transaction.await.map_err(store::refusal)?.map_err(Error::new)?;
    if changes_deployments {
        store::mark_outdated(&db).await?;
    }
    ctx.event_param("variableId", updated.id());

    Ok(ctx.ok(&Variable::new(&updated, ctx.render())))
}
