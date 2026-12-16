//! The `project` resource (PHP: `app/init/resources/request.php`,
//! `$context->set('project'`; hooks.json `resource-project`).

use std::sync::Arc;

use utopia_database::Database;

use super::query_or_header;
use crate::Result;
use crate::database::Project;
use crate::platform::context::Context;

/// The `project` resource for the `api` group: the project the request
/// names (the `project` query parameter, then `X-Appwrite-Project`; never the
/// body), the console's when it names none. Returns the project the request
/// supplied (the mode compares it with the one resolved).
pub(in crate::platform) async fn resolve(context: &mut Context, platform_db: &Database) -> Result<String> {
    let state = context.state.clone();
    let supplied_project = requested(context);
    if supplied_project.is_empty() || supplied_project == Project::CONSOLE {
        context.project = state.projects.console();
    } else {
        match state.projects.get(platform_db, &supplied_project).await? {
            Some(p) => context.project = p,
            None => {
                context.project = Arc::new(Project::empty());
                context.project_found = false;
            }
        }
    }
    Ok(supplied_project)
}

/// The project the request names: PHP's `Request::getProject()`.
fn requested(context: &Context) -> String {
    query_or_header(&context.request, "project", "x-appwrite-project")
}

/// The `project` resource alone (for routes outside the `api` group).
pub(in crate::platform) async fn resolve_alone(context: &mut Context) {
    let Ok(platform_db) = context.platform_db() else { return };
    let project_id = requested(context);
    if project_id.is_empty() || project_id == Project::CONSOLE {
        return;
    }
    match context.state.projects.get(&platform_db, &project_id).await {
        Ok(Some(p)) => context.project = p,
        _ => {
            context.project = Arc::new(Project::empty());
            context.project_found = false;
        }
    }
}
