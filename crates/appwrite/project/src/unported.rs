//! The requests of this service PHP serves.
use appwrite_core::Result;
use appwrite_core::platform::Context;
use appwrite_core::response::Version;
use appwrite_core::unported::{Reason, refuse};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Unported {
    ProjectFormat,
    Scopes,
}

impl Reason for Unported {
    fn name(self) -> &'static str {
        match self {
            Self::ProjectFormat => "projectFormat",
            Self::Scopes => "scopes",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Self::ProjectFormat => "This response format of a project is not available here.",
            Self::Scopes => "The scopes a project key may hold are not available here.",
        }
    }
}

/// Before 1.9.5 a project's answer has its keys, webhooks and OAuth2 providers too.
pub(crate) fn project_format(context: &mut Context) -> Result<()> {
    if context.older_format().is_some_and(|format| format < Version(1, 9, 5)) {
        return Err(refuse(context, Unported::ProjectFormat));
    }

    Ok(())
}
