//! Decisions before a provider call or a write.
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::{Document, datetime::Timestamp};

use super::schedule::Schedule;

pub(crate) struct Selection {
    pub runtime: String,
    pub framework: String,
    pub entrypoint: String,
    pub commands: String,
    pub schedule: Schedule,
    pub installation: Option<Document>,
}

pub(super) fn present(value: &str) -> bool {
    !matches!(value, "" | "0")
}

pub(super) async fn installation(context: &ActionContext<'_>, id: &str) -> Result<Option<Document>> {
    if !present(id) {
        return Ok(None);
    }
    let document = context.platform_db()?.get_document("installations", id, Vec::new(), false).await?;
    if document.is_empty() {
        return Err(Error::new(ErrorType::InstallationNotFound));
    }
    Ok(Some(document))
}

pub(super) fn check_owner(context: &ActionContext<'_>, installation: Option<&Document>) -> Result<()> {
    if installation.is_some_and(|doc| doc.string("projectId").as_ref() != Some(&context.project().id)) {
        return Err(Error::new(ErrorType::InstallationNotFound));
    }
    Ok(())
}

pub(super) fn check_repository(repository: &str, installation: &str, branch: &str) -> Result<()> {
    if present(repository) && (!present(installation) || !present(branch)) {
        return Err(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            r#"When connecting to VCS (Version Control System), you need to provide "installationId" and "providerBranch"."#,
        ));
    }
    Ok(())
}

pub(super) fn conflict() -> Error {
    Error::with_message(ErrorType::GeneralArgumentInvalid, r#"Set either "schedule" or "interval", not both."#)
}

impl Selection {
    pub(super) fn validate_runtime(
        &mut self,
        context: &mut ActionContext<'_>,
        stored: Option<&str>,
        inherited_framework: bool,
    ) -> Result<()> {
        // Clients resend the runtime on every update, so only a new or switched runtime is checked.
        if stored != Some(self.runtime.as_str()) {
            let mut allowed = context.config().functions_runtimes.iter().filter(|id| present(id)).peekable();
            if allowed.peek().is_some() && !allowed.any(|id| id == &self.runtime) {
                return Err(Error::with_message(
                    ErrorType::FunctionRuntimeUnsupported,
                    format!(r#"Runtime "{}" is not supported"#, self.runtime),
                ));
            }
        }
        if stored != Some(self.runtime.as_str())
            && let Some(reason) = context.runtime_stages().deprecation(&self.runtime, Timestamp::now(), "functions")
        {
            return Err(Error::with_message(ErrorType::FunctionRuntimeDeprecated, reason));
        }
        if self.framework.is_empty() {
            return Ok(());
        }
        let Some(catalog) = context.compute() else {
            return Err(context.refuse(appwrite_core::compute::Unavailable));
        };
        let Some(framework) = catalog.function_framework(&self.framework) else {
            if inherited_framework {
                self.framework.clear();
                return Ok(());
            }
            return Err(Error::with_message(
                ErrorType::GeneralArgumentInvalid,
                format!(r#"Framework "{}" is not supported."#, self.framework),
            ));
        };
        let (entrypoint, commands) = catalog.framework_defaults(framework, &self.runtime)?;
        if self.entrypoint.is_empty() {
            self.entrypoint = entrypoint.to_owned();
        }
        if self.commands.is_empty() {
            self.commands = commands.to_owned();
        }
        Ok(())
    }
}
