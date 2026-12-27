//! The `project` resource (PHP: `app/init/resources/request.php`,
//! `$context->set('project'`; hooks.json `resource-project`).

use std::sync::Arc;

use serde_json::Value;
use utopia_database::Database;

use super::query_or_header;
use crate::Result;
use crate::database::Project;
use crate::platform::Group;
use crate::platform::context::Context;

/// The `project` resource for the `api` group: the project in the path of an
/// old project path ([`from_old_path`]), else the project the request
/// names (the `project` query parameter, then `X-Appwrite-Project`; never the
/// body), the console's when it names none. Returns the project the request
/// supplied (the mode compares it with the one resolved).
pub(in crate::platform) async fn resolve(context: &mut Context, platform_db: &Database) -> Result<String> {
    let state = context.state.clone();
    let supplied_project = requested(context);
    let project_id = from_old_path(context).unwrap_or_else(|| supplied_project.clone());
    if project_id.is_empty() || project_id == Project::CONSOLE {
        context.project = state.projects.console();
    } else {
        match state.projects.get(platform_db, &project_id).await? {
            Some(p) => context.project = p,
            None => {
                context.project = Arc::new(Project::empty());
                context.project_found = false;
            }
        }
    }
    Ok(supplied_project)
}

/// The `projectIdFromPath` resource: the route's `projectId` when the
/// request path is under `/v1/projects` or `/v1/organization/projects`.
pub(in crate::platform) fn from_path(context: &Context) -> String {
    path_project(&context.request.route_path(), &context.path_params)
}

/// The project in the path when the request came by an old path, `/v1/projects/:projectId/…`,
/// of a route that has moved elsewhere. It goes before the project the request names; `auth`
/// refuses a request that names another one.
pub(in crate::platform) fn from_old_path(context: &Context) -> Option<String> {
    Some(from_path(context)).filter(|project_id| !project_id.is_empty() && has_moved(context.route.path()))
}

/// Whether the route at `path`, its own, no longer names its project in the path.
fn has_moved(path: &str) -> bool {
    !path.starts_with("/v1/projects/") && !path.starts_with("/v1/organization/projects/")
}

fn path_project(path: &str, params: &[(String, Value)]) -> String {
    let segments: Vec<&str> = path.split('/').filter(|segment| !segment.is_empty()).collect();
    if !matches!(segments[..], ["v1", "projects", ..] | ["v1", "organization", "projects", ..]) {
        return String::new();
    }
    match params.iter().find(|(k, _)| k == "projectId") {
        Some((_, Value::String(id))) => id.clone(),
        _ => String::new(),
    }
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
    let project_id = from_old_path(context).unwrap_or_else(|| requested(context));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_from_path_only_under_projects() {
        let params = vec![("projectId".to_owned(), Value::String("p1".to_owned()))];
        assert_eq!(path_project("/v1/projects/p1/keys", &params), "p1");
        assert_eq!(path_project("//v1//projects/p1", &params), "p1");
        assert_eq!(path_project("/v1/organization/projects/p1", &params), "p1");
        assert_eq!(path_project("/v1/organization/keys/p1", &params), "");
        assert_eq!(path_project("/v1/users", &params), "");
        assert_eq!(path_project("/v1/projects", &[]), "");
    }

    #[test]
    fn only_a_moved_route_takes_its_project_from_an_old_path() {
        assert!(has_moved("/v1/project/platforms"));
        assert!(!has_moved("/v1/projects/:projectId/stages"));
        assert!(!has_moved("/v1/organization/projects/:projectId"));
    }
}
