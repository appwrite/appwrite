//! The auth hook's console membership (PHP: `app/controllers/shared/api.php`,
//! the `api` group's auth hook: the admin roles of the `team` resource).

use utopia_database::Database;

use crate::Result;
use crate::auth::roles;
use crate::database::Project;
use crate::platform::context::{Context, Mode};
use crate::platform::hooks::resources::team::load_team;

/// The team whose membership roles an admin request takes: on the console,
/// the organization the route acts on (the `team` resource, when there is
/// one); elsewhere, in admin mode, the project's organization (`""` when it
/// has none, which no membership matches). `None` when no admin roles
/// apply.
pub(super) async fn admin_team(context: &Context, platform_db: &Database) -> Result<Option<String>> {
    if context.user.is_none() {
        return Ok(None);
    }
    if context.project.is_console() {
        return Ok(load_team(platform_db, context).await?.map(|(id, _)| id));
    }
    if context.mode != Mode::Admin {
        return Ok(None);
    }
    Ok(Some(load_team(platform_db, context).await?.map(|(id, _)| id).unwrap_or_default()))
}

/// The roles a membership grants over its organization and, unless it is the
/// console, over a project of it, each with its scopes. Only a role that
/// exists and has scopes counts, and none of [`roles::RESERVED`].
pub(super) fn granted(
    names: &[String],
    project_id: &str,
    scopes: impl Fn(&str) -> Vec<String>,
) -> Vec<(String, Vec<String>)> {
    let mut granted: Vec<(String, Vec<String>)> = Vec::new();
    for name in names {
        let role = if name.starts_with("project-") {
            // Role names carry no '-', so everything before the last '-'
            // must be exactly `project-{projectId}`: a prefix match would
            // leak a grant on project `app2` to project `app`.
            match name.rsplit_once('-') {
                Some((project, role))
                    if !project_id.is_empty()
                        && project_id != Project::CONSOLE
                        && project.strip_prefix("project-") == Some(project_id) =>
                {
                    role
                }
                _ => continue,
            }
        } else {
            name.as_str()
        };
        if roles::RESERVED.contains(&role) || granted.iter().any(|(known, _)| known == role) {
            continue;
        }
        let scopes = scopes(role);
        if !scopes.is_empty() {
            granted.push((role.to_owned(), scopes));
        }
    }
    granted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(membership: &[&str], project_id: &str) -> Vec<String> {
        let membership: Vec<String> = membership.iter().map(|name| (*name).to_owned()).collect();
        let scopes = |role: &str| match role {
            roles::OAUTH2_CLIENT => vec!["global".to_owned()],
            _ => roles::scopes(role).into_iter().map(str::to_owned).collect(),
        };
        granted(&membership, project_id, scopes).into_iter().map(|(name, _)| name).collect()
    }

    #[test]
    fn a_membership_grants_only_organization_roles() {
        assert_eq!(names(&["owner", "developer", "admin", "owner"], "app"), ["owner", "developer", "admin"]);
        for name in ["users", "guests", "keys", "oauth2_client", "system", "custom", ""] {
            assert!(names(&[name], "app").is_empty(), "{name}");
            assert!(names(&[&format!("project-app-{name}")], "app").is_empty(), "project-app-{name}");
        }
    }

    #[test]
    fn a_project_role_counts_for_its_project_only() {
        assert_eq!(names(&["project-app-developer"], "app"), ["developer"]);
        assert!(names(&["project-app2-developer", "project-developer"], "app").is_empty());
        assert!(names(&["project-console-owner"], "console").is_empty());
    }

    #[test]
    fn an_empty_id_refuses_every_project_name() {
        for name in ["Owner", " owner", "0"] {
            assert!(names(&[name], "app").is_empty(), "{name}");
        }
        assert!(names(&["project--owner"], "").is_empty());
        assert_eq!(names(&["project-a-b-owner"], "a-b"), ["owner"]);
        assert!(names(&["project-a-b-owner"], "a").is_empty());
    }
}
