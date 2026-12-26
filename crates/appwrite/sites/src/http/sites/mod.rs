//! `Modules/Sites/Http/Sites`, and what its writes check alike.

use appwrite_core::database::documents::{is_text, sequence_text, text};
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::{Database, Document, Value};

pub mod create;
pub mod delete;
pub mod deployment;
pub mod get;
pub mod list;
pub mod update;

fn scope_not_held() -> Error {
    Error::with_message(ErrorType::GeneralUnauthorizedScope, "An API key cannot grant scopes it does not hold.")
}

/// Whether `framework` renders with `adapter`.
fn supports(context: &ActionContext<'_>, framework: &str, adapter: &str) -> bool {
    context
        .site_frameworks()
        .into_iter()
        .flatten()
        .find(|entry| entry.key == framework)
        .is_some_and(|entry| entry.adapters.iter().any(|entry| entry.key == adapter))
}

/// Refuses an adapter `framework` does not have; an empty one is detected by the build.
fn check_adapter(context: &ActionContext<'_>, framework: &str, adapter: &str) -> Result<()> {
    if adapter.is_empty() || supports(context, framework, adapter) {
        return Ok(());
    }
    Err(Error::with_message(ErrorType::GeneralArgumentInvalid, "Adapter not supported for the selected framework."))
}

/// The installation `id`, or an empty document for no ID.
async fn installation(db: &Database, id: &str) -> Result<Document> {
    if id.is_empty() {
        return Ok(Document::default());
    }
    let installation = db.get_document("installations", id, Vec::new(), false).await?;
    if installation.is_empty() {
        return Err(Error::new(ErrorType::InstallationNotFound));
    }
    Ok(installation)
}

/// Refuses another project's installation.
fn check_owner(context: &ActionContext<'_>, installation: &Document) -> Result<()> {
    if installation.is_empty() || is_text(installation, "projectId", &context.project().id) {
        return Ok(());
    }
    Err(Error::new(ErrorType::InstallationNotFound))
}

/// Refuses a repository without the installation and the branch it is linked through.
fn check_connection(repository: &str, installation: &str, branch: &str) -> Result<()> {
    if repository.is_empty() || !(installation.is_empty() || branch.is_empty()) {
        return Ok(());
    }
    Err(Error::with_message(
        ErrorType::GeneralArgumentInvalid,
        "When connecting to VCS (Version Control System), you need to provide \"installationId\" and \"providerBranch\".",
    ))
}

/// `$document->getSequence()` for an attribute: `null` for an empty document.
fn internal_id(document: &Document) -> Value {
    text((!document.is_empty()).then(|| sequence_text(document)).as_deref())
}
