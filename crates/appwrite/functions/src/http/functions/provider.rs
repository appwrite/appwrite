//! Keep repository changes and provider work on PHP until their side effects are ported.
use super::selection::{Selection, present};
use super::update;
use appwrite_core::Result;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ActionContext;
use utopia_database::Document;

#[derive(Clone, Copy)]
pub(super) struct ProviderWork;

impl appwrite_core::unported::Reason for ProviderWork {
    fn name(self) -> &'static str {
        "functionProvider"
    }

    fn message(self) -> &'static str {
        "PHP handles function repository changes and template deployments."
    }
}

pub(crate) struct Settings {
    pub repository: Option<String>,
    pub branch: String,
    pub root: String,
    pub silent: bool,
    pub comments: bool,
    pub deployments: bool,
    pub statuses: bool,
    pub branches: Vec<String>,
    pub paths: Vec<String>,
}

impl update::Params {
    /// An omitted repository on a connected function keeps its link. An explicit
    /// empty string disconnects it. Leave all explicit changes to PHP.
    pub(crate) async fn provider(
        &self,
        context: &mut ActionContext<'_>,
        function: &Document,
        selected: &mut Selection,
    ) -> Result<Settings> {
        let stored = function.string_or_empty("providerRepositoryId");
        let connected = present(&stored);
        if self.provider_repository_id.as_deref().is_some_and(|id| connected || present(id)) {
            return Err(context.refuse(ProviderWork));
        }

        let mut branch = self.provider_branch.clone();
        let mut root = self.provider_root_directory.clone();
        let repository = if connected {
            // PHP can repair a stale installation link even on an unrelated update.
            // Only keep the read-only path when the stored link is already current.
            let db = context.platform_db()?;
            let installation_id = function.string_or_empty("installationId");
            let link_id = function.string_or_empty("repositoryId");
            if !present(&installation_id) || !present(&link_id) {
                return Err(context.refuse(ProviderWork));
            }
            let installation = db.get_document("installations", &installation_id, Vec::new(), false).await?;
            if installation.is_empty() || installation.string("projectId").as_ref() != Some(&context.project().id) {
                return Err(context.refuse(ProviderWork));
            }
            let link = db.get_document("repositories", &link_id, Vec::new(), false).await?;
            if link.string("providerRepositoryId").as_ref() != Some(&stored)
                || link.string("installationInternalId") != Some(installation.sequence_text())
            {
                return Err(context.refuse(ProviderWork));
            }
            selected.installation = Some(installation);
            if !present(&branch) {
                branch = function.string_or_empty("providerBranch");
            }
            if !present(&root) {
                root = function.string_or_empty("providerRootDirectory");
            }
            Some(stored)
        } else {
            self.provider_repository_id.clone()
        };

        Ok(Settings {
            repository,
            branch,
            root,
            silent: self
                .provider_silent_mode
                .unwrap_or_else(|| function.boolean("providerSilentMode").unwrap_or(false)),
            comments: self.provider_comments.unwrap_or_else(|| function.boolean("providerComments").unwrap_or(true)),
            deployments: self
                .provider_deployments
                .unwrap_or_else(|| function.boolean("providerDeployments").unwrap_or(true)),
            statuses: self.provider_statuses.unwrap_or_else(|| function.boolean("providerStatuses").unwrap_or(true)),
            branches: self.provider_branches.clone().unwrap_or_else(|| function.strings("providerBranches")),
            paths: self.provider_paths.clone().unwrap_or_else(|| function.strings("providerPaths")),
        })
    }
}
