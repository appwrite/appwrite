//! GitHub, through a GitHub App installation.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use php_std::{Array, Value};
use utopia_cache::Cache;

use crate::adapter::{Adapter, CheckRun, Git, VcsType, WebhookId, WebhookScope, commit_status_state};
use crate::error::{Error, Result};
use crate::git::{self, encode_reference, encode_repository, encode_repository_path, encode_segment};
use crate::php::{self, at, each, empty, object, or, path, s};
use crate::smart_http::SmartHttpRemote;
use crate::transport::{Call, Method, Transport};
use crate::{jwt, time, webhook};

/// GitHub App JWT lifetime in seconds: GitHub allows at most ten minutes,
/// nine leave a minute for clock drift.
///
/// PHP: `GitHub::GITHUB_APP_JWT_EXPIRY`.
pub const APP_JWT_EXPIRY: i64 = 60 * 9;

/// The class PHP names in errors about this adapter's state.
const CLASS: &str = "Utopia\\VCS\\Adapter\\Git\\GitHub";

/// A comment on a pull request's conversation (or an issue's, which
/// [`Adapter::events`] skips).
///
/// PHP: `GitHub::EVENT_ISSUE_COMMENT`.
pub const EVENT_ISSUE_COMMENT: &str = "issue_comment";

/// Repositories joined or left an installation: chosen in its settings, or
/// created in an account the installation covers in full.
///
/// PHP: `GitHub::EVENT_INSTALLATION_REPOSITORIES`.
pub const EVENT_INSTALLATION_REPOSITORIES: &str = "installation_repositories";

/// A comment on a pull request's diff, in a review thread.
///
/// PHP: `GitHub::EVENT_PULL_REQUEST_REVIEW_COMMENT`.
pub const EVENT_PULL_REQUEST_REVIEW_COMMENT: &str = "pull_request_review_comment";

/// An installation access token made for a service acting on the
/// installation's repositories itself.
///
/// PHP: the array `createAccessToken()` returns, `{token, expiresAt}`.
#[derive(Clone, PartialEq, Eq)]
pub struct AccessToken {
    /// The token.
    pub token: String,
    /// When it expires (ISO 8601, as GitHub gives it).
    pub expires_at: String,
}

impl std::fmt::Debug for AccessToken {
    /// Without the token.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccessToken").field("expires_at", &self.expires_at).finish_non_exhaustive()
    }
}

/// The GitHub adapter: a GitHub App installation authenticates with an
/// RS256 app JWT exchanged for an installation access token, which is cached
/// under the installation id for a minute less than the JWT lives.
///
/// PHP: `Utopia\VCS\Adapter\Git\GitHub`.
pub struct GitHub {
    cache: Arc<Cache>,
    transport: Transport,
    access_token: String,
    jwt_token: Option<String>,
    installation_id: Option<String>,
    /// Owners by installation id. Looking one up counts against the rate
    /// limit all installations of the app share.
    owners: Mutex<HashMap<String, String>>,
}

impl GitHub {
    /// An adapter on `https://api.github.com`, caching tokens in `cache`.
    pub fn new(cache: Arc<Cache>) -> Self {
        GitHub {
            cache,
            transport: Transport::new("github", "https://api.github.com"),
            access_token: String::new(),
            jwt_token: None,
            installation_id: None,
            owners: Mutex::default(),
        }
    }

    /// The same adapter on another API endpoint (GitHub Enterprise, a test
    /// server). PHP sets the protected `$endpoint` in a subclass.
    pub fn with_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.transport.endpoint = endpoint.into();
        self
    }

    fn jwt(&self) -> Result<&str> {
        self.jwt_token.as_deref().ok_or_else(|| uninitialized("jwtToken"))
    }

    fn installation(&self) -> Result<&str> {
        self.installation_id.as_deref().ok_or_else(|| uninitialized("installationId"))
    }

    fn bearer(&self) -> String {
        format!("Bearer {}", self.access_token)
    }

    async fn get(&self, path: impl Into<String>) -> Result<crate::transport::Response> {
        self.transport.call(Call::get(path).auth(self.bearer())).await
    }

    /// The JWT that authenticates as the GitHub App itself.
    ///
    /// PHP: `generateAppJwt()`: a key given base64-encoded or with
    /// escaped newlines is accepted too; a numeric app id is the issuer as
    /// an integer.
    fn app_jwt(private_key: &str, app_id: Option<&str>) -> Result<String> {
        let mut key = private_key.as_bytes().to_vec();
        if let Some(decoded) = php_std::encoding::base64_decode(&key, true)
            && php::contains(&decoded, b"-----BEGIN")
        {
            key = decoded;
        }
        if php::contains(&key, b"-----BEGIN") {
            key = php_std::string::str_replace(b"\\n", b"\n", &key).0.into_owned();
        }
        let Some(pkey) = jwt::private_key(&key) else {
            return Err(Error::exception("Failed to read the GitHub App private key", 0));
        };

        let iat = time::now();
        let issuer = match app_id {
            Some(id) if php_std::string::ctype_digit(id.as_bytes()) => Value::Int(php::int(&s(id))),
            Some(id) => s(id),
            None => Value::Null,
        };
        let claims = object([("iat", Value::Int(iat)), ("exp", Value::Int(iat + APP_JWT_EXPIRY)), ("iss", issuer)]);
        jwt::rs256(&pkey, &claims)
    }

    /// Signs an app JWT and exchanges it for an installation access token.
    ///
    /// PHP: `generateAccessToken()`.
    async fn generate_access_token(&mut self, private_key: &str, app_id: Option<&str>) -> Result<()> {
        let token = Self::app_jwt(private_key, app_id)?;
        self.jwt_token = Some(token.clone());

        let installation = self.installation()?.to_owned();
        let response = self
            .transport
            .call(
                Call::post(format!(
                    "/app/installations/{}/access_tokens",
                    encode_segment(&installation, "Installation")?
                ))
                .auth(format!("Bearer {token}")),
            )
            .await?;
        let body = response.body.clone();
        let fields = php::expect_array(&body, "array_key_exists", "#2 ($array)")?;
        if !fields.contains_key(&php_std::ArrayKey::from("token")) {
            let safe: Array = fields
                .iter()
                .filter(|(k, _)| matches!(k, php_std::types::KeyRef::Str(b"message" | b"documentation_url")))
                .map(|(k, v)| (k.to_owned(), v.clone()))
                .collect();
            let safe = php::json_encode(&Value::Array(safe)).unwrap_or_default();
            return Err(Error::exception(
                format!(
                    "Failed to retrieve access token from GitHub API. Status: {}. Response: {safe}",
                    response.status
                ),
                response.status,
            ));
        }
        self.access_token = assign_string(or(at(&body, "token"), ""), "accessToken")?;
        Ok(())
    }

    /// Creates an installation access token for a service that acts on the
    /// installation's repositories itself, limited to `repository_ids` and
    /// `permissions` (GitHub permission name to access level, such as
    /// `contents` => `read`) when any are named.
    ///
    /// Fails with GitHub's status as the code when no token comes back; the
    /// message quotes only GitHub's `message` and `documentation_url`.
    ///
    /// PHP: `createAccessToken($repositoryIds, $permissions)`.
    pub async fn create_access_token(
        &self,
        repository_ids: &[i64],
        permissions: &[(&str, &str)],
    ) -> Result<AccessToken> {
        let mut params = Value::Array(Array::new());
        if !repository_ids.is_empty() {
            php::set(
                &mut params,
                "repository_ids",
                php::list(repository_ids.iter().map(|&id| Value::Int(id)).collect()),
            );
        }
        if !permissions.is_empty() {
            let mut levels = Value::Array(Array::new());
            for &(name, level) in permissions {
                php::set(&mut levels, name, s(level));
            }
            php::set(&mut params, "permissions", levels);
        }

        let installation = self.installation()?;
        let call =
            Call::post(format!("/app/installations/{}/access_tokens", encode_segment(installation, "Installation")?))
                .auth(format!("Bearer {}", self.jwt()?))
                .params(params);
        let response = self.transport.call(call).await?;
        let body = response.body;
        let (Value::Str(token), Value::Str(expires_at)) = (at(&body, "token"), at(&body, "expires_at")) else {
            let safe = match &body {
                Value::Array(fields) => {
                    let safe: Array = fields
                        .iter()
                        .filter(|(k, _)| matches!(k, php_std::types::KeyRef::Str(b"message" | b"documentation_url")))
                        .map(|(k, v)| (k.to_owned(), v.clone()))
                        .collect();
                    php::json_encode(&Value::Array(safe)).unwrap_or_default()
                }
                _ => String::new(),
            };
            return Err(Error::exception(
                format!("Failed to create access token from GitHub API. Status: {}. Response: {safe}", response.status),
                response.status,
            ));
        };
        Ok(AccessToken { token: php::text(token.as_bytes()), expires_at: php::text(expires_at.as_bytes()) })
    }

    /// How many repositories the installation covers, as its own token lists
    /// them.
    ///
    /// PHP: `getInstallationRepositoryCount()`.
    pub async fn installation_repository_count(&self) -> Result<i64> {
        let response = self.get("/installation/repositories?per_page=1").await?;
        match response.at("total_count") {
            Value::Int(count) if response.status < 400 => Ok(count),
            _ => Err(Error::exception(
                format!("Failed to count installation repositories: HTTP {}", response.status),
                response.status,
            )),
        }
    }

    /// A user's permission on a repository: `admin`, `write`, `read` or
    /// `none`; `none` also for a user GitHub does not know.
    ///
    /// PHP: `getCollaboratorPermission()`.
    pub async fn collaborator_permission(&self, owner: &str, repository_name: &str, username: &str) -> Result<String> {
        let response = self
            .get(format!(
                "/repos/{}/collaborators/{}/permission",
                encode_repository(owner, repository_name)?,
                encode_segment(username, "User")?
            ))
            .await?;
        if response.status == 404 {
            return Ok("none".into());
        }
        if response.status >= 400 {
            return Err(failed(
                format!("Failed to get collaborator permission: HTTP {}", response.status),
                response.status,
            ));
        }
        Ok(match at(&response.body, "permission") {
            Value::Str(permission) => php::text(permission.as_bytes()),
            _ => "none".into(),
        })
    }

    /// The branch names of a repository, a page at a time, optionally only
    /// those starting with `search` (all matching ones, paged locally).
    ///
    /// PHP: `listBranches($owner, $repositoryName, $perPage, $page,
    /// $search)`; `per_page` is clamped to 1..100.
    pub async fn list_branches_page(
        &self,
        owner: &str,
        repository_name: &str,
        per_page: i64,
        page: i64,
        search: &str,
    ) -> Result<Vec<Value>> {
        let per_page = per_page.clamp(1, 100);
        if !search.is_empty() {
            let Ok(encoded) = encode_reference(search) else { return Ok(Vec::new()) };
            let response = self
                .get(format!("/repos/{}/git/matching-refs/heads/{encoded}", encode_repository(owner, repository_name)?))
                .await?;
            let Value::Array(refs) = &response.body else { return Ok(Vec::new()) };
            if !(200..300).contains(&response.status) {
                return Ok(Vec::new());
            }
            let mut branches = Vec::with_capacity(refs.len());
            for r in refs.values() {
                let reference = closure_array(r, CLASS, "listBranches", 838, "ref")?;
                branches.push(php::str_replace("refs/heads/", "", &or(at(reference, "ref"), "")));
            }
            return Ok(php::slice(&branches, (page - 1).saturating_mul(per_page), per_page));
        }

        let response = self
            .transport
            .call(
                Call::get(format!("/repos/{}/branches", encode_repository(owner, repository_name)?))
                    .auth(self.bearer())
                    .params(object([("page", Value::Int(page)), ("per_page", Value::Int(per_page))])),
            )
            .await?;
        let Value::Array(branches) = &response.body else { return Ok(Vec::new()) };
        if !(200..300).contains(&response.status) {
            return Ok(Vec::new());
        }
        branches
            .values()
            .map(|b| Ok(or(at(closure_array(b, CLASS, "listBranches", 857, "branch")?, "name"), "")))
            .collect()
    }

    /// Git Smart HTTP remote authenticated with the installation token.
    pub fn smart_http_remote(&self, owner: &str, repository_name: &str) -> SmartHttpRemote {
        SmartHttpRemote::basic_auth(self.repository_url(owner, repository_name), owner, &self.access_token)
    }
}

/// The `Error` PHP throws reading a typed property no call has set yet.
fn uninitialized(property: &str) -> Error {
    Error::Engine(php_std::EngineError::new(
        "Error",
        format!("Typed property {CLASS}::${property} must not be accessed before initialization"),
    ))
}

/// A value assigned to a `string` property in coercive mode.
fn assign_string(value: Value, property: &str) -> Result<String> {
    match value {
        Value::Array(_) | Value::Null => Err(Error::type_error(format!(
            "Cannot assign {} to property {CLASS}::${property} of type string",
            php::value_name(&value)
        ))),
        other => Ok(php::text(&php::string(&other))),
    }
}

/// The argument of an `fn (array $x)` closure an array function calls on
/// each element: anything but an array is PHP's `TypeError`, naming the
/// closure by the method and line it is declared on.
pub(crate) fn closure_array<'a>(
    value: &'a Value,
    class: &str,
    method: &str,
    line: u32,
    parameter: &str,
) -> Result<&'a Value> {
    match value {
        Value::Array(_) => Ok(value),
        other => Err(Error::type_error(format!(
            "{{closure:{class}::{method}():{line}}}(): Argument #1 (${parameter}) must be of type array, {} given",
            php::value_name(other)
        ))),
    }
}

/// `$response['headers']['status-code'] >= 400` as the exception GitHub's
/// adapter throws for it.
fn failed(message: impl Into<String>, status: i64) -> Error {
    Error::exception(message.into(), status)
}

/// A commit as every adapter reports it.
fn commit_shape(entries: [(&str, Value); 6]) -> Value {
    object(entries)
}

#[async_trait]
impl Adapter for GitHub {
    fn name(&self) -> &str {
        "github"
    }

    fn set_self_signed(&mut self, self_signed: bool) {
        self.transport.self_signed = self_signed;
    }

    fn is_self_signed(&self) -> bool {
        self.transport.self_signed
    }

    fn vcs_type(&self) -> VcsType {
        VcsType::Git
    }

    async fn initialize(
        &mut self,
        installation_id: &str,
        private_key: &str,
        app_id: Option<&str>,
        _access_token: Option<&str>,
        _refresh_token: Option<&str>,
    ) -> Result<()> {
        self.installation_id = Some(installation_id.to_owned());
        self.owners.lock().unwrap_or_else(PoisonError::into_inner).clear();
        let cached = self.cache.load(installation_id, APP_JWT_EXPIRY - 60, "").await?;
        match cached {
            Some(response) if !response.loose_eq(&Value::Bool(false)) => {
                let parsed = php::json_decode(&php::string(&response)).unwrap_or(Value::Null);
                // The app JWT acts for every installation, so it is signed again and never cached.
                self.jwt_token = Some(Self::app_jwt(private_key, app_id)?);
                self.access_token = assign_string(or(at(&parsed, "accessToken"), ""), "accessToken")?;
            }
            _ => {
                self.generate_access_token(private_key, app_id).await?;
                let tokens = object([("accessToken", s(&self.access_token))]);
                let tokens = php::json_encode(&tokens).unwrap_or_else(|| "{}".to_owned());
                self.cache.save(installation_id, &s(tokens), "", APP_JWT_EXPIRY - 60).await?;
            }
        }
        Ok(())
    }

    async fn user(&self, username: &str) -> Result<Value> {
        let response = self.transport.call(Call::get(format!("/users/{}", encode_segment(username, "User")?))).await?;
        let mut headers: Array =
            response.headers.iter().map(|(k, v)| (php_std::ArrayKey::from(k.as_str()), s(v))).collect();
        headers.set(php_std::ArrayKey::from("status-code"), Value::Int(response.status));
        Ok(object([("headers", Value::Array(headers)), ("body", response.body)]))
    }

    async fn owner_name(&self, installation_id: &str, _repository_id: Option<i64>) -> Result<String> {
        if let Some(owner) = self.owners.lock().unwrap_or_else(PoisonError::into_inner).get(installation_id) {
            return Ok(owner.clone());
        }
        let response = self
            .transport
            .call(
                Call::get(format!("/app/installations/{}", encode_segment(installation_id, "Installation")?))
                    .auth(format!("Bearer {}", self.jwt()?)),
            )
            .await?;
        if response.status == 404 {
            return Err(Error::OwnerNotFound(format!("Installation '{installation_id}' was not found.")));
        }
        // Only a missing installation is permanent; rate limits and server errors stay retryable.
        let Value::Str(owner) = at(&response.at("account"), "login") else {
            let message = match response.at("message") {
                Value::Str(message) => php::text(message.as_bytes()),
                _ => String::new(),
            };
            return Err(Error::exception(
                format!(
                    "Owner name retrieval response is missing account login. Status: {}. Response: {message}",
                    response.status
                ),
                response.status,
            ));
        };
        let owner = php::text(owner.as_bytes());
        self.owners.lock().unwrap_or_else(PoisonError::into_inner).insert(installation_id.to_owned(), owner.clone());
        Ok(owner)
    }

    async fn has_access_to_all_repositories(&self) -> Result<bool> {
        let installation = self.installation()?;
        let response = self
            .transport
            .call(
                Call::get(format!("/app/installations/{}", encode_segment(installation, "Installation")?))
                    .auth(format!("Bearer {}", self.jwt()?)),
            )
            .await?;
        Ok(php::is_str(&or(response.at("repository_selection"), ""), "all"))
    }

    async fn search_repositories(&self, owner: &str, page: i64, per_page: i64, search: &str) -> Result<Value> {
        // An installation with access to every repository uses the search API.
        if self.has_access_to_all_repositories().await? {
            let response = self
                .transport
                .call(Call::get("/search/repositories").auth(self.bearer()).params(object([
                    ("q", s(format!("{search} user:{owner} fork:true"))),
                    ("page", Value::Int(page)),
                    ("per_page", Value::Int(per_page)),
                    ("sort", s("updated")),
                ])))
                .await?;
            if response.status != 422 {
                if response.status >= 400 {
                    return Err(failed(
                        format!("Failed to search repositories: HTTP {}", response.status),
                        response.status,
                    ));
                }
                return Ok(object([
                    ("items", or(response.at("items"), Value::Array(Array::new()))),
                    ("total", or(response.at("total_count"), Value::Int(0))),
                ]));
            }
            // A private profile cannot be searched, but its installation can
            // still list repositories; an unknown owner has none.
            let installation = self.installation()?.to_owned();
            let installation_owner = self.owner_name(&installation, None).await?;
            if php_std::string::strcasecmp(owner.as_bytes(), installation_owner.as_bytes()) != 0 {
                return Ok(object([("items", Value::Array(Array::new())), ("total", Value::Int(0))]));
            }
        }

        if search.is_empty() {
            let response = self
                .transport
                .call(
                    Call::get("/installation/repositories")
                        .auth(self.bearer())
                        .params(object([("page", Value::Int(page)), ("per_page", Value::Int(per_page))])),
                )
                .await?;
            if response.status >= 400 {
                return Err(failed(
                    format!("Failed to list installation repositories: HTTP {}", response.status),
                    response.status,
                ));
            }
            return Ok(object([
                ("items", or(response.at("repositories"), Value::Array(Array::new()))),
                ("total", or(response.at("total_count"), Value::Int(0))),
            ]));
        }

        // With a search, every repository of the installation is fetched and filtered here.
        let mut repositories: Vec<Value> = Vec::new();
        let mut current = 1i64;
        loop {
            let response = self
                .transport
                .call(
                    Call::get("/installation/repositories")
                        .auth(self.bearer())
                        .params(object([("page", Value::Int(current)), ("per_page", Value::Int(100))])),
                )
                .await?;
            if response.status >= 400 {
                return Err(failed(
                    format!("Failed to list installation repositories: HTTP {}", response.status),
                    response.status,
                ));
            }
            let listed = or(response.at("repositories"), Value::Array(Array::new()));
            let listed_array = php::expect_array(&listed, "array_filter", "#1 ($array)")?;
            for repository in listed_array.values() {
                let repository = closure_array(repository, CLASS, "searchRepositories", 325, "repo")?;
                let name = php::string(&or(at(repository, "name"), ""));
                if php_std::string::stripos(&name, search.as_bytes(), 0).ok().flatten().is_some() {
                    repositories.push(repository.clone());
                }
            }
            if listed_array.len() < 100 {
                break;
            }
            current += 1;
        }
        let total = repositories.len() as i64;
        Ok(object([
            ("items", php::list(php::slice(&repositories, (page - 1).saturating_mul(per_page), per_page))),
            ("total", Value::Int(total)),
        ]))
    }

    async fn installation_repository(&self, repository_name: &str) -> Result<Value> {
        let per_page = 100i64;
        let mut current = 1i64;
        // No page cap: a selected repository past any cap would be reported as not selected
        loop {
            let response = self
                .transport
                .call(
                    Call::get("/installation/repositories")
                        .auth(self.bearer())
                        .params(object([("page", Value::Int(current)), ("per_page", Value::Int(per_page))])),
                )
                .await?;
            let body = response.body;
            let fields = php::expect_array(&body, "array_key_exists", "#2 ($array)")?;
            if !fields.contains_key(&php_std::ArrayKey::from("repositories")) {
                return Err(Error::exception("Repositories list missing in the response.", 0));
            }
            let listed = or(at(&body, "repositories"), Value::Array(Array::new()));
            for repository in each(&listed) {
                let name = php::string(&or(at(&repository, "name"), ""));
                if php::lower(&name) == php::lower(repository_name.as_bytes()) {
                    return Ok(repository);
                }
            }
            if php::expect_array(&listed, "count", "#1 ($value)").map(|a| a.len()).unwrap_or(0) < per_page as usize {
                break;
            }
            current += 1;
        }
        Err(Error::RepositoryNotFound("Repository not found.".into()))
    }

    async fn repository(&self, owner: &str, repository_name: &str) -> Result<Value> {
        let response = self.get(format!("/repos/{}", encode_repository(owner, repository_name)?)).await?;
        if response.status == 404 || response.status == 422 {
            return Err(Error::RepositoryNotFound("Repository not found.".into()));
        }
        Ok(or(response.body, Value::Array(Array::new())))
    }

    async fn create_repository(&self, owner: &str, repository_name: &str, private: bool) -> Result<Value> {
        let response = self
            .transport
            .call(
                Call::post(format!("/orgs/{}/repos", encode_segment(owner, "Owner")?))
                    .auth(self.bearer())
                    .params(object([("name", s(repository_name)), ("private", Value::Bool(private))])),
            )
            .await?;
        if response.status >= 400 {
            return Err(failed(
                format!("Creating repository {repository_name} failed with status code {}", response.status),
                response.status,
            ));
        }
        Ok(or(response.body, Value::Array(Array::new())))
    }

    async fn delete_repository(&self, owner: &str, repository_name: &str) -> Result<bool> {
        let response = self
            .transport
            .call(
                Call::new(Method::Delete, format!("/repos/{}", encode_repository(owner, repository_name)?))
                    .auth(self.bearer()),
            )
            .await?;
        if response.status >= 400 {
            return Err(failed(
                format!("Deleting repository {repository_name} failed with status code {}", response.status),
                response.status,
            ));
        }
        Ok(true)
    }

    async fn pull_request_from_branch(&self, owner: &str, repository_name: &str, branch: &str) -> Result<Value> {
        let response = self
            .get(format!(
                "/repos/{}/pulls?head={}:{}&state=open&sort=updated&per_page=1",
                encode_repository(owner, repository_name)?,
                php::rawurlencode(owner),
                php_std::encoding::urlencode(branch.as_bytes())
            ))
            .await?;
        Ok(or(php::at_index(&response.body, 0), Value::Array(Array::new())))
    }

    async fn pull_request(&self, owner: &str, repository_name: &str, number: i64) -> Result<Value> {
        let response =
            self.get(format!("/repos/{}/pulls/{number}", encode_repository(owner, repository_name)?)).await?;
        if response.status >= 400 {
            return Err(failed(format!("Failed to get pull request: HTTP {}", response.status), response.status));
        }
        Ok(or(response.body, Value::Array(Array::new())))
    }

    async fn pull_request_files(&self, owner: &str, repository_name: &str, number: i64) -> Result<Value> {
        let mut all: Vec<Value> = Vec::new();
        let mut merged = Value::Array(Array::new());
        let per_page = 100i64;
        let mut current = 1i64;
        loop {
            let response = self
                .transport
                .call(
                    Call::get(format!("/repos/{}/pulls/{number}/files", encode_repository(owner, repository_name)?))
                        .auth(self.bearer())
                        .params(object([("per_page", Value::Int(per_page)), ("page", Value::Int(current))])),
                )
                .await?;
            if response.status >= 400 {
                return Err(failed(
                    format!("Failed to get pull request files: HTTP {}", response.status),
                    response.status,
                ));
            }
            let files = or(response.body, Value::Array(Array::new()));
            let Value::Array(page) = &files else {
                return Err(Error::exception(
                    format!("Failed to get pull request files: HTTP {} returned a non-JSON body", response.status),
                    0,
                ));
            };
            merged = Value::Array(php::array_merge(&[&merged, &files])?);
            all.clear();
            if (page.len() as i64) < per_page {
                break;
            }
            current += 1;
        }
        Ok(merged)
    }

    async fn create_comment(&self, owner: &str, repository_name: &str, number: i64, comment: &str) -> Result<String> {
        let response = self
            .transport
            .call(
                Call::post(format!("/repos/{}/issues/{number}/comments", encode_repository(owner, repository_name)?))
                    .auth(self.bearer())
                    .params(object([("body", s(comment))])),
            )
            .await?;
        let body = or(response.body, Value::Array(Array::new()));
        let fields = php::expect_array(&body, "array_key_exists", "#2 ($array)")?;
        if !fields.contains_key(&php_std::ArrayKey::from("id")) {
            return Err(Error::exception("Comment creation response is missing comment ID.", 0));
        }
        php::return_string(or(at(&body, "id"), ""), &format!("{CLASS}::createComment"))
    }

    async fn comment(&self, owner: &str, repository_name: &str, comment_id: &str) -> Result<String> {
        let response = self
            .get(format!(
                "/repos/{}/issues/comments/{}",
                encode_repository(owner, repository_name)?,
                encode_segment(comment_id, "Comment")?
            ))
            .await?;
        let body = or(response.body, Value::Array(Array::new()));
        php::return_string(or(at(&body, "body"), ""), &format!("{CLASS}::getComment"))
    }

    async fn update_comment(
        &self,
        owner: &str,
        repository_name: &str,
        comment_id: &str,
        comment: &str,
    ) -> Result<String> {
        let response = self
            .transport
            .call(
                Call::new(
                    Method::Patch,
                    format!(
                        "/repos/{}/issues/comments/{}",
                        encode_repository(owner, repository_name)?,
                        encode_segment(comment_id, "Comment")?
                    ),
                )
                .auth(self.bearer())
                .params(object([("body", s(comment))])),
            )
            .await?;
        let body = or(response.body, Value::Array(Array::new()));
        let fields = php::expect_array(&body, "array_key_exists", "#2 ($array)")?;
        if !fields.contains_key(&php_std::ArrayKey::from("id")) {
            return Err(Error::exception("Comment update response is missing comment ID.", 0));
        }
        php::return_string(or(at(&body, "id"), ""), &format!("{CLASS}::updateComment"))
    }

    fn validate_webhook_event(&self, payload: &[u8], signature: &[u8], signature_key: &[u8]) -> bool {
        webhook::hmac_matches(b"sha256=", payload, signature, signature_key)
    }

    fn events(&self, event: &str, payload: &[u8]) -> Result<Vec<Value>> {
        let payload = match php::json_decode(payload) {
            Some(v @ Value::Array(_)) => v,
            _ => return Err(Error::exception("Invalid payload.", 0)),
        };
        let installation = or(at(&payload, "installation"), Value::Array(Array::new()));
        let installation_id = Value::Str(php::string(&or(at(&installation, "id"), "")));

        match event {
            "push" => {
                let repository = or(at(&payload, "repository"), Value::Array(Array::new()));
                let repository_owner = or(at(&repository, "owner"), Value::Array(Array::new()));
                let sender = or(at(&payload, "sender"), Value::Array(Array::new()));
                let head_commit = or(at(&payload, "head_commit"), Value::Array(Array::new()));
                let head_commit_author = or(at(&head_commit, "author"), Value::Array(Array::new()));

                let branch = push_branch(&at(&payload, "ref"));
                let repository_url = or(at(&repository, "html_url"), "");
                let branch_url = concat_if_both(&repository_url, "/tree/", &branch);

                let mut affected: Array = Array::new();
                for commit in each(&or(at(&payload, "commits"), Value::Array(Array::new()))) {
                    for list in ["added", "removed", "modified"] {
                        for file in each(&or(at(&commit, list), Value::Array(Array::new()))) {
                            affected.set(php::write_key(&file)?, Value::Bool(true));
                        }
                    }
                }

                Ok(vec![object([
                    ("branchCreated", or(at(&payload, "created"), false)),
                    ("branchDeleted", or(at(&payload, "deleted"), false)),
                    ("branch", branch),
                    ("branchUrl", branch_url),
                    ("repositoryId", Value::Str(php::string(&or(at(&repository, "id"), "")))),
                    ("repositoryName", or(at(&repository, "name"), "")),
                    ("repositoryUrl", repository_url),
                    ("installationId", installation_id),
                    ("commitHash", or(at(&payload, "after"), "")),
                    ("owner", or(at(&repository_owner, "name"), "")),
                    ("authorUrl", or(at(&sender, "html_url"), "")),
                    ("authorAvatarUrl", or(at(&sender, "avatar_url"), "")),
                    ("headCommitAuthorName", or(at(&head_commit_author, "name"), "")),
                    ("headCommitAuthorEmail", or(at(&head_commit_author, "email"), "")),
                    ("headCommitMessage", or(at(&head_commit, "message"), "")),
                    ("headCommitUrl", or(at(&head_commit, "url"), "")),
                    ("external", Value::Bool(false)),
                    ("pullRequestNumber", s("")),
                    ("action", s("")),
                    ("affectedFiles", php::list(php::array_keys(&affected))),
                ])])
            }
            "pull_request" => {
                let repository = or(at(&payload, "repository"), Value::Array(Array::new()));
                let repository_owner = or(at(&repository, "owner"), Value::Array(Array::new()));
                let sender = or(at(&payload, "sender"), Value::Array(Array::new()));
                let pull_request = or(at(&payload, "pull_request"), Value::Array(Array::new()));
                let head = or(at(&pull_request, "head"), Value::Array(Array::new()));
                let head_user = or(at(&head, "user"), Value::Array(Array::new()));
                let user = or(at(&pull_request, "user"), Value::Array(Array::new()));
                let base = or(at(&pull_request, "base"), Value::Array(Array::new()));
                let base_user = or(at(&base, "user"), Value::Array(Array::new()));

                let branch = or(at(&head, "ref"), "");
                let repository_url = or(at(&repository, "html_url"), "");
                let branch_url = concat_if_both(&repository_url, "/tree/", &branch);
                let commit_hash = or(at(&head, "sha"), "");
                let head_commit_url = if repository_url.truthy() {
                    joined(&[&php::string(&repository_url), b"/commits/", &php::string(&commit_hash)])
                } else {
                    s("")
                };
                let external = !php::identical(&or(at(&head_user, "login"), ""), &or(at(&base_user, "login"), ""));

                Ok(vec![object([
                    ("branch", branch),
                    ("branchUrl", branch_url),
                    ("repositoryId", Value::Str(php::string(&or(at(&repository, "id"), "")))),
                    ("repositoryName", or(at(&repository, "name"), "")),
                    ("repositoryUrl", repository_url),
                    ("installationId", installation_id),
                    ("commitHash", commit_hash),
                    ("owner", or(at(&repository_owner, "login"), "")),
                    ("authorUrl", or(at(&sender, "html_url"), "")),
                    ("authorAvatarUrl", or(at(&user, "avatar_url"), "")),
                    ("headCommitUrl", head_commit_url),
                    ("external", Value::Bool(external)),
                    ("pullRequestNumber", or(at(&payload, "number"), "")),
                    ("pullRequestAuthor", if php::is_array(&user) { or(at(&user, "login"), "") } else { s("") }),
                    ("action", or(at(&payload, "action"), "")),
                ])])
            }
            EVENT_ISSUE_COMMENT | EVENT_PULL_REQUEST_REVIEW_COMMENT => {
                let as_array = |v: Value| if php::is_array(&v) { v } else { Value::Array(Array::new()) };
                let repository = as_array(or(at(&payload, "repository"), Value::Array(Array::new())));
                let repository_owner = as_array(or(at(&repository, "owner"), Value::Array(Array::new())));
                let comment = as_array(or(at(&payload, "comment"), Value::Array(Array::new())));
                let comment_user = as_array(or(at(&comment, "user"), Value::Array(Array::new())));

                let (pull_request_number, pull_request_user) = if event == EVENT_ISSUE_COMMENT {
                    let issue = as_array(or(at(&payload, "issue"), Value::Array(Array::new())));
                    // Issues and pull requests share the conversation; only pull requests are of interest.
                    if empty(&at(&issue, "pull_request")) {
                        return Ok(Vec::new());
                    }
                    (or(at(&issue, "number"), Value::Int(0)), or(at(&issue, "user"), Value::Array(Array::new())))
                } else {
                    let pull_request = as_array(or(at(&payload, "pull_request"), Value::Array(Array::new())));
                    (
                        or(at(&pull_request, "number"), Value::Int(0)),
                        or(at(&pull_request, "user"), Value::Array(Array::new())),
                    )
                };
                let pull_request_user = as_array(pull_request_user);
                let int_or_zero = |v: Value| if matches!(v, Value::Int(_)) { v } else { Value::Int(0) };

                let repository_id = or(at(&repository, "id"), "");
                let repository_id = if matches!(repository_id, Value::Int(_) | Value::Str(_)) {
                    Value::Str(php::string(&repository_id))
                } else {
                    s("")
                };

                Ok(vec![object([
                    ("repositoryId", repository_id),
                    ("repositoryName", or(at(&repository, "name"), "")),
                    ("owner", or(at(&repository_owner, "login"), "")),
                    ("installationId", installation_id),
                    ("pullRequestNumber", int_or_zero(pull_request_number)),
                    // Who opened the pull request: the issue's author on a conversation comment.
                    ("pullRequestAuthor", or(at(&pull_request_user, "login"), "")),
                    ("action", or(at(&payload, "action"), "")),
                    ("commentId", int_or_zero(or(at(&comment, "id"), Value::Int(0)))),
                    ("commentKind", s(if event == EVENT_ISSUE_COMMENT { "issue" } else { "review" })),
                    // The first comment of a review thread; 0 for a thread's first comment.
                    ("commentReplyToId", int_or_zero(or(at(&comment, "in_reply_to_id"), Value::Int(0)))),
                    ("commentBody", or(at(&comment, "body"), "")),
                    ("commentUrl", or(at(&comment, "html_url"), "")),
                    ("commentAuthor", or(at(&comment_user, "login"), "")),
                    ("commentAuthorType", or(at(&comment_user, "type"), "")),
                    ("commentAuthorAssociation", or(at(&comment, "author_association"), "")),
                ])])
            }
            "installation" | "installation_repositories" => {
                let account = or(at(&installation, "account"), Value::Array(Array::new()));
                Ok(vec![object([
                    ("action", or(at(&payload, "action"), "")),
                    ("installationId", installation_id),
                    ("userName", or(at(&account, "login"), "")),
                    ("repositoriesAdded", repository_ids(&at(&payload, "repositories_added"))),
                    ("repositoriesRemoved", repository_ids(&at(&payload, "repositories_removed"))),
                ])])
            }
            _ => Ok(Vec::new()),
        }
    }

    fn event_header_name(&self) -> &str {
        "x-github-event"
    }

    fn signature_header_name(&self) -> &str {
        "x-hub-signature-256"
    }

    fn supported_webhook_scopes(&self) -> &'static [WebhookScope] {
        &[WebhookScope::Installation, WebhookScope::Repository]
    }

    fn repository_url(&self, owner: &str, repository_name: &str) -> String {
        format!("https://github.com/{owner}/{repository_name}")
    }

    fn organization_url(&self, owner: &str) -> Result<String> {
        Ok(format!("https://github.com/{owner}"))
    }

    fn branch_url(&self, owner: &str, repository_name: &str, branch: &str) -> String {
        format!("{}/tree/{branch}", self.repository_url(owner, repository_name))
    }

    fn commit_url(&self, owner: &str, repository_name: &str, commit_hash: &str) -> String {
        format!("{}/commit/{commit_hash}", self.repository_url(owner, repository_name))
    }

    fn file_url(&self, owner: &str, repository_name: &str, reference: &str) -> String {
        format!("{}/blob/{reference}", self.repository_url(owner, repository_name))
    }

    async fn repository_name(&self, repository_id: &str) -> Result<String> {
        let response = self.get(format!("/repositories/{}", encode_segment(repository_id, "Repository")?)).await?;
        let body = or(response.body, Value::Array(Array::new()));
        let fields = php::expect_array(&body, "array_key_exists", "#2 ($array)")?;
        if !fields.contains_key(&php_std::ArrayKey::from("name")) {
            return Err(Error::RepositoryNotFound("Repository not found".into()));
        }
        php::return_string(or(at(&body, "name"), ""), &format!("{CLASS}::getRepositoryName"))
    }

    async fn list_branches(&self, owner: &str, repository_name: &str) -> Result<Vec<Value>> {
        self.list_branches_page(owner, repository_name, 100, 1, "").await
    }

    async fn list_tags(&self, owner: &str, repository_name: &str, search: &str) -> Result<Vec<Value>> {
        let mut call =
            Call::get(format!("/repos/{}/git/matching-refs/tags/", encode_repository(owner, repository_name)?));
        if php::filled(&self.access_token) {
            call = call.auth(self.bearer());
        }
        let response = self.transport.call(call).await?;
        let Value::Array(refs) = &response.body else { return Ok(Vec::new()) };
        if !(200..300).contains(&response.status) {
            return Ok(Vec::new());
        }
        let mut tags = Vec::with_capacity(refs.len());
        for r in refs.values() {
            let reference = closure_array(r, CLASS, "listTags", 882, "ref")?;
            tags.push(php::str_replace("refs/tags/", "", &or(at(reference, "ref"), "")));
        }
        git::match_glob(tags, search)
    }

    async fn update_commit_status(
        &self,
        repository_name: &str,
        sha: &str,
        owner: &str,
        state: &str,
        description: &str,
        target_url: &str,
        context: &str,
    ) -> Result<()> {
        let response = self
            .transport
            .call(
                Call::post(format!(
                    "/repos/{}/statuses/{}",
                    encode_repository(owner, repository_name)?,
                    encode_reference(sha)?
                ))
                .auth(self.bearer())
                .params(object([
                    ("state", s(commit_status_state(state))),
                    ("target_url", s(target_url)),
                    ("description", s(description)),
                    ("context", s(context)),
                ])),
            )
            .await?;
        if response.status >= 400 {
            return Err(failed(format!("Failed to update commit status: HTTP {}", response.status), response.status));
        }
        Ok(())
    }

    /// GitHub reports a build as a check run, so it shows queued and running
    /// apart. A run cannot be named into a suite, so the suite joins the name
    /// as it does for a commit status, and the key finds the run again as its
    /// external id. A rebuild starts a new run instead of reopening a
    /// finished one. An installation that has not granted checks keeps
    /// getting commit statuses; one whose runs cannot be listed fails, since
    /// an unread list would start a second run beside the existing one.
    ///
    /// PHP: `GitHub::updateCheck()`.
    async fn update_check(
        &self,
        owner: &str,
        repository_name: &str,
        sha: &str,
        state: &str,
        name: &str,
        title: &str,
        summary: &str,
        details_url: &str,
        suite: &str,
        key: &str,
        suite_key: &str,
    ) -> Result<()> {
        let _ = suite_key;
        let name = if suite.is_empty() { name.to_owned() } else { format!("{name} ({suite})") };
        let key = if key.is_empty() { name.as_str() } else { key };
        let (status, conclusion) = match state {
            "queued" => ("queued", ""),
            "pending" => ("in_progress", ""),
            "success" => ("completed", "success"),
            "cancelled" => ("completed", "cancelled"),
            "neutral" => ("completed", "neutral"),
            "action_required" => ("completed", "action_required"),
            _ => ("completed", "failure"),
        };
        // `parent::updateCheck()` with the joined name and no suite: a commit status.
        let fallback = || {
            self.update_commit_status(
                repository_name,
                sha,
                owner,
                crate::adapter::check_status_state(state),
                title,
                details_url,
                &name,
            )
        };

        let response = self
            .transport
            .call(
                Call::get(format!(
                    "/repos/{}/commits/{}/check-runs",
                    encode_repository(owner, repository_name)?,
                    encode_reference(sha)?
                ))
                .auth(self.bearer())
                .params(object([("check_name", s(&name)), ("filter", s("latest"))])),
            )
            .await?;
        if response.status == 403 {
            return fallback().await;
        }
        if response.status >= 400 {
            return Err(failed(format!("Failed to list check runs: HTTP {}", response.status), response.status));
        }

        let body = if php::is_array(&response.body) { response.body } else { Value::Array(Array::new()) };
        let mut check_run_id = String::new();
        for run in each(&at(&body, "check_runs")) {
            if php::is_array(&run) && php::is_str(&or(at(&run, "external_id"), ""), key) {
                let id = at(&run, "id");
                if matches!(id, Value::Int(_) | Value::Float(_) | Value::Str(_) | Value::Bool(_)) {
                    if !php::is_str(&or(at(&run, "status"), ""), "completed") || status == "completed" {
                        check_run_id = php::text(php::string(&id).as_bytes());
                    }
                    break;
                }
            }
        }

        let run = CheckRun {
            name: name.clone(),
            status: status.to_owned(),
            conclusion: conclusion.to_owned(),
            title: title.to_owned(),
            summary: summary.to_owned(),
            details_url: details_url.to_owned(),
            external_id: key.to_owned(),
            ..CheckRun::default()
        };
        let result = if check_run_id.is_empty() {
            self.create_check_run(owner, repository_name, sha, &run).await
        } else {
            self.update_check_run(owner, repository_name, &check_run_id, &run).await
        };
        match result {
            Ok(_) => Ok(()),
            // Read access to checks lists runs but cannot write them
            Err(e) if e.code() == 403 => fallback().await,
            Err(e) => Err(e),
        }
    }

    async fn create_check_run(
        &self,
        owner: &str,
        repository_name: &str,
        head_sha: &str,
        run: &CheckRun,
    ) -> Result<Value> {
        let (status, completed_at) = settle(run)?;
        let mut body = object([("name", s(&run.name)), ("head_sha", s(head_sha)), ("status", s(&status))]);
        for (key, value) in [
            ("conclusion", run.conclusion.as_str()),
            ("completed_at", completed_at.as_str()),
            ("details_url", run.details_url.as_str()),
            ("external_id", run.external_id.as_str()),
            ("started_at", run.started_at.as_str()),
        ] {
            if php::filled(value) {
                php::set(&mut body, key, s(value));
            }
        }
        output(&mut body, run);
        let response = self
            .transport
            .call(
                Call::post(format!("/repos/{}/check-runs", encode_repository(owner, repository_name)?))
                    .auth(self.bearer())
                    .params(body),
            )
            .await?;
        if response.status >= 400 {
            return Err(failed(format!("Failed to create check run: HTTP {}", response.status), response.status));
        }
        Ok(with_string_id(response.body))
    }

    async fn check_run(&self, owner: &str, repository_name: &str, check_run_id: &str) -> Result<Value> {
        let response = self
            .get(format!(
                "/repos/{}/check-runs/{}",
                encode_repository(owner, repository_name)?,
                encode_segment(check_run_id, "Check run")?
            ))
            .await?;
        if response.status >= 400 {
            return Err(failed(
                format!("Failed to get check run {check_run_id}: HTTP {}", response.status),
                response.status,
            ));
        }
        Ok(with_string_id(response.body))
    }

    async fn update_check_run(
        &self,
        owner: &str,
        repository_name: &str,
        check_run_id: &str,
        run: &CheckRun,
    ) -> Result<Value> {
        let (status, completed_at) = settle(run)?;
        let mut body = Value::Array(Array::new());
        for (key, value) in [
            ("name", run.name.as_str()),
            ("status", status.as_str()),
            ("details_url", run.details_url.as_str()),
            ("external_id", run.external_id.as_str()),
            ("started_at", run.started_at.as_str()),
            ("conclusion", run.conclusion.as_str()),
            ("completed_at", completed_at.as_str()),
        ] {
            if php::filled(value) {
                php::set(&mut body, key, s(value));
            }
        }
        output(&mut body, run);
        let response = self
            .transport
            .call(
                Call::new(
                    Method::Patch,
                    format!(
                        "/repos/{}/check-runs/{}",
                        encode_repository(owner, repository_name)?,
                        encode_segment(check_run_id, "Check run")?
                    ),
                )
                .auth(self.bearer())
                .params(body),
            )
            .await?;
        if response.status >= 400 {
            return Err(failed(
                format!("Failed to update check run {check_run_id}: HTTP {}", response.status),
                response.status,
            ));
        }
        Ok(with_string_id(response.body))
    }

    async fn repository_tree(
        &self,
        owner: &str,
        repository_name: &str,
        branch: &str,
        recursive: bool,
    ) -> Result<Vec<Value>> {
        let suffix = if recursive { "?recursive=1" } else { "" };
        let response = self
            .get(format!(
                "/repos/{}/git/trees/{}{suffix}",
                encode_repository(owner, repository_name)?,
                encode_reference(branch)?
            ))
            .await?;
        if response.status == 404 {
            return Ok(Vec::new());
        }
        php::array_column(&or(response.at("tree"), Value::Array(Array::new())), "path")
    }

    async fn list_repository_languages(&self, owner: &str, repository_name: &str) -> Result<Vec<Value>> {
        let response = self.get(format!("/repos/{}/languages", encode_repository(owner, repository_name)?)).await?;
        let body = or(response.body, Value::Array(Array::new()));
        if !empty(&body) {
            return Ok(php::array_keys(php::expect_array(&body, "array_keys", "#1 ($array)")?));
        }
        Ok(Vec::new())
    }

    async fn list_repository_contents(
        &self,
        owner: &str,
        repository_name: &str,
        path: &str,
        reference: &str,
    ) -> Result<Vec<Value>> {
        let Ok(path) = encode_repository_path(path) else { return Ok(Vec::new()) };
        let mut url = format!("/repos/{}/contents", encode_repository(owner, repository_name)?);
        if php::filled(&path) {
            url.push_str(&format!("/{}", path));
        }
        if php::filled(reference) {
            url.push_str(&format!("?ref={}", php_std::encoding::urlencode(reference.as_bytes())));
        }
        let response = self.get(url).await?;
        if response.status == 404 {
            return Ok(Vec::new());
        }
        let body = or(response.body, Value::Array(Array::new()));
        contents_listing(&body)
    }

    async fn repository_content(
        &self,
        owner: &str,
        repository_name: &str,
        path: &str,
        reference: &str,
    ) -> Result<Value> {
        let mut url =
            format!("/repos/{}/contents/{}", encode_repository(owner, repository_name)?, encode_repository_path(path)?);
        if php::filled(reference) {
            url.push_str(&format!("?ref={}", php_std::encoding::urlencode(reference.as_bytes())));
        }
        let response = self.get(url).await?;
        if response.status != 200 {
            return Err(Error::file_not_found());
        }
        let body = or(response.body, Value::Array(Array::new()));
        if !php::is_str(&or(at(&body, "encoding"), ""), "base64") {
            return Err(Error::file_not_found());
        }
        let content =
            php_std::encoding::base64_decode(&php::string(&or(at(&body, "content"), "")), false).unwrap_or_default();
        Ok(object([
            ("sha", or(at(&body, "sha"), "")),
            ("size", or(at(&body, "size"), Value::Int(0))),
            ("content", s(content)),
        ]))
    }

    async fn commit(&self, owner: &str, repository_name: &str, commit_hash: &str) -> Result<Value> {
        let response = self
            .get(format!(
                "/repos/{}/commits/{}",
                encode_repository(owner, repository_name)?,
                encode_reference(commit_hash)?
            ))
            .await?;
        if response.status == 404 {
            return Err(Error::RepositoryNotFound("Commit not found.".into()));
        }
        if response.status == 422 {
            return Err(Error::exception("Commit not found or inaccessible.", 0));
        }
        let body = response.body;
        let author = or(at(&body, "author"), Value::Array(Array::new()));
        let commit = or(at(&body, "commit"), Value::Array(Array::new()));
        let commit_author = or(at(&commit, "author"), Value::Array(Array::new()));
        Ok(commit_shape([
            ("commitAuthor", or(at(&commit_author, "name"), "Unknown")),
            ("commitMessage", or(at(&commit, "message"), "No message")),
            ("commitAuthorAvatar", or(at(&author, "avatar_url"), "")),
            ("commitAuthorUrl", or(at(&author, "html_url"), "")),
            ("commitHash", or(at(&body, "sha"), "")),
            ("commitUrl", or(at(&body, "html_url"), "")),
        ]))
    }

    async fn latest_commit(&self, owner: &str, repository_name: &str, branch: &str) -> Result<Value> {
        let response = self
            .get(format!(
                "/repos/{}/commits/{}?per_page=1",
                encode_repository(owner, repository_name)?,
                encode_reference(branch)?
            ))
            .await?;
        if response.status == 404 {
            return Err(Error::RepositoryNotFound(format!("Branch not found: {branch}")));
        }
        if response.status >= 400 {
            return Err(failed(format!("Failed to get latest commit: HTTP {}", response.status), response.status));
        }
        let body = response.body;
        let commit = or(at(&body, "commit"), Value::Array(Array::new()));
        let commit_author = or(at(&commit, "author"), Value::Array(Array::new()));
        let author = match at(&body, "author") {
            a @ Value::Array(_) => a,
            _ => Value::Array(Array::new()),
        };
        Ok(commit_shape([
            ("commitAuthor", or(at(&commit_author, "name"), "")),
            ("commitMessage", or(at(&commit, "message"), "")),
            ("commitHash", or(at(&body, "sha"), "")),
            ("commitUrl", or(at(&body, "html_url"), "")),
            ("commitAuthorAvatar", or(at(&author, "avatar_url"), "")),
            ("commitAuthorUrl", or(at(&author, "html_url"), "")),
        ]))
    }

    async fn repository_presigned_url(
        &self,
        owner: &str,
        repository_name: &str,
        reference: &str,
        format: &str,
    ) -> Result<String> {
        if format != "tarball" && format != "zipball" {
            return Err(Error::exception(format!("Invalid archive format: {format}. Use 'tarball' or 'zipball'."), 0));
        }
        let mut url = format!("/repos/{}/{format}", encode_repository(owner, repository_name)?);
        if php::filled(reference) {
            // Keep slashes so nested branch names still resolve.
            url.push('/');
            url.push_str(&encode_reference(reference)?);
        }
        let response = self.transport.call(Call::get(url).auth(self.bearer()).raw().no_follow()).await?;
        if response.status == 404 {
            return Err(Error::RepositoryNotFound("Repository or ref not found.".into()));
        }
        if response.status == 401 || response.status == 403 {
            return Err(Error::exception(
                "Access denied to repository archive; check the access token and its permissions.",
                response.status,
            ));
        }
        let location = response.header("location").unwrap_or("");
        if location.is_empty() || location == "0" {
            return Err(failed(format!("Failed to get presigned URL: HTTP {}", response.status), response.status));
        }
        Ok(location.to_owned())
    }
}

#[async_trait]
impl Git for GitHub {
    async fn create_file(
        &self,
        owner: &str,
        repository_name: &str,
        filepath: &str,
        content: &[u8],
        message: &str,
        branch: &str,
    ) -> Result<Value> {
        let mut payload = object([("message", s(message)), ("content", s(php_std::encoding::base64_encode(content)))]);
        if php::filled(branch) {
            php::set(&mut payload, "branch", s(branch));
        }
        let response = self
            .transport
            .call(
                Call::new(
                    Method::Put,
                    format!(
                        "/repos/{}/contents/{}",
                        encode_repository(owner, repository_name)?,
                        encode_repository_path(filepath)?
                    ),
                )
                .auth(self.bearer())
                .params(payload),
            )
            .await?;
        if response.status >= 400 {
            return Err(failed(format!("Failed to create file {filepath}: HTTP {}", response.status), response.status));
        }
        Ok(or(response.body, Value::Array(Array::new())))
    }

    async fn create_branch(
        &self,
        owner: &str,
        repository_name: &str,
        new_branch: &str,
        old_branch: &str,
    ) -> Result<Value> {
        let latest = self.latest_commit(owner, repository_name, old_branch).await?;
        let sha = at(&latest, "commitHash");
        let response = self
            .transport
            .call(
                Call::post(format!("/repos/{}/git/refs", encode_repository(owner, repository_name)?))
                    .auth(self.bearer())
                    .params(object([("ref", s(format!("refs/heads/{new_branch}"))), ("sha", sha)])),
            )
            .await?;
        Ok(or(response.body, Value::Array(Array::new())))
    }

    async fn create_pull_request(
        &self,
        _owner: &str,
        _repository_name: &str,
        _title: &str,
        _head: &str,
        _base: &str,
        _body: &str,
    ) -> Result<Value> {
        Err(Error::exception("Not implemented", 0))
    }

    async fn create_webhook(
        &self,
        owner: &str,
        repository_name: &str,
        url: &str,
        secret: &str,
        events: &[&str],
    ) -> Result<WebhookId> {
        let response = self
            .transport
            .call(
                Call::post(format!("/repos/{}/hooks", encode_repository(owner, repository_name)?))
                    .auth(self.bearer())
                    .params(object([
                        ("name", s("web")),
                        ("active", Value::Bool(true)),
                        ("events", php::list(events.iter().map(s).collect())),
                        ("config", object([("url", s(url)), ("content_type", s("json")), ("secret", s(secret))])),
                    ])),
            )
            .await?;
        if response.status >= 400 {
            return Err(failed(format!("Failed to create webhook: HTTP {}", response.status), response.status));
        }
        let id = path(&response.body, &["id"]);
        if matches!(id, Value::Null) {
            return Err(Error::exception("Webhook created but response did not include an id", 0));
        }
        Ok(WebhookId::Int(php::int(&id)))
    }

    async fn create_tag(
        &self,
        _owner: &str,
        _repository_name: &str,
        _tag: &str,
        _target: &str,
        _message: &str,
    ) -> Result<Value> {
        Err(Error::exception("createTag() is not implemented for GitHub", 0))
    }

    async fn commit_statuses(&self, _owner: &str, _repository_name: &str, _commit_hash: &str) -> Result<Vec<Value>> {
        Err(Error::exception("getCommitStatuses() is not implemented for GitHub", 0))
    }
}

/// A check run's status and completion time once a conclusion settles it:
/// a conclusion completes the run, now unless given.
pub(crate) fn settle(run: &CheckRun) -> Result<(String, String)> {
    if run.status == "completed" && !php::filled(&run.conclusion) {
        return Err(Error::exception("conclusion is required when status is 'completed'", 0));
    }
    let mut status = run.status.clone();
    let mut completed_at = run.completed_at.clone();
    if php::filled(&run.conclusion) {
        status = "completed".into();
        if !php::filled(&completed_at) {
            completed_at = time::gmdate_now("Y-m-d\\TH:i:s\\Z");
        }
    }
    Ok((status, completed_at))
}

/// The output of a check run (only with both a title and a summary).
fn output(body: &mut Value, run: &CheckRun) {
    if php::filled(&run.title) && php::filled(&run.summary) {
        let mut output = Value::Array(Array::new());
        for (key, value) in [("title", &run.title), ("summary", &run.summary), ("text", &run.text)] {
            if php::filled(value) {
                php::set(&mut output, key, s(value));
            }
        }
        if !run.annotations.is_empty() {
            php::set(&mut output, "annotations", Value::Array(run.annotations.clone()));
        }
        if !run.images.is_empty() {
            php::set(&mut output, "images", Value::Array(run.images.clone()));
        }
        php::set(body, "output", output);
    }
    if !run.actions.is_empty() {
        php::set(body, "actions", Value::Array(run.actions.clone()));
    }
}

/// A check run with its id as a string.
fn with_string_id(body: Value) -> Value {
    let mut run = match body {
        Value::Null => Value::Array(Array::new()),
        other => other,
    };
    let id = Value::Str(php::string(&or(at(&run, "id"), "")));
    php::set(&mut run, "id", id);
    run
}

/// The branch a push delivery's ref names: only the leading `refs/heads/`
/// is stripped, so a branch named like a ref keeps its name; a ref that is
/// not a string names none.
pub(crate) fn push_branch(reference: &Value) -> Value {
    match reference {
        Value::Str(text) => {
            let bytes = text.as_bytes();
            Value::Str(php_std::Str::from(bytes.strip_prefix(b"refs/heads/".as_slice()).unwrap_or(bytes).to_vec()))
        }
        _ => s(""),
    }
}

/// `"$a$infix$b"` when both are non-empty, `''` otherwise.
pub(crate) fn concat_if_both(a: &Value, infix: &str, b: &Value) -> Value {
    if !empty(a) && !empty(b) { joined(&[&php::string(a), infix.as_bytes(), &php::string(b)]) } else { s("") }
}

/// Byte strings joined.
pub(crate) fn concat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// Byte strings joined, as a string value.
pub(crate) fn joined(parts: &[&[u8]]) -> Value {
    Value::Str(php_std::Str::from(parts.concat()))
}

/// A contents listing as `{name, size, type}` entries: a list of items, or
/// one item for a file.
pub(crate) fn contents_listing(body: &Value) -> Result<Vec<Value>> {
    let items = if !empty(&php::at_index(body, 0)) {
        body.clone()
    } else if !empty(body) {
        php::list(vec![body.clone()])
    } else {
        Value::Array(Array::new())
    };
    let Value::Array(items) = items else {
        // A non-empty string body: foreach over it warns and lists nothing.
        return Ok(Vec::new());
    };
    Ok(items
        .values()
        .map(|item| {
            let kind = or(at(item, "type"), "file");
            object([
                ("name", or(at(item, "name"), "")),
                ("size", or(at(item, "size"), Value::Int(0))),
                ("type", s(if php::is_str(&kind, "file") { "file" } else { "dir" })),
            ])
        })
        .collect())
}

/// The ids of the repositories an `installation_repositories` event lists, as
/// strings: entries without an integer or digit-string `id` are skipped.
fn repository_ids(repositories: &Value) -> Value {
    let Value::Array(repositories) = repositories else { return php::list(Vec::new()) };
    let ids = repositories
        .values()
        .filter_map(|repository| match at(repository, "id") {
            id @ Value::Int(_) => Some(s(php::string(&id).as_bytes())),
            Value::Str(id) if php_std::string::ctype_digit(id.as_bytes()) => Some(Value::Str(id)),
            _ => None,
        })
        .collect();
    php::list(ids)
}
