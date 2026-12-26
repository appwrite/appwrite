//! The requests of this service PHP serves.
use appwrite_core::unported::Reason;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Unported {
    ProjectFormat,
}

impl Reason for Unported {
    fn name(self) -> &'static str {
        "projectFormat"
    }

    fn message(self) -> &'static str {
        "This response format of a project is not available here."
    }
}
