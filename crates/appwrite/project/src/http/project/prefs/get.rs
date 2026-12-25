use crate::http::project::GROUPS;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::response::PreferencesModel;
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

params! { Params {} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/prefs",
    namespace: "project",
    name: "getPrefs", sdk: "getPrefs",
    scopes: &["project.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get project preferences",
    description: "Get the project preferences. Preferences are a key-value object stored on the project for anyone working on it.",
    auth: &["Admin","Key"],
    params: Params, responses: &[ok!("preferences")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, _params: Params) -> Result<Reply> {
    let prefs = ctx.project().document.json("prefs");

    Ok(ctx.ok(&PreferencesModel::from(&prefs)))
}
