#[derive(Clone, Copy)]
struct MissingCatalog;

impl appwrite_core::unported::Reason for MissingCatalog {
    fn name(self) -> &'static str {
        "console-scopes-unavailable"
    }

    fn message(self) -> &'static str {
        "The scope catalog is unavailable."
    }
}

pub mod organization;
pub mod project;
