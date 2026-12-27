pub mod create;
pub mod delete;
pub mod get;
pub mod list;
pub mod namespaces;

use appwrite_core::database::documents::is_text;
use appwrite_core::platform::{ActionContext, Labels};
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::Document;

mod model;

pub(crate) const LABELS: Labels = Labels { resource_type: Some("vcs"), ..Labels::NONE };

pub(crate) async fn owned(ctx: &ActionContext<'_>, id: &str) -> Result<Document> {
    let platform = ctx.platform_db()?;
    let row = platform.get_document("installations", id, Vec::new(), false).await?;
    let project = &ctx.project().sequence;
    if row.is_empty() || project.is_empty() || !is_text(&row, "projectInternalId", project) {
        return Err(Error::new(ErrorType::InstallationNotFound));
    }
    Ok(row)
}

fn roles(ctx: &ActionContext<'_>) -> Vec<String> {
    let Some(user) = ctx.roles_user() else {
        return if ctx.is_key() { Vec::new() } else { vec!["guests".into()] };
    };
    let mut roles = user.roles();
    if ctx.is_key() {
        roles.retain(|role| !role.starts_with("user:") && role != "users" && !role.starts_with("users/"));
    }
    roles
}

// Admin mode skips database authorization. Reuse still requires read access to the source project.
fn readable(project: &Document, roles: &[String]) -> Result<bool> {
    Ok(project.permissions_by_type("read")?.iter().any(|role| roles.contains(role)))
}

pub(crate) fn text(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(value) => value.clone(),
        serde_json::Value::Number(value) => value.to_string(),
        _ => String::new(),
    }
}
