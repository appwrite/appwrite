//! The `project` resource (PHP: `app/init/resources/request.php`,
//! `$context->set('project'`; hooks.json `resource-project`).

use std::sync::Arc;

use utopia_database::Database;

use super::query_or_header;
use crate::Result;
use crate::database::Project;
use crate::platform::Group;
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

/// The project the request names: PHP's `Request::getProject()`, plus the SigV4
/// access key fallback for `s3` routes (`app/init/resources/request.php`).
fn requested(context: &Context) -> String {
    let project_id = query_or_header(&context.request, "project", "x-appwrite-project");
    if !project_id.is_empty() || !context.route.has_group(Group::S3) {
        return project_id;
    }

    // S3 uses the Appwrite project ID as its SigV4 access key. Header-signed
    // requests carry the credential scope in Authorization; presigned URLs
    // carry it in the X-Amz-Credential query parameter.
    let authorization = context.request.header_line_or("authorization", "");
    let credential = extract_auth_credential(&authorization)
        .or_else(|| context.request.query_value("X-Amz-Credential").map(str::to_owned))
        .unwrap_or_default();
    credential.split('/').next().unwrap_or("").to_owned()
}

/// Extracts the value after `Credential=` up to the first whitespace or comma
/// (`preg_match('/Credential=([^\s,]+)/', $authorization)`).
fn extract_auth_credential(authorization: &str) -> Option<String> {
    let rest = authorization.split_once("Credential=")?.1;
    let value: String = rest.chars().take_while(|c| !c.is_whitespace() && *c != ',').collect();
    if value.is_empty() { None } else { Some(value) }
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
