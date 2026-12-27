use super::store;
use crate::http::project::inputs::{Description, Secret, VariableKey, VariableValue};
use crate::http::project::*;
use crate::model::Variable;
use appwrite_core::Result;
use appwrite_core::database::{documents, unique_id};
use appwrite_core::platform::params::ProjectCustomId;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use utopia_database::Document;

params! { Params {
    variable_id: param!("variableId", ProjectCustomId, "Variable unique ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    key: param!("key", VariableKey, "Variable key. Letters, digits and underscores only, must not start with a digit. Max length: 255 chars."),
    value: param!("value", VariableValue, "Variable value. Max length: 8192 chars."),
    secret: param!("secret", Secret, "Secret variables can be updated or deleted, but only projects can read them during build and runtime."),
    description: param!("description", Description, "Optional description for the variable."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/variables",
    namespace: "project",
    name: "createProjectVariable", sdk: "createVariable",
    scopes: &["project.write"],
    event: Some("variables.[variableId].create"),
    audit: Some(Audit { event: "project.variable.create", resource: "project.variable/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Create project variable",
    description: "Create a new project environment variable. These variables can be accessed by all functions and sites in the project.",
    group: "variables", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "variable")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { variable_id, key, value, secret, description } = params;

    let id = if variable_id == "unique()" { unique_id() } else { variable_id };
    let variable = Document::from_pairs([
        ("$id", id.as_str().into()),
        ("$permissions", documents::strings(&[])),
        ("resourceInternalId", "".into()),
        ("resourceId", "".into()),
        ("resourceType", "project".into()),
        ("key", key.as_str().into()),
        ("value", value.as_str().into()),
        ("secret", secret.into()),
        ("description", description.as_str().into()),
        ("search", store::search_text(&id, &key).as_str().into()),
    ])?;

    let db = ctx.db()?;
    ctx.commit();
    let created = db.create_document(store::COLLECTION, variable).await.map_err(store::refusal)?;
    store::mark_outdated(&db).await?;
    ctx.event_param("variableId", created.id());

    Ok(ctx.created(&Variable::new(&created, ctx.render())))
}
