//! The auth hook's console membership (PHP: `app/controllers/shared/api.php`,
//! the `api` group's auth hook: the admin roles of the `team` resource).

use serde_json::Value;
use utopia_database::Database;

use crate::Result;
use crate::platform::context::{Context, Mode};
use crate::platform::hooks::resources::team::load_team;

/// The team whose membership roles an admin request takes: on the console,
/// the organization the route acts on (the `team` resource, when there is
/// one); elsewhere, in admin mode, the project's organization. A project
/// whose organization cannot be found gives `""`, which no membership
/// matches. `None` when no admin roles apply.
pub(super) async fn admin_team(context: &Context, platform_db: &Database) -> Result<Option<String>> {
    if context.user.is_none() {
        return Ok(None);
    }
    if context.project.is_console() {
        return Ok(match load_team(platform_db, context).await? {
            Some((id, _)) => Some(id),
            None if names_project(context, platform_db).await? => Some(String::new()),
            None => None,
        });
    }
    if context.mode != Mode::Admin {
        return Ok(None);
    }
    Ok(Some(load_team(platform_db, context).await?.map(|(id, _)| id).unwrap_or_default()))
}

/// Whether the console route acts on a project that exists.
async fn names_project(context: &Context, platform_db: &Database) -> Result<bool> {
    if !context.route.path().starts_with("/v1/projects/:projectId") {
        return Ok(false);
    }
    let project_id = match context.path_params.iter().find(|(name, _)| name == "projectId") {
        Some((_, Value::String(id))) => id.clone(),
        Some((_, Value::Number(id))) => id.to_string(),
        _ => return Ok(false),
    };
    if project_id.is_empty() {
        return Ok(false);
    }
    let authorization = platform_db.authorization();
    let project = authorization.skip(platform_db.get_document("projects", &project_id, Vec::new(), false)).await?;
    Ok(!project.is_empty())
}
