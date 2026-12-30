//! The Git provider a resource is linked to: its client (`Appwrite\Vcs\Factory`), the repository
//! (`Compute\Base::resolveInstallationRepository()`) and the link itself.
use appwrite_core::config::Config;
use appwrite_core::database::documents::{Attributes, sequence_text, strings};
use appwrite_core::database::unique_id;
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};
use serde_json::Value as Json;
use sha2::{Digest, Sha256};
use utopia_database::{Database, Document, Query};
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

    let (vcs, cache) = (&context.config().vcs, context.cache());
    let (mut adapter, private_key, app_id): (Box<dyn Git>, &str, &str) = match provider.as_str() {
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
    let access_token = installation.string_or_empty("personalAccessToken");
    let refresh_token = installation.string_or_empty("personalRefreshToken");
    adapter
        .initialize(&provider_installation_id, private_key, Some(app_id), Some(&access_token), Some(&refresh_token))
        .await
        .map_err(failure)?;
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
    let link = db.create_document("repositories", link).await?;
    if let Err(error) = ensure_webhook(context.config(), &db, adapter, installation, &link, repository).await {
        // A link left behind would count as the one that has the webhook when this is tried again.
        db.delete_document("repositories", link.id()).await?;
        return Err(error);
    }
    Ok(link)
}

/// `RepositoryWebhooks::ensure()`: creates the webhook of a repository whose provider has none for
/// the whole installation, with the first link to it.
async fn ensure_webhook(
    config: &Config,
    db: &Database,
    adapter: &dyn Git,
    installation: &Document,
    link: &Document,
    repository: &Repository,
) -> Result<()> {
    let scopes = adapter.supported_webhook_scopes();
    if scopes.contains(&WebhookScope::Installation) || !scopes.contains(&WebhookScope::Repository) {
        return Ok(());
    }
    // Links stored at the same moment see each other, so the order they were stored in decides which
    // is the first.
    let links = vec![
        Query::equal("installationInternalId", [sequence_text(installation)]),
        Query::equal("providerRepositoryId", [link.string_or_empty("providerRepositoryId")]),
        Query::order_asc("$sequence", None),
    ];
    let first = db.find_one("repositories", links).await?;
    if !first.is_empty() && first.id() != link.id() {
        return Ok(());
    }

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
