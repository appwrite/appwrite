//! Project services refuse the console (PHP: `app/controllers/general.php`,
//! the init hook of the `database`, `functions`, `sites` and `messaging`
//! groups; hooks.json `console-forbidden`), and so does the `project` group
//! (PHP: `Modules/Project/Http/Init.php`). The `projects` group refuses
//! everything else (PHP: `Modules/Projects/Http/Init.php`).

use crate::Result;
use crate::database::Project;
use crate::error::{Error, ErrorType};
use crate::platform::Group;
use crate::platform::context::Context;

/// The groups of the project services the console has none of.
pub(in crate::platform) const CONSOLE_FORBIDDEN: [Group; 4] =
    [Group::Database, Group::Functions, Group::Sites, Group::Messaging];

/// `general.php`'s init hook for the `database`, `functions`, `sites` and
/// `messaging` groups: the console project has no databases, functions,
/// sites or messaging, and a request that names no project is told so.
pub(in crate::platform) fn console_forbidden(context: &Context) -> Result<()> {
    refuse_console(context.route.groups(), &context.project.id, context.request.header_or_empty("x-appwrite-project"))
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

/// The init hooks of the `projects` group, whose routes manage projects from the console and
/// answer only in its context, and of the `project` group, whose routes never answer there.
pub(in crate::platform) fn project_context(context: &Context) -> Result<()> {
    refuse_project(context.route.groups(), &context.project.id)
}

/// [`project_context`] for a route's groups and the project.
fn refuse_project(groups: &[Group], project_id: &str) -> Result<()> {
    let other = if project_id == Project::CONSOLE { Group::Project } else { Group::Projects };
    if groups.contains(&other) {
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
    fn projects_answer_only_in_the_console_and_project_never_there() {
        assert!(refuse_project(&[Group::Api, Group::Projects], Project::CONSOLE).is_ok());
        assert!(refuse_project(&[Group::Api, Group::Project], "project1").is_ok());
        let refused = refuse_project(&[Group::Api, Group::Projects], "project1").unwrap_err();
        assert_eq!(refused.kind, ErrorType::GeneralAccessForbidden);
        let refused = refuse_project(&[Group::Api, Group::Project], Project::CONSOLE).unwrap_err();
        assert_eq!(refused.kind, ErrorType::GeneralAccessForbidden);
    }
}
