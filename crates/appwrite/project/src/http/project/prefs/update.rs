use crate::http::project::*;
use appwrite_core::platform::params::Assoc;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::response::PreferencesModel;
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::{Document, Value};

params! { Params {
    prefs: param!("prefs", Assoc, "Prefs key-value JSON object."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/prefs",
    namespace: "project",
    name: "updatePrefs", sdk: "updatePrefs",
    scopes: &["project.write"],
    audit: Some(Audit { event: "project.prefs.update", resource: "project/{project.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project preferences",
    description: "Update the project preferences. The object you pass is stored as is and replaces any previous value. The maximum allowed prefs size is 64kB and throws an error if exceeded.",
    auth: &["Admin","Key"],
    params: Params, responses: &[ok!("preferences")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let fields = match Value::from_json(&params.prefs) {
        Value::Array(fields) | Value::Object(fields) => fields,
        _ => return Err(Error::new(ErrorType::DocumentInvalidStructure)),
    };
    let prefs = Document::new(fields)
        .map_err(|error| Error::with_message(ErrorType::DocumentInvalidStructure, error.message().to_owned()))?;
    let prefs = Value::Array(prefs.array_copy());
    let answer = Some(prefs.to_json());

    let mut updates = Document::default();
    updates.put("prefs", prefs);
    ctx.update_project(updates).await?;

    Ok(ctx.ok(&PreferencesModel::from(&answer)))
}
