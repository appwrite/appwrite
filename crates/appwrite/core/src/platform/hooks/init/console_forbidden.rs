//! Project services refuse the console (PHP: `app/controllers/general.php`,
//! the init hook of the `database`, `functions`, `sites` and `messaging`
//! groups; hooks.json `console-forbidden`), and so do the `project`, `webhooks`
//! and `alerts` groups, and Rust's `errors`. The `projects` and `escalations` groups refuse
//! everything else (PHP: each module's `Http/Init.php`).

use crate::Result;
use crate::database::Project;
use crate::error::{Error, ErrorType};
use crate::platform::Group;
use crate::platform::context::{Context, Mode};
use crate::platform::hooks::resources::team::load_team;

/// The groups of the project services the console has none of.
pub(in crate::platform) const CONSOLE_FORBIDDEN: [Group; 5] =
    [Group::Database, Group::Functions, Group::Sites, Group::Messaging, Group::Errors];

/// `general.php`'s init hook for the `database`, `functions`, `sites` and
/// `messaging` groups: the console project has no databases, functions,
/// sites or messaging, and a request that names no project is told so.
pub(in crate::platform) fn console_forbidden(context: &Context) -> Result<()> {
    refuse_console(context.route.groups(), &context.project.id, context.request.header_or_empty("x-appwrite-project"))
}

/// The `videos` group's init hook (`Modules/Videos/Http/Init.php`): a request that names no
/// project resolves to the console, whose database has no videos collections. The codecs are
/// the instance's configuration, not a project's.
pub(in crate::platform) fn videos_forbidden(context: &Context) -> Result<()> {
    if !context.route.has_group(Group::Videos) || context.project.id != Project::CONSOLE {
        return Ok(());
    }
    refuse_videos(context.route.path())
}

/// [`videos_forbidden`] for a route's path, on the console.
fn refuse_videos(path: &str) -> Result<()> {
    if path == "/v1/videos/codecs" {
        return Ok(());
    }
    Err(Error::new(if path.contains(":videoId") {
        ErrorType::VideoNotFound
    } else {
        ErrorType::GeneralAccessForbidden
    }))
}

/// [`console_forbidden`] for a route's groups, the project and the
/// `X-Appwrite-Project` header.
fn refuse_console(groups: &[Group], project_id: &str, header: &str) -> Result<()> {
    if !groups.iter().any(|g| CONSOLE_FORBIDDEN.contains(g)) || project_id != Project::CONSOLE {
        return Ok(());
    }
    let message = if header.is_empty() {
        "No Appwrite project was specified. Please specify your project ID when initializing your Appwrite SDK."
    } else {
        "This endpoint is not available for the console project. The Appwrite Console is a reserved project ID and cannot be used with the Appwrite SDKs and APIs. Please check if your project ID is correct."
    };
    Err(Error::with_message(ErrorType::GeneralAccessForbidden, message))
}

/// Groups whose routes act on the console's own data.
const CONSOLE_ONLY: &[Group] = &[Group::Projects, Group::Escalations];

/// Groups whose routes act on one project, which the console is not.
const PROJECT_ONLY: &[Group] = &[Group::Project, Group::Webhooks, Group::Alerts];

/// Organization/Http/Init.php runs after the API hooks and before parameter validation.
pub(in crate::platform) async fn organization(context: &Context) -> Result<()> {
    if !context.project.is_console() && context.key.is_none() && context.mode != Mode::Admin {
        return Err(Error::new(ErrorType::UserUnauthorized));
    }
    if load_team(&context.platform_db()?, context).await?.is_none() {
        return Err(Error::new(ErrorType::TeamNotFound));
    }
    Ok(())
}

/// The modules' own init hooks: a route answers in the console's context alone, or in any
/// project's but the console's. `auth` has already refused a project that does not exist.
pub(in crate::platform) fn project_context(context: &Context) -> Result<()> {
    refuse_project(context.route.groups(), &context.project.id)
}

/// [`project_context`] for a route's groups and the project.
fn refuse_project(groups: &[Group], project_id: &str) -> Result<()> {
    let refused = if project_id == Project::CONSOLE { PROJECT_ONLY } else { CONSOLE_ONLY };
    if groups.iter().any(|group| refused.contains(group)) {
        return Err(Error::new(ErrorType::GeneralAccessForbidden));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn console_is_refused_by_project_services() {
        assert!(refuse_console(&[Group::Api, Group::Users], Project::CONSOLE, "").is_ok());
        assert!(refuse_console(&[Group::Api, Group::Database], "project1", "project1").is_ok());
        let missing = refuse_console(&[Group::Api, Group::Database], Project::CONSOLE, "").unwrap_err();
        assert_eq!(missing.kind, ErrorType::GeneralAccessForbidden);
        assert!(missing.public_message().starts_with("No Appwrite project was specified."));
        let console = refuse_console(&[Group::Api, Group::Messaging], Project::CONSOLE, "console").unwrap_err();
        assert!(console.public_message().starts_with("This endpoint is not available for the console project."));
        for group in CONSOLE_FORBIDDEN {
            assert!(refuse_console(&[group], Project::CONSOLE, "").is_err());
        }
    }

    #[test]
    fn the_console_has_codecs_but_no_videos() {
        assert!(refuse_videos("/v1/videos/codecs").is_ok());
        assert_eq!(refuse_videos("/v1/videos").unwrap_err().kind, ErrorType::GeneralAccessForbidden);
        assert_eq!(refuse_videos("/v1/videos/:videoId/captions").unwrap_err().kind, ErrorType::VideoNotFound);
    }

    #[test]
    fn each_group_answers_only_in_its_own_context() {
        for (groups, own, other) in
            [(CONSOLE_ONLY, Project::CONSOLE, "project1"), (PROJECT_ONLY, "project1", Project::CONSOLE)]
        {
            for group in groups {
                assert!(refuse_project(&[Group::Api, *group], own).is_ok());
                let refused = refuse_project(&[Group::Api, *group], other).unwrap_err();
                assert_eq!(refused.kind, ErrorType::GeneralAccessForbidden);
            }
        }
        assert!(refuse_project(&[Group::Api], Project::CONSOLE).is_ok());
        assert!(refuse_project(&[Group::Api], "project1").is_ok());
    }
}
