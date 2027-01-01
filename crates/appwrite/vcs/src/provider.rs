use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result, shadow};
use sha2::{Digest, Sha256};
use utopia_database::Document;
use utopia_database::datetime::Timestamp;
use utopia_system::env_or;
use utopia_vcs::{Bitbucket, Entire, Git, GitHub, GitLab, Gitea, Origin};

use crate::http::vcs::installations::owned;
use crate::unported::Unported;

pub(crate) fn failure(_: utopia_vcs::Error) -> Error {
    Error::new(ErrorType::GeneralProviderFailure)
}

enum Client {
    Github(Box<GitHub>),
    Other(Box<dyn Git>),
}

pub(crate) struct Provider {
    client: Client,
    pub id: String,
    pub row: Document,
}

// InstallationTokens::refreshForInstallation leaves GitHub to the App. PHP still
// owns token rotation and the associated identity writes for OAuth providers.
fn needs_php(row: &Document, provider: &str) -> bool {
    if !matches!(provider, "gitlab" | "gitea" | "bitbucket") {
        return provider != "github";
    }
    if matches!(row.string_or_empty("personalAccessToken").as_str(), "" | "0") {
        return true;
    }
    let expiry = row.string_or_empty("personalAccessTokenExpiry");
    if expiry.is_empty() {
        return false;
    }
    // InstallationTokens::EXPIRY_MARGIN. Defer ambiguous dates as well.
    Timestamp::parse(&expiry).is_none_or(|at| at <= Timestamp::now().add_seconds(300))
}

impl Provider {
    pub async fn load(ctx: &mut ActionContext<'_>, id: &str) -> Result<Self> {
        let row = owned(ctx, id).await?;
        let provider = row.string_or_empty("provider");
        if provider.is_empty() || provider == "0" {
            return Err(Error::with_message(
                ErrorType::GeneralArgumentInvalid,
                format!("Missing VCS provider for installation: {}", row.id()),
            ));
        }
        let personal = row.boolean("personal").unwrap_or_default();
        if ctx.is_shadow() || shadow::dry_run().is_some() || (personal && needs_php(&row, &provider)) {
            return Err(ctx.refuse(Unported::Provider));
        }
        let id = row.string_or_empty("providerInstallationId");
        let refresh = row.string_or_empty("personalRefreshToken");
        if personal && (refresh.is_empty() || refresh == "0") {
            let hash = Sha256::digest(format!("{}:{id}", ctx.project().sequence));
            if row.id() == hex::encode(&hash[..16]) {
                return Err(Error::new(ErrorType::InstallationNotFound));
            }
        }
        let cache = ctx.provider_cache();
        let mut client = match provider.as_str() {
            "github" => Client::Github(Box::new(GitHub::new(cache))),
            "origin" => Client::Other(Box::new(Origin::new(cache))),
            "entire" => {
                let mut adapter = Entire::new(cache);
                adapter.set_endpoint(
                    env_or("_APP_VCS_ENTIRE_ENDPOINT", "https://us.auth.entire.io").trim_end_matches('/'),
                );
                adapter.set_issuer(&env_or("_APP_VCS_ENTIRE_ISSUER", ""));
                Client::Other(Box::new(adapter))
            }
            "gitea" => {
                let mut adapter = Gitea::new(cache);
                let endpoint = env_or("_APP_VCS_GITEA_ENDPOINT", "");
                // PHP requires a configured Gitea endpoint. Never send a personal
                // installation token to the adapter's development default.
                if endpoint.trim().is_empty() {
                    return Err(ctx.refuse(Unported::Provider));
                }
                adapter.set_endpoint(endpoint.trim_end_matches('/'));
                Client::Other(Box::new(adapter))
            }
            "gitlab" => {
                let mut adapter = GitLab::new(cache);
                adapter.set_endpoint(env_or("_APP_VCS_GITLAB_ENDPOINT", "https://gitlab.com").trim_end_matches('/'));
                Client::Other(Box::new(adapter))
            }
            "bitbucket" => Client::Other(Box::new(Bitbucket::new(cache))),
            _ => return Err(ctx.refuse(Unported::Provider)),
        };
        let (key, app) = match provider.as_str() {
            "github" => (env_or("_APP_VCS_GITHUB_PRIVATE_KEY", ""), env_or("_APP_VCS_GITHUB_APP_ID", "")),
            "origin" => (env_or("_APP_VCS_ORIGIN_PRIVATE_KEY", ""), env_or("_APP_VCS_ORIGIN_CLIENT_ID", "")),
            "entire" => (env_or("_APP_VCS_ENTIRE_PRIVATE_KEY", ""), env_or("_APP_VCS_ENTIRE_PLUGIN", "")),
            _ => ("".into(), "".into()),
        };
        let adapter: &mut dyn Git = match &mut client {
            Client::Github(inner) => inner.as_mut(),
            Client::Other(inner) => inner.as_mut(),
        };
        let access = row.string_or_empty("personalAccessToken");
        adapter.initialize(&id, &key, Some(&app), Some(&access), Some(&refresh)).await.map_err(failure)?;
        Ok(Self { client, id, row })
    }

    pub fn git(&self) -> &dyn Git {
        match &self.client {
            Client::Github(inner) => inner.as_ref(),
            Client::Other(inner) => inner.as_ref(),
        }
    }

    pub async fn repository(&self, id: &str) -> Result<(String, String)> {
        let owner = self.git().owner_name(&self.id, Some(id.parse().unwrap_or_default())).await.map_err(failure)?;
        match self.git().repository_name(id).await {
            Ok(name) if !name.is_empty() && name != "0" => Ok((owner, name)),
            Ok(_) | Err(utopia_vcs::Error::RepositoryNotFound(_)) => {
                Err(Error::new(ErrorType::ProviderRepositoryNotFound))
            }
            Err(error) => Err(failure(error)),
        }
    }

    pub async fn branches(&self, owner: &str, repository: &str, search: &str) -> Result<Vec<utopia_vcs::Value>> {
        match &self.client {
            Client::Github(github) => github.list_branches_page(owner, repository, 100, 1, search).await,
            Client::Other(other) => other.list_branches(owner, repository).await,
        }
        .map_err(failure)
    }
}
