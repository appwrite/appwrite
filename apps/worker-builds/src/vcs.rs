//! VCS adapter factory wrapping Eldad's `utopia-vcs` crate across all 6 providers (`github`,
//! `gitlab`, `bitbucket`, `gitea`, `origin`, `entire`), plus template ref resolution and
//! `SmartHttpRemote` credential wiring for pure-Rust Smart HTTP pushes.

use std::collections::BTreeMap;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use php_std::Value;
use utopia_cache::Cache;
use utopia_vcs::{Adapter, Bitbucket, Entire, Error as VcsError, Git, GitHub, GitLab, Gitea, Origin};

use crate::config::Config;
use crate::smart_http::SmartHttpRemote;

/// Concrete VCS adapter initialized for a deployment's installation.
pub enum ProviderAdapter {
    GitHub(Box<GitHub>),
    GitLab(Box<GitLab>),
    Bitbucket(Box<Bitbucket>),
    Gitea(Box<Gitea>),
    Origin(Box<Origin>),
    Entire(Box<Entire>),
}

/// Non-secret + optional secret fields needed to initialize a VCS adapter.
#[derive(Debug, Clone)]
pub struct InstallationCredentials {
    pub provider: String,
    pub provider_installation_id: String,
    pub personal_access_token: String,
    pub personal_refresh_token: String,
}

impl InstallationCredentials {
    /// App-auth providers mint installation tokens from server-side private keys and never need
    /// per-installation OAuth tokens from `dbForPlatform.installations`.
    pub fn is_app_auth_provider(provider: &str) -> bool {
        matches!(provider, "github" | "origin" | "entire")
    }
}

fn opt_nonempty(s: &str) -> Option<&str> {
    (!s.is_empty()).then_some(s)
}

/// Initializes a `ProviderAdapter` matching `Appwrite\Vcs\Factory::fromInstallation()`.
pub async fn build_adapter(
    config: &Config,
    cache: Arc<Cache>,
    creds: &InstallationCredentials,
) -> Result<ProviderAdapter, VcsError> {
    match creds.provider.as_str() {
        "github" => {
            let mut a = GitHub::new(cache);
            a.initialize(
                &creds.provider_installation_id,
                config.vcs.github_private_key.expose(),
                opt_nonempty(&config.vcs.github_app_id),
                opt_nonempty(&creds.personal_access_token),
                opt_nonempty(&creds.personal_refresh_token),
            )
            .await?;
            Ok(ProviderAdapter::GitHub(Box::new(a)))
        }
        "gitlab" => {
            let mut a = GitLab::new(cache);
            if !config.vcs.gitlab_endpoint.is_empty() {
                a.set_endpoint(config.vcs.gitlab_endpoint.trim_end_matches('/'));
            }
            a.initialize(
                &creds.provider_installation_id,
                "",
                None,
                opt_nonempty(&creds.personal_access_token),
                opt_nonempty(&creds.personal_refresh_token),
            )
            .await?;
            Ok(ProviderAdapter::GitLab(Box::new(a)))
        }
        "bitbucket" => {
            let mut a = Bitbucket::new(cache);
            a.initialize(
                &creds.provider_installation_id,
                "",
                None,
                opt_nonempty(&creds.personal_access_token),
                opt_nonempty(&creds.personal_refresh_token),
            )
            .await?;
            Ok(ProviderAdapter::Bitbucket(Box::new(a)))
        }
        "gitea" => {
            let mut a = Gitea::new(cache);
            if !config.vcs.gitea_endpoint.is_empty() {
                a.set_endpoint(config.vcs.gitea_endpoint.trim_end_matches('/'));
            }
            a.initialize(
                &creds.provider_installation_id,
                "",
                None,
                opt_nonempty(&creds.personal_access_token),
                opt_nonempty(&creds.personal_refresh_token),
            )
            .await?;
            Ok(ProviderAdapter::Gitea(Box::new(a)))
        }
        "origin" => {
            let mut a = Origin::new(cache);
            a.initialize(
                &creds.provider_installation_id,
                config.vcs.origin_private_key.expose(),
                opt_nonempty(&config.vcs.origin_client_id),
                None,
                None,
            )
            .await?;
            Ok(ProviderAdapter::Origin(Box::new(a)))
        }
        "entire" => {
            let mut a = Entire::new(cache);
            if !config.vcs.entire_endpoint.is_empty() {
                a.set_endpoint(&config.vcs.entire_endpoint);
            }
            if !config.vcs.entire_issuer.is_empty() {
                a.set_issuer(&config.vcs.entire_issuer);
            }
            a.initialize(
                &creds.provider_installation_id,
                config.vcs.entire_private_key.expose(),
                opt_nonempty(&config.vcs.entire_plugin),
                None,
                None,
            )
            .await?;
            Ok(ProviderAdapter::Entire(Box::new(a)))
        }
        other => Err(VcsError::exception(format!("Unsupported VCS provider: {other}"), 400)),
    }
}

/// Resolves a template reference (branch, commit, tag, or tag glob like `0.*`) against public
/// GitHub, mirroring `Compute\Base::resolveTemplateRef()`.
pub async fn resolve_template_ref(
    cache: Arc<Cache>,
    owner: &str,
    repository: &str,
    reference_type: &str,
    reference_value: &str,
) -> Result<String, String> {
    if reference_type != "tag" || !is_tag_glob(reference_value) {
        return Ok(reference_value.to_owned());
    }
    let github = GitHub::new(cache);
    let tags = github
        .list_tags(owner, repository, "")
        .await
        .map_err(|e| format!("Unable to resolve template tag '{reference_value}': {e}"))?;

    let mut matched: Vec<String> = tags
        .into_iter()
        .filter_map(|v| match v {
            Value::Str(s) => Some(String::from_utf8_lossy(s.as_bytes()).into_owned()),
            Value::Array(arr) => match arr.get(&php_std::ArrayKey::from("name")) {
                Some(Value::Str(s)) => Some(String::from_utf8_lossy(s.as_bytes()).into_owned()),
                _ => None,
            },
            _ => None,
        })
        .filter(|tag| glob_match(reference_value, tag))
        .collect();

    matched.sort_by(|a, b| compare_version_tags(a, b));
    matched.pop().ok_or_else(|| format!("No template tag matched pattern '{reference_value}'"))
}

fn is_tag_glob(s: &str) -> bool {
    s.contains('*') || s.contains('?') || s.contains('[')
}

fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut match_idx) = (None, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn compare_version_tags(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> Vec<u64> {
        s.trim_start_matches('v')
            .split(|c: char| !c.is_ascii_digit())
            .filter(|part| !part.is_empty())
            .filter_map(|part| part.parse::<u64>().ok())
            .collect()
    };
    parse(a).cmp(&parse(b)).then_with(|| a.cmp(b))
}

impl ProviderAdapter {
    pub fn supports_repository_archives(&self) -> bool {
        match self {
            Self::GitHub(a) => a.supports_repository_archives(),
            Self::GitLab(a) => a.supports_repository_archives(),
            Self::Bitbucket(a) => a.supports_repository_archives(),
            Self::Gitea(a) => a.supports_repository_archives(),
            Self::Origin(a) => a.supports_repository_archives(),
            Self::Entire(a) => a.supports_repository_archives(),
        }
    }

    pub fn supports_repository_clone_url(&self) -> bool {
        match self {
            Self::GitHub(a) => a.supports_repository_clone_url(),
            Self::GitLab(a) => a.supports_repository_clone_url(),
            Self::Bitbucket(a) => a.supports_repository_clone_url(),
            Self::Gitea(a) => a.supports_repository_clone_url(),
            Self::Origin(a) => a.supports_repository_clone_url(),
            Self::Entire(a) => a.supports_repository_clone_url(),
        }
    }

    pub fn supports_comment_images(&self) -> bool {
        match self {
            Self::GitHub(a) => a.supports_comment_images(),
            Self::GitLab(a) => a.supports_comment_images(),
            Self::Bitbucket(a) => a.supports_comment_images(),
            Self::Gitea(a) => a.supports_comment_images(),
            Self::Origin(a) => a.supports_comment_images(),
            Self::Entire(a) => a.supports_comment_images(),
        }
    }

    /// The current owner and name of a repository, or [`VcsError::RepositoryNotFound`] once it moved,
    /// was deleted, or left the installation's selection.
    pub async fn repository(&self, installation_id: &str, id: &str) -> Result<(String, String), VcsError> {
        let number = Some(id.parse().unwrap_or(0));
        Ok(match self {
            Self::GitHub(a) => (a.owner_name(installation_id, number).await?, a.repository_name(id).await?),
            Self::GitLab(a) => (a.owner_name(installation_id, number).await?, a.repository_name(id).await?),
            // The ID is `workspace/slug`; the owner name would be the account's first workspace.
            Self::Bitbucket(a) => {
                let name = a.repository_name(id).await?;
                let id = php_std::encoding::rawurldecode(id.as_bytes());
                let id = String::from_utf8_lossy(&id);
                (id.split('/').next().unwrap_or_default().to_owned(), name)
            }
            Self::Gitea(a) => (a.owner_name(installation_id, number).await?, a.repository_name(id).await?),
            Self::Origin(a) => (a.owner_name(installation_id, number).await?, a.repository_name(id).await?),
            Self::Entire(a) => (a.owner_name(installation_id, number).await?, a.repository_name(id).await?),
        })
    }

    pub fn commit_url(&self, owner: &str, repo: &str, sha: &str) -> String {
        match self {
            Self::GitHub(a) => a.commit_url(owner, repo, sha),
            Self::GitLab(a) => a.commit_url(owner, repo, sha),
            Self::Bitbucket(a) => a.commit_url(owner, repo, sha),
            Self::Gitea(a) => a.commit_url(owner, repo, sha),
            Self::Origin(a) => a.commit_url(owner, repo, sha),
            Self::Entire(a) => a.commit_url(owner, repo, sha),
        }
    }

    pub async fn presigned_archive_url(&self, owner: &str, repo: &str, reference: &str) -> Result<String, VcsError> {
        match self {
            Self::GitHub(a) => a.repository_presigned_url(owner, repo, reference, "tarball").await,
            Self::GitLab(a) => a.repository_presigned_url(owner, repo, reference, "tarball").await,
            Self::Bitbucket(a) => a.repository_presigned_url(owner, repo, reference, "tarball").await,
            Self::Gitea(a) => a.repository_presigned_url(owner, repo, reference, "tarball").await,
            Self::Origin(a) => a.repository_presigned_url(owner, repo, reference, "tarball").await,
            Self::Entire(a) => a.repository_presigned_url(owner, repo, reference, "tarball").await,
        }
    }

    pub fn presigned_archive_headers(&self) -> BTreeMap<String, String> {
        let pairs = match self {
            Self::GitHub(a) => a.repository_presigned_url_headers(),
            Self::GitLab(a) => a.repository_presigned_url_headers(),
            Self::Bitbucket(a) => a.repository_presigned_url_headers(),
            Self::Gitea(a) => a.repository_presigned_url_headers(),
            Self::Origin(a) => a.repository_presigned_url_headers(),
            Self::Entire(a) => a.repository_presigned_url_headers(),
        };
        pairs.into_iter().collect()
    }

    pub async fn clone_url(&self, owner: &str, repo: &str) -> Result<String, VcsError> {
        match self {
            Self::GitHub(a) => a.repository_clone_url(owner, repo).await,
            Self::GitLab(a) => a.repository_clone_url(owner, repo).await,
            Self::Bitbucket(a) => a.repository_clone_url(owner, repo).await,
            Self::Gitea(a) => a.repository_clone_url(owner, repo).await,
            Self::Origin(a) => a.repository_clone_url(owner, repo).await,
            Self::Entire(a) => a.repository_clone_url(owner, repo).await,
        }
    }

    pub fn clone_headers(&self) -> BTreeMap<String, String> {
        let pairs = match self {
            Self::GitHub(a) => a.repository_clone_headers(),
            Self::GitLab(a) => a.repository_clone_headers(),
            Self::Bitbucket(a) => a.repository_clone_headers(),
            Self::Gitea(a) => a.repository_clone_headers(),
            Self::Origin(a) => a.repository_clone_headers(),
            Self::Entire(a) => a.repository_clone_headers(),
        };
        pairs.into_iter().collect()
    }

    /// Builds a `SmartHttpRemote` (stripping inline userinfo into an `Authorization: Basic` header
    /// and registering secrets for error redaction) for pure-Rust Smart HTTP pushes.
    pub async fn smart_http_remote(&self, owner: &str, repo: &str) -> Result<SmartHttpRemote, VcsError> {
        let raw_url = self.clone_url(owner, repo).await?;
        let mut headers: Vec<(String, String)> = self.clone_headers().into_iter().collect();
        let mut secrets = Vec::new();
        for (_, v) in &headers {
            if let Some(tok) = v.strip_prefix("Bearer ").or_else(|| v.strip_prefix("Basic ")) {
                secrets.push(tok.to_owned());
            }
        }

        // Convert `entire://host/path` to `https://host/path` if Entire cell accepts Smart HTTP.
        let normalized =
            if let Some(rest) = raw_url.strip_prefix("entire://") { format!("https://{rest}") } else { raw_url };

        // Extract `https://user:pass@host/path` into `https://host/path` + `Authorization: Basic`.
        let (clean_url, basic) = split_url_userinfo(&normalized);
        if let Some((user, pass)) = basic {
            if !pass.is_empty() {
                secrets.push(pass.clone());
            }
            let encoded = STANDARD.encode(format!("{user}:{pass}"));
            secrets.push(encoded.clone());
            headers.push(("Authorization".to_owned(), format!("Basic {encoded}")));
        }

        Ok(SmartHttpRemote { url: clean_url, headers, secrets })
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_check(
        &self,
        owner: &str,
        repo: &str,
        sha: &str,
        state: &str,
        name: &str,
        title: &str,
        summary: &str,
        details_url: &str,
        suite: &str,
        key: &str,
        suite_key: &str,
    ) -> Result<(), VcsError> {
        match self {
            Self::GitHub(a) => {
                a.update_check(owner, repo, sha, state, name, title, summary, details_url, suite, key, suite_key).await
            }
            Self::GitLab(a) => {
                a.update_check(owner, repo, sha, state, name, title, summary, details_url, suite, key, suite_key).await
            }
            Self::Bitbucket(a) => {
                a.update_check(owner, repo, sha, state, name, title, summary, details_url, suite, key, suite_key).await
            }
            Self::Gitea(a) => {
                a.update_check(owner, repo, sha, state, name, title, summary, details_url, suite, key, suite_key).await
            }
            Self::Origin(a) => {
                a.update_check(owner, repo, sha, state, name, title, summary, details_url, suite, key, suite_key).await
            }
            Self::Entire(a) => {
                a.update_check(owner, repo, sha, state, name, title, summary, details_url, suite, key, suite_key).await
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_deployment(
        &self,
        owner: &str,
        repo: &str,
        sha: &str,
        key: &str,
        name: &str,
        state: &str,
        environment: &str,
        url: &str,
        logs_url: &str,
        kind: &str,
        group_key: &str,
        group_name: &str,
    ) -> Result<(), VcsError> {
        match self {
            Self::GitHub(a) => {
                a.update_deployment(
                    owner,
                    repo,
                    sha,
                    key,
                    name,
                    state,
                    environment,
                    url,
                    logs_url,
                    kind,
                    group_key,
                    group_name,
                )
                .await
            }
            Self::GitLab(a) => {
                a.update_deployment(
                    owner,
                    repo,
                    sha,
                    key,
                    name,
                    state,
                    environment,
                    url,
                    logs_url,
                    kind,
                    group_key,
                    group_name,
                )
                .await
            }
            Self::Bitbucket(a) => {
                a.update_deployment(
                    owner,
                    repo,
                    sha,
                    key,
                    name,
                    state,
                    environment,
                    url,
                    logs_url,
                    kind,
                    group_key,
                    group_name,
                )
                .await
            }
            Self::Gitea(a) => {
                a.update_deployment(
                    owner,
                    repo,
                    sha,
                    key,
                    name,
                    state,
                    environment,
                    url,
                    logs_url,
                    kind,
                    group_key,
                    group_name,
                )
                .await
            }
            Self::Origin(a) => {
                a.update_deployment(
                    owner,
                    repo,
                    sha,
                    key,
                    name,
                    state,
                    environment,
                    url,
                    logs_url,
                    kind,
                    group_key,
                    group_name,
                )
                .await
            }
            Self::Entire(a) => {
                a.update_deployment(
                    owner,
                    repo,
                    sha,
                    key,
                    name,
                    state,
                    environment,
                    url,
                    logs_url,
                    kind,
                    group_key,
                    group_name,
                )
                .await
            }
        }
    }

    pub async fn get_comment(&self, owner: &str, repo: &str, comment_id: &str) -> Result<String, VcsError> {
        match self {
            Self::GitHub(a) => a.comment(owner, repo, comment_id).await,
            Self::GitLab(a) => a.comment(owner, repo, comment_id).await,
            Self::Bitbucket(a) => a.comment(owner, repo, comment_id).await,
            Self::Gitea(a) => a.comment(owner, repo, comment_id).await,
            Self::Origin(a) => a.comment(owner, repo, comment_id).await,
            Self::Entire(a) => a.comment(owner, repo, comment_id).await,
        }
    }

    pub async fn update_comment(
        &self,
        owner: &str,
        repo: &str,
        comment_id: &str,
        body: &str,
    ) -> Result<String, VcsError> {
        match self {
            Self::GitHub(a) => a.update_comment(owner, repo, comment_id, body).await,
            Self::GitLab(a) => a.update_comment(owner, repo, comment_id, body).await,
            Self::Bitbucket(a) => a.update_comment(owner, repo, comment_id, body).await,
            Self::Gitea(a) => a.update_comment(owner, repo, comment_id, body).await,
            Self::Origin(a) => a.update_comment(owner, repo, comment_id, body).await,
            Self::Entire(a) => a.update_comment(owner, repo, comment_id, body).await,
        }
    }
}

fn split_url_userinfo(url: &str) -> (String, Option<(String, String)>) {
    let Some(scheme_end) = url.find("://") else {
        return (url.to_owned(), None);
    };
    let scheme = &url[..scheme_end + 3];
    let rest = &url[scheme_end + 3..];
    let authority_end = rest.find('/').unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let path = &rest[authority_end..];
    let Some(at) = authority.rfind('@') else {
        return (url.to_owned(), None);
    };
    let userinfo = &authority[..at];
    let host = &authority[at + 1..];
    let (user, pass) = match userinfo.split_once(':') {
        Some((u, p)) => (u.to_owned(), p.to_owned()),
        None => (userinfo.to_owned(), String::new()),
    };
    (format!("{scheme}{host}{path}"), Some((user, pass)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_inline_userinfo_cleanly() {
        let (clean, creds) = split_url_userinfo("https://x-access-token:ghs_secret@github.com/acme/web.git");
        assert_eq!(clean, "https://github.com/acme/web.git");
        assert_eq!(creds, Some(("x-access-token".into(), "ghs_secret".into())));
    }

    /// An account in several workspaces: the first it lists is not the one with the repository.
    #[tokio::test]
    async fn a_bitbucket_repository_is_in_the_workspace_its_id_names() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = vec![0; 8192];
                let read = stream.read(&mut request).await.unwrap();
                let request = String::from_utf8_lossy(&request[..read]).into_owned();
                let (status, body) = if request.starts_with("GET /user/workspaces") {
                    ("200 OK", r#"{"values":[{"workspace":{"slug":"personal"}}]}"#)
                } else if request.starts_with("GET /repositories/team/web ") {
                    ("200 OK", r#"{"slug":"web"}"#)
                } else {
                    ("404 Not Found", "{}")
                };
                let head = format!("HTTP/1.1 {status}\r\ncontent-type: application/json\r\nconnection: close");
                let response = format!("{head}\r\ncontent-length: {}\r\n\r\n{body}", body.len());
                stream.write_all(response.as_bytes()).await.unwrap();
            }
        });

        let mut bitbucket = Bitbucket::new(Arc::new(Cache::from_dyn(Arc::new(utopia_cache::Memory::new()))));
        bitbucket.set_endpoint(&endpoint);
        bitbucket.initialize("", "", None, Some("token"), None).await.unwrap();
        let adapter = ProviderAdapter::Bitbucket(Box::new(bitbucket));
        for id in ["team/web", "team%2Fweb"] {
            assert_eq!(adapter.repository("", id).await.unwrap(), ("team".to_owned(), "web".to_owned()));
        }
        assert!(matches!(adapter.repository("", "team/gone").await, Err(VcsError::RepositoryNotFound(_))));
    }

    #[test]
    fn glob_match_resolves_template_tag_patterns() {
        assert!(glob_match("0.*", "0.14.2"));
        assert!(!glob_match("0.*", "1.0.0"));
        assert_eq!(compare_version_tags("0.9.0", "0.12.0"), std::cmp::Ordering::Less);
    }
}
