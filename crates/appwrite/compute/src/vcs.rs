//! The Git provider a resource is linked to: its client (`Appwrite\Vcs\Factory`), the repository
//! (`Compute\Base::resolveInstallationRepository()`) and the link itself.
use std::sync::Arc;

use crate::locks::Lock;
use appwrite_core::config::Config;
use appwrite_core::database::documents::{Attributes, sequence_text, strings};
use appwrite_core::database::unique_id;
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};
use serde_json::Value as Json;
use sha2::{Digest, Sha256};
use utopia_database::{Document, Query};
use utopia_vcs::{Bitbucket, Entire, Git, GitHub, GitLab, Gitea, Origin, WebhookScope};

/// Whether this process has what the provider of `installation` asks of it. One that does not is
/// not told apart from a server without the provider, so its requests are PHP's to answer.
pub fn is_configured(config: &Config, installation: &Document) -> bool {
    let vcs = &config.vcs;
    match installation.string_or_empty("provider").as_str() {
        "github" => !vcs.github_app_id.is_empty() && !vcs.github_private_key.expose().is_empty(),
        "gitea" => !vcs.gitea_endpoint.is_empty() && !vcs.gitea_webhook_secret.expose().is_empty(),
        "gitlab" => !vcs.gitlab_webhook_secret.expose().is_empty(),
        "bitbucket" => !vcs.bitbucket_webhook_secret.expose().is_empty(),
        "origin" => !vcs.origin_client_id.is_empty() && !vcs.origin_private_key.expose().is_empty(),
        "entire" => {
            !vcs.entire_plugin.is_empty()
                && !vcs.entire_private_key.expose().is_empty()
                && !vcs.entire_issuer.is_empty()
        }
        _ => true,
    }
}

/// `$vcsFactory->fromInstallation($installation)`.
pub async fn adapter(context: &ActionContext<'_>, installation: &Document) -> Result<Box<dyn Git>> {
    adapter_for(context.config(), context.cache(), installation).await
}

/// Creates an installation client for a worker or an API request.
pub async fn adapter_for(
    config: &Config,
    cache: Arc<utopia_cache::Cache>,
    installation: &Document,
) -> Result<Box<dyn Git>> {
    if installation.is_empty() {
        return Err(Error::new(ErrorType::InstallationNotFound));
    }
    let provider = installation.string_or_empty("provider");
    if provider.is_empty() {
        let message = format!("Missing VCS provider for installation: {}", installation.id());
        return Err(Error::with_message(ErrorType::GeneralArgumentInvalid, message));
    }
    let provider_installation_id = installation.string_or_empty("providerInstallationId");
    // Personal installations were once copied into other projects under this ID, without the owner's
    // tokens. Nothing can be done with such a copy.
    let copy = format!("{}:{provider_installation_id}", installation.string_or_empty("projectInternalId"));
    if installation.boolean("personal").unwrap_or(false)
        && installation.string_or_empty("personalRefreshToken").is_empty()
        && installation.id() == &hex::encode(Sha256::digest(copy))[..32]
    {
        return Err(Error::new(ErrorType::InstallationNotFound));
    }

    let (mut adapter, private_key, app_id) = provider_adapter(config, cache, &provider)?;
    let access_token = installation.string_or_empty("personalAccessToken");
    let refresh_token = installation.string_or_empty("personalRefreshToken");
    adapter
        .initialize(&provider_installation_id, private_key, Some(app_id), Some(&access_token), Some(&refresh_token))
        .await
        .map_err(failure)?;
    Ok(adapter)
}

/// Repository URL as rendered by the uninitialized PHP provider adapter.
pub(crate) fn provider_url(
    context: &ActionContext<'_>,
    provider: &str,
    owner: &str,
    repository: &str,
) -> Result<String> {
    let (adapter, _, _) = provider_adapter(context.config(), context.cache(), provider)?;
    Ok(adapter.repository_url(owner, repository))
}

fn provider_adapter<'a>(
    config: &'a Config,
    cache: Arc<utopia_cache::Cache>,
    provider: &str,
) -> Result<(Box<dyn Git>, &'a str, &'a str)> {
    let vcs = &config.vcs;
    let adapter: (Box<dyn Git>, &str, &str) = match provider {
        "github" => (Box::new(GitHub::new(cache)), vcs.github_private_key.expose(), &vcs.github_app_id),
        "gitlab" => {
            let mut adapter = GitLab::new(cache);
            adapter.set_endpoint(vcs.gitlab_endpoint.trim_end_matches('/'));
            (Box::new(adapter), "", "")
        }
        "gitea" => {
            let mut adapter = Gitea::new(cache);
            if !vcs.gitea_endpoint.is_empty() {
                adapter.set_endpoint(vcs.gitea_endpoint.trim_end_matches('/'));
            }
            (Box::new(adapter), "", "")
        }
        "bitbucket" => (Box::new(Bitbucket::new(cache)), "", ""),
        "origin" => (Box::new(Origin::new(cache)), vcs.origin_private_key.expose(), &vcs.origin_client_id),
        "entire" => {
            let mut adapter = Entire::new(cache);
            adapter.set_endpoint(vcs.entire_endpoint.trim_end_matches('/'));
            if !vcs.entire_issuer.is_empty() {
                adapter.set_issuer(&vcs.entire_issuer);
            }
            (Box::new(adapter), vcs.entire_private_key.expose(), &vcs.entire_plugin)
        }
        _ => {
            let message = format!("Unsupported VCS provider: {provider}");
            return Err(Error::with_message(ErrorType::GeneralArgumentInvalid, message));
        }
    };
    Ok(adapter)
}

/// An exception of the provider's client nothing caught, as the error hook answers it.
fn failure(error: utopia_vcs::Error) -> Error {
    let code = u16::try_from(error.code()).ok().filter(|code| *code != 0).unwrap_or(500);
    Error::with_code(ErrorType::GeneralUnknown, error.to_string(), code)
}

/// A repository as its provider names it now.
pub struct Repository {
    pub owner: String,
    pub name: String,
}

/// The repository `id` of `installation`, or `provider_repository_not_found`.
pub async fn repository(adapter: &dyn Git, installation: &Document, id: &str) -> Result<Repository> {
    find(adapter, &installation.string_or_empty("providerInstallationId"), id).await.map_err(|error| match error {
        utopia_vcs::Error::RepositoryNotFound(_) => Error::new(ErrorType::ProviderRepositoryNotFound),
        error => failure(error),
    })
}

async fn find(adapter: &dyn Git, installation_id: &str, id: &str) -> utopia_vcs::Result<Repository> {
    let not_found = || utopia_vcs::Error::RepositoryNotFound("Repository not found.".to_owned());
    // `(int)`: a Bitbucket ID is no number, and its adapter does not read it.
    let owner = adapter.owner_name(installation_id, Some(id.parse().unwrap_or(0))).await?;
    let name = adapter.repository_name(id).await?;
    // Webhooks of the whole installation are matched by repository ID, so the repository must
    // belong to this installation.
    if adapter.supported_webhook_scopes().contains(&WebhookScope::Installation) {
        let repository = adapter.repository(&owner, &name).await?.to_json();
        let found = match &repository["id"] {
            Json::String(found) => found.clone(),
            Json::Number(found) => found.to_string(),
            _ => String::new(),
        };
        if found != id {
            return Err(not_found());
        }
        if !adapter.has_access_to_all_repositories().await? {
            adapter.installation_repository(&name).await?;
        }
    }
    Ok(Repository { owner, name })
}

/// Links `resource`, a `kind` (`site`, `function`), to the repository `id` of `installation`, and
/// returns the link. Without the webhook that tells of its pushes there is none.
pub async fn link(
    context: &ActionContext<'_>,
    adapter: &dyn Git,
    installation: &Document,
    resource: &Document,
    kind: &str,
    id: &str,
    repository: &Repository,
) -> Result<Document> {
    let db = context.platform_db()?;
    let project = context.project();
    let link = Document::from_pairs([
        ("$id", unique_id().as_str().into()),
        ("$permissions", strings(&context.compute_permissions())),
        ("installationId", installation.id().into()),
        ("installationInternalId", sequence_text(installation).as_str().into()),
        ("projectId", project.id.as_str().into()),
        ("projectInternalId", project.sequence.as_str().into()),
        ("providerRepositoryId", id.into()),
        ("resourceId", resource.id().into()),
        ("resourceInternalId", sequence_text(resource).as_str().into()),
        ("resourceType", kind.into()),
        ("providerPullRequestIds", strings(&[])),
    ])?;
    let scopes = adapter.supported_webhook_scopes();
    if scopes.contains(&WebhookScope::Installation) || !scopes.contains(&WebhookScope::Repository) {
        return Ok(db.create_document("repositories", link).await?);
    }

    // PHP's RepositoryWebhooks::link takes the same lock before inserting its row.
    let sequence = sequence_text(installation);
    let digest = hex::encode(Sha256::digest(format!("{sequence}:{id}")));
    let key = format!("hook-{}", &digest[..30]);
    let lock = Lock::acquire(&db, &key).await.map_err(|_| Error::new(ErrorType::GeneralResourceLocked))?;
    let result = async {
        let read = db.with_transaction(|| {
            db.find_one(
                "repositories",
                vec![
                    Query::equal("installationInternalId", [sequence.as_str()]),
                    Query::equal("providerRepositoryId", [id]),
                ],
            )
        });
        let existing = db.authorization().skip(read).await?;
        if !lock.is_held(&db, &key).await? {
            return Err(Error::new(ErrorType::GeneralResourceLocked));
        }
        let link = db.create_document("repositories", link).await?;
        if existing.is_empty()
            && let Err(error) = create_webhook(context.config(), adapter, installation, repository).await
        {
            db.delete_document("repositories", link.id()).await?;
            return Err(error);
        }
        Ok(link)
    }
    .await;
    lock.release(&db).await;
    result
}

async fn create_webhook(
    config: &Config,
    adapter: &dyn Git,
    installation: &Document,
    repository: &Repository,
) -> Result<()> {
    let vcs = &config.vcs;
    let provider = installation.string_or_empty("provider");
    let secret = match provider.as_str() {
        "gitlab" => vcs.gitlab_webhook_secret.expose(),
        "gitea" => vcs.gitea_webhook_secret.expose(),
        "bitbucket" => vcs.bitbucket_webhook_secret.expose(),
        _ => "",
    };
    adapter
        .create_webhook(
            &repository.owner,
            &repository.name,
            &webhook_url(config, &provider),
            secret,
            adapter.default_webhook_events(),
        )
        .await
        .map_err(|error| {
            let message = format!("Failed to create repository webhook: {error}");
            Error::with_message(ErrorType::GeneralProviderFailure, message)
        })?;
    Ok(())
}

fn webhook_url(config: &Config, provider: &str) -> String {
    let endpoint = match config.vcs.webhook_url.as_str() {
        "" => format!("{}://{}", config.link_scheme, config.domain),
        endpoint => endpoint.trim_end_matches('/').to_owned(),
    };
    format!("{}/v1/vcs/{provider}/events", endpoint.strip_suffix("/v1").unwrap_or(&endpoint))
}
