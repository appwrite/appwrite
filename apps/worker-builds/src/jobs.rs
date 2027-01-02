//! OpenRuntimes `jobs-service` HTTP client (`POST /v1/jobs`) and `Deployments::payload()` builder,
//! supporting both Cloud's S3 sidecar packing (`erofs`/`squashfs`/`tar`) and CE's local volume
//! strategy.

use std::collections::BTreeMap;
use std::time::Duration;

use appwrite_core::auth::jwt;
use php_std::encoding::rawurlencode;
use php_std::string::escapeshellarg;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use utopia_client::{Client, Method};

use crate::config::Config;
use crate::payload::{
    DeploymentPayload, PlatformPayload, ProjectPayload, ResourcePayload, RuntimeInfo, SpecInfo, Variables,
};

const API_KEY_EPHEMERAL: &str = "ephemeral";
const KEY_PURPOSE_CLAIM: &str = "purpose";
const KEY_PURPOSE: &str = "api-key";
const TOKEN_TYPE_SOURCE: &str = "source";

/// Source descriptor for `jobs-service` sidecar artifacts.
#[derive(Debug, Clone)]
pub enum BuildSource {
    /// Uploaded flat tarball stored on Appwrite's functions/sites device (fetched via presigned GET).
    Uploaded,
    /// Remote archive URL (e.g. GitHub/GitLab/Bitbucket/Gitea presigned tarball).
    ArchiveUrl { url: String, subdir: String, headers: BTreeMap<String, String> },
    /// Remote Git HTTPS clone URL (e.g. Origin).
    GitClone { url: String, reference: String, subdir: String, headers: BTreeMap<String, String> },
}

/// Output & cache storage layout attached to a build job.
#[derive(Debug, Clone)]
pub enum StoragePlan {
    /// Cloud S3 sidecar mode (`OPEN_RUNTIMES_BUILD_COMPRESSION=skip`, sidecar packs & uploads).
    CloudS3 {
        format: ArchiveFormat,
        cache_key: String,
        output_url: String,
        cache_url: String,
        cache_exists: bool,
        source_upload_url: Option<String>,
    },
    /// CE S3 sidecar mode (`build.sh` compresses directly, sidecar uploads).
    CeS3 {
        compression: String,
        artifact_name: String,
        cache_key: String,
        output_url: String,
        cache_url: String,
        cache_exists: bool,
        source_upload_url: Option<String>,
    },
    /// CE local volume mount mode.
    LocalVolume {
        volume: String,
        compression: String,
        project_id: String,
        deployment_id: String,
        output_dir: String,
        cache_dir: String,
        cache_path: String,
        staged_source_path: Option<String>,
    },
}

/// Cloud sidecar archive format (`_APP_COMPUTE_BUILD_FORMAT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveFormat {
    Squashfs,
    Erofs,
    Tar,
}

impl ArchiveFormat {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "squashfs" => Ok(Self::Squashfs),
            "erofs" => Ok(Self::Erofs),
            "tar" => Ok(Self::Tar),
            other => Err(format!("Unsupported _APP_COMPUTE_BUILD_FORMAT \"{other}\"")),
        }
    }

    pub fn artifact_name(self) -> &'static str {
        match self {
            Self::Squashfs => "code.sqfs",
            Self::Erofs => "code.erofs",
            Self::Tar => "code.tar.gz",
        }
    }

    fn wire_format(self) -> &'static str {
        match self {
            Self::Squashfs => "squashfs",
            Self::Erofs => "erofs",
            Self::Tar => "tar",
        }
    }

    fn wire_compression(self) -> &'static str {
        match self {
            Self::Squashfs => "lz4",
            Self::Erofs => "lz4hc",
            Self::Tar => "gzip",
        }
    }

    fn block_size(self) -> Option<usize> {
        match self {
            Self::Squashfs => Some(128 * 1024),
            Self::Erofs | Self::Tar => None,
        }
    }
}

/// Wire payload for `POST /v1/jobs` matching `OpenRuntimes\Orchestrator\Jobs::create()`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateJobRequest {
    pub id: String,
    pub image: String,
    pub command: String,
    pub cpu: f64,
    pub memory: i64,
    pub timeout_seconds: i64,
    pub workspace: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub meta: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub environment: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub artifacts: Vec<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub volumes: Vec<VolumeSpec>,
    pub callback: CallbackSpec,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeSpec {
    pub source: String,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CallbackSpec {
    pub url: String,
    pub events: Vec<&'static str>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub key: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Job {
    #[serde(default)]
    id: String,
}

/// HTTP client for OpenRuntimes `jobs-service`.
#[derive(Clone)]
pub struct JobsClient {
    host: String,
    secret: String,
    client: Client,
}

impl JobsClient {
    pub fn new(host: String, secret: String) -> Self {
        let client = Client::new().with_timeout(Duration::from_secs(30));
        Self { host: host.trim_end_matches('/').to_owned(), secret, client }
    }

    /// Submits a job. One the service already has, from a delivery whose answer was lost, counts as submitted.
    pub async fn create(&self, request: &CreateJobRequest) -> Result<(), String> {
        if self.host.is_empty() {
            return Err("_APP_JOBS_HOST is not configured".to_owned());
        }
        let body = serde_json::to_vec(request).map_err(|e| format!("Failed encoding job payload: {e}"))?;
        let (status, answer) = self.send(Method::POST, "/v1/jobs", body).await?;
        if (200..300).contains(&status) {
            return Ok(());
        }
        let refusal = || format!("jobs-service returned HTTP {status}: {}", String::from_utf8_lossy(&answer));
        if status != 409 {
            return Err(refusal());
        }

        let (found, job) = self.send(Method::GET, &format!("/v1/jobs/{}", request.id), Vec::new()).await?;
        if !(200..300).contains(&found) {
            return Err(format!("jobs-service returned HTTP {found} for the job it already has"));
        }
        // The service answers with the ID the job was created with, including its case.
        let job: Job = serde_json::from_slice(&job).map_err(|e| format!("Invalid jobs-service response: {e}"))?;
        if job.id == request.id { Ok(()) } else { Err(refusal()) }
    }

    async fn send(&self, method: Method, path: &str, body: Vec<u8>) -> Result<(u16, Vec<u8>), String> {
        let url = format!("{}{path}", self.host);
        let mut request = self.client.request(method, &url).header("content-type", "application/json").body(body);
        if !self.secret.is_empty() {
            request = request.header("authorization", format!("Bearer {}", self.secret));
        }
        let response = request.send().await.map_err(|e| format!("jobs-service request failed: {e}"))?;
        Ok((response.status().as_u16(), response.body().to_vec()))
    }
}

/// Validates a variable key against Kubernetes' `IsEnvVarName` rule (`VariableKey::isEnvVarName`).
pub fn is_env_var_name(key: &str) -> bool {
    if key.is_empty() || key == "." || key == ".." || key.starts_with("..") {
        return false;
    }
    let mut bytes = key.bytes();
    let Some(first) = bytes.next() else { return false };
    if !(first.is_ascii_alphabetic() || first == b'_' || first == b'-' || first == b'.') {
        return false;
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.')
}

/// Deterministic build-cache key matching `Deployments::cacheKey()`.
pub fn cache_key(project_id: &str, resource_id: &str, image: &str) -> String {
    let hex_digest = hex::encode(Sha256::digest(format!("{project_id}:{resource_id}:{image}").as_bytes()));
    hex_digest[..48].to_owned()
}

/// Job ID matching `Deployments::id()`. The API cancels and deletes a build's job by it.
pub fn job_id(project_id: &str, deployment_id: &str) -> String {
    format!("{}-build", appwrite_executor::runtime_id(project_id, deployment_id))
}

/// Signs a short-lived HS256 download token matching `Appwrite\Deployment\Token::sign()`.
pub fn sign_source_token(signing_key: &str, deployment_id: &str, ttl_secs: i64) -> String {
    let mut claims = Map::new();
    claims.insert("deploymentId".to_owned(), Value::String(deployment_id.to_owned()));
    claims.insert("type".to_owned(), Value::String(TOKEN_TYPE_SOURCE.to_owned()));
    jwt::encode(signing_key, claims, ttl_secs)
}

/// Signs the ephemeral API key JWT matching `Deployments::variables()`.
pub fn sign_ephemeral_api_key(
    signing_key: &str,
    project: &ProjectPayload,
    resource: &ResourcePayload,
    scopes: &[String],
    timeout_secs: i64,
) -> String {
    let mut claims = Map::new();
    claims.insert(KEY_PURPOSE_CLAIM.to_owned(), Value::String(KEY_PURPOSE.to_owned()));
    claims.insert("projectId".to_owned(), Value::String(project.id.clone()));
    claims.insert("projectSequence".to_owned(), Value::String(project.sequence.clone()));
    claims.insert("scopes".to_owned(), Value::Array(scopes.iter().cloned().map(Value::String).collect()));
    // `Deployments::claims()`: the function or site the key is minted for
    let resource_claim = if resource.is_site() { "siteId" } else { "functionId" };
    claims.insert(resource_claim.to_owned(), Value::String(resource.id.clone()));
    let token = jwt::encode(signing_key, claims, timeout_secs);
    format!("{API_KEY_EPHEMERAL}_{token}")
}

/// Everything a build's job is made from.
pub struct BuildJob<'a> {
    pub config: &'a Config,
    pub signing_key: &'a str,
    pub project: &'a ProjectPayload,
    pub resource: &'a ResourcePayload,
    pub deployment: &'a DeploymentPayload,
    pub platform: &'a PlatformPayload,
    pub runtime: &'a RuntimeInfo,
    pub spec: SpecInfo,
    pub build_command: &'a str,
    /// Written to the build's log before the build starts.
    pub notice: Option<&'a str>,
    pub scopes: &'a [String],
    pub variables: &'a Variables,
    pub timeout_secs: i64,
    pub source: &'a BuildSource,
    pub storage: &'a StoragePlan,
}

/// `OPEN_RUNTIMES_BUILD_COMPRESSION`, the volumes, and the environment a build's storage needs.
type StorageSetup<'a> = (&'a str, Vec<VolumeSpec>, BTreeMap<String, String>);

impl BuildJob<'_> {
    /// The request that creates the job, matching `Deployments::payload()`.
    pub fn request(&self) -> Result<CreateJobRequest, String> {
        let Self { config, signing_key, project, resource, deployment, runtime, spec, variables, .. } = *self;
        for key in variables.values.keys() {
            if !is_env_var_name(key) {
                return Err(format!(
                    "Variable key {} is not a valid environment variable name. Update or delete this variable, then retry the deployment.",
                    serde_json::to_string(key).unwrap_or_else(|_| format!("\"{key}\""))
                ));
            }
        }

        let is_site = resource.is_site();
        let min_memory = if matches!(resource.framework.as_str(), "analog" | "tanstack-start") {
            4096
        } else if is_site {
            2048
        } else {
            1024
        };
        let memory = spec.memory.max(min_memory);

        let endpoint = config
            .jobs
            .endpoint
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("http://{}", self.platform.api_hostname));

        let (mut artifacts, stage_cmd) = self.source_artifacts(&endpoint)?;

        // Site manifest read-back post-job
        if is_site {
            artifacts.push(json!({
                "id": "manifest",
                "type": "read",
                "in": "manifest.json",
                "format": "json",
                "depends": "job",
            }));
        }

        let (build_compression, volumes, storage_env) = self.storage_artifacts(&mut artifacts)?;

        // Build command: `/usr/local/server/helpers/build.sh [<quoted command>]`
        let build_sh = if self.build_command.is_empty() {
            "'/usr/local/server/helpers/build.sh'".to_owned()
        } else {
            format!("'/usr/local/server/helpers/build.sh' {}", shell_quote(self.build_command)?)
        };
        // A deprecated runtime still builds, and its build log says from when it won't.
        let notice =
            self.notice.map(|notice| Ok::<_, String>(format!("'echo' {}", shell_quote(notice)?))).transpose()?;
        let command = [stage_cmd, notice, Some(build_sh)].into_iter().flatten().collect::<Vec<_>>().join(" && ");

        // Environment variables: user vars first, then system vars overriding them, then storage defaults
        // (using PHP `+` semantics for storage_env so explicit user vars like npm_config_audit win).
        let mut env = variables.values.clone();
        let api_key = sign_ephemeral_api_key(signing_key, project, resource, self.scopes, self.timeout_secs);
        let prefix = if is_site { "SITE" } else { "FUNCTION" };
        let build_output = if !deployment.build_output.is_empty() {
            deployment.build_output.clone()
        } else {
            resource.output_directory.clone()
        };

        let system_vars: Vec<(String, String)> = vec![
            ("OPEN_RUNTIMES_ENTRYPOINT".into(), deployment.entrypoint.clone()),
            ("OPEN_RUNTIMES_OUTPUT_DIRECTORY".into(), build_output),
            ("APPWRITE_VERSION".into(), appwrite_core::VERSION.to_owned()),
            ("APPWRITE_REGION".into(), project.region.clone()),
            ("APPWRITE_DEPLOYMENT_TYPE".into(), deployment.r#type.clone()),
            ("APPWRITE_VCS_REPOSITORY_ID".into(), deployment.provider_repository_id.clone()),
            ("APPWRITE_VCS_REPOSITORY_NAME".into(), deployment.provider_repository_name.clone()),
            ("APPWRITE_VCS_REPOSITORY_OWNER".into(), deployment.provider_repository_owner.clone()),
            ("APPWRITE_VCS_REPOSITORY_URL".into(), deployment.provider_repository_url.clone()),
            ("APPWRITE_VCS_REPOSITORY_BRANCH".into(), deployment.provider_branch.clone()),
            ("APPWRITE_VCS_REPOSITORY_BRANCH_URL".into(), deployment.provider_branch_url.clone()),
            ("APPWRITE_VCS_COMMIT_HASH".into(), deployment.provider_commit_hash.clone()),
            ("APPWRITE_VCS_COMMIT_MESSAGE".into(), deployment.provider_commit_message.clone()),
            ("APPWRITE_VCS_COMMIT_URL".into(), deployment.provider_commit_url.clone()),
            ("APPWRITE_VCS_COMMIT_AUTHOR_NAME".into(), deployment.provider_commit_author.clone()),
            ("APPWRITE_VCS_COMMIT_AUTHOR_URL".into(), deployment.provider_commit_author_url.clone()),
            ("APPWRITE_VCS_ROOT_DIRECTORY".into(), deployment.provider_root_directory.clone()),
            (format!("APPWRITE_{prefix}_API_ENDPOINT"), format!("{endpoint}/v1")),
            (format!("APPWRITE_{prefix}_API_KEY"), api_key),
            (format!("APPWRITE_{prefix}_ID"), resource.id.clone()),
            (format!("APPWRITE_{prefix}_NAME"), resource.name.clone()),
            (format!("APPWRITE_{prefix}_DEPLOYMENT"), deployment.id.clone()),
            (format!("APPWRITE_{prefix}_PROJECT_ID"), project.id.clone()),
            (format!("APPWRITE_{prefix}_RUNTIME_NAME"), runtime.name.clone()),
            (format!("APPWRITE_{prefix}_RUNTIME_VERSION"), runtime.version.clone()),
            (format!("APPWRITE_{prefix}_CPUS"), format_cpus(spec.cpus)),
            (format!("APPWRITE_{prefix}_MEMORY"), memory.to_string()),
            ("OPEN_RUNTIMES_NFT".into(), config.open_runtimes_nft.clone()),
            ("OPEN_RUNTIMES_BUILD_INPUT_DIR".into(), "/mnt/code/source".into()),
            ("OPEN_RUNTIMES_BUILD_COMPRESSION".into(), build_compression.to_owned()),
        ];
        for (k, v) in system_vars {
            env.insert(k, v);
        }
        if is_site {
            env.entry("OPEN_RUNTIMES_BUILD_MANIFEST".into()).or_insert_with(|| "/mnt/code/manifest.json".into());
        }
        for (k, v) in storage_env {
            env.entry(k).or_insert(v);
        }

        let mut meta = BTreeMap::new();
        meta.insert("projectId".into(), project.id.clone());
        meta.insert("deploymentId".into(), deployment.id.clone());
        meta.insert("resourceId".into(), resource.id.clone());
        meta.insert("resourceType".into(), resource.collection.clone());
        meta.insert("secrets".into(), variables.fingerprint.clone());

        Ok(CreateJobRequest {
            id: job_id(&project.id, &deployment.id),
            image: runtime.image.clone(),
            command,
            cpu: spec.cpus,
            memory,
            timeout_seconds: self.timeout_secs,
            workspace: "/mnt/code".into(),
            meta,
            environment: env,
            artifacts,
            volumes,
            callback: CallbackSpec {
                url: format!("{endpoint}/v1/jobs/event"),
                events: vec![
                    "orchestrator.job.log",
                    "orchestrator.job.exit",
                    "orchestrator.job.complete",
                    "orchestrator.job.artifact",
                ],
                key: config.jobs.secret.expose().to_owned(),
            },
        })
    }

    /// The artifacts that put the source in place, and the command that stages it for a local volume.
    fn source_artifacts(&self, endpoint: &str) -> Result<(Vec<Value>, Option<String>), String> {
        let mut artifacts: Vec<Value> = Vec::new();
        let mut stage_cmd: Option<String> = None;

        match self.source {
            BuildSource::GitClone { url, reference, subdir, headers } => {
                let mut art = json!({
                    "id": "source",
                    "type": "clone",
                    "in": url,
                    "out": "source",
                    "ref": reference,
                });
                let subdir = subdir.trim_matches('/');
                if !subdir.is_empty() {
                    art["subdir"] = Value::String(subdir.to_owned());
                }
                if !headers.is_empty() {
                    art["headers"] = json!(headers);
                }
                artifacts.push(art);
                append_remote_source_archive(&mut artifacts, "source", self.storage, &mut stage_cmd)?;
            }
            BuildSource::ArchiveUrl { url, subdir, headers } => {
                let mut dl = json!({
                    "id": "source",
                    "type": "download",
                    "in": url,
                    "out": "source.tar.gz",
                });
                if !headers.is_empty() {
                    dl["headers"] = json!(headers);
                }
                artifacts.push(dl);
                let mut unarchive = json!({
                    "id": "extract",
                    "type": "unarchive",
                    "in": "source.tar.gz",
                    "out": "source",
                    "strip": true,
                    "depends": "source",
                });
                let subdir = subdir.trim_matches('/');
                if !subdir.is_empty() {
                    unarchive["subdir"] = Value::String(subdir.to_owned());
                }
                artifacts.push(unarchive);
                append_remote_source_archive(&mut artifacts, "extract", self.storage, &mut stage_cmd)?;
            }
            BuildSource::Uploaded => {
                let Self { project, resource, deployment, .. } = self;
                let ttl = self.timeout_secs + 300;
                let token = sign_source_token(self.signing_key, &deployment.id, ttl);
                let query = if !project.parent_id.is_empty() {
                    format!(
                        "type={TOKEN_TYPE_SOURCE}&project={}&environment={}&token={token}",
                        rawurlencode(project.parent_id.as_bytes()),
                        rawurlencode(project.environment_id.as_bytes()),
                    )
                } else {
                    format!("type={TOKEN_TYPE_SOURCE}&project={}&token={token}", rawurlencode(project.id.as_bytes()),)
                };
                let source_url = format!(
                    "{endpoint}/v1/{}/{}/deployments/{}/download?{query}",
                    resource.collection, resource.id, deployment.id
                );
                artifacts.push(json!({
                    "id": "source",
                    "type": "download",
                    "in": source_url,
                    "out": "source.tar.gz",
                }));
                artifacts.push(json!({
                    "id": "extract",
                    "type": "unarchive",
                    "in": "source.tar.gz",
                    "out": "source",
                    "depends": "source",
                }));
            }
        }
        Ok((artifacts, stage_cmd))
    }

    /// Adds the artifacts that store the output and the cache.
    fn storage_artifacts(&self, artifacts: &mut Vec<Value>) -> Result<StorageSetup<'_>, String> {
        let mut volumes = Vec::new();
        let mut storage_env: BTreeMap<String, String> = BTreeMap::new();
        let build_compression: &str;

        match self.storage {
            StoragePlan::CloudS3 { format, cache_key, output_url, cache_url, cache_exists, .. } => {
                build_compression = "skip";
                if *cache_exists {
                    artifacts.push(json!({
                        "id": "cachePull",
                        "type": "download",
                        "in": cache_url,
                        "out": format!("cache/{cache_key}.sqfs"),
                    }));
                }
                // build.sh (skip) leaves the raw output and a `.extracted` marker. A build command can
                // change how it packs, so a missing marker fails the build, and the start metadata comes
                // from the deployment rather than from the container.
                artifacts.push(json!({
                    "id": "packaging",
                    "type": "stat",
                    "in": "output/.extracted",
                    "depends": "job",
                }));
                artifacts.push(json!({
                    "id": "metadata",
                    "type": "write",
                    "in": format!(
                        "OPEN_RUNTIMES_ENTRYPOINT={}\nOPEN_RUNTIMES_CLEANUP=none\nOPEN_RUNTIMES_COMPRESSION=skip\n",
                        shell_quote(&self.deployment.entrypoint)?,
                    ),
                    "out": "output/.open-runtimes",
                    "depends": "packaging",
                }));
                let mut archive = json!({
                    "id": "archive",
                    "type": "archive",
                    "in": "output",
                    "out": format.artifact_name(),
                    "format": format.wire_format(),
                    "compression": format.wire_compression(),
                    "depends": "metadata",
                });
                if let Some(bs) = format.block_size() {
                    archive["blockSize"] = Value::from(bs);
                }
                artifacts.push(archive);
                artifacts.push(json!({
                    "id": "output",
                    "type": "upload",
                    "in": format.artifact_name(),
                    "out": output_url,
                    "depends": "archive",
                }));
                artifacts.push(json!({
                    "id": "cache",
                    "type": "upload",
                    "in": format!("cache/{cache_key}.sqfs"),
                    "out": cache_url,
                    "depends": "job",
                }));
                storage_env.insert("OPEN_RUNTIMES_BUILD_OUTPUT_DIR".into(), "/mnt/code/output".into());
                storage_env
                    .insert("OPEN_RUNTIMES_BUILD_CACHE_ARTIFACT".into(), format!("/mnt/code/cache/{cache_key}.sqfs"));
                storage_env.insert("npm_config_audit".into(), "false".into());
            }
            StoragePlan::CeS3 {
                compression, artifact_name, cache_key, output_url, cache_url, cache_exists, ..
            } => {
                build_compression = compression.as_str();
                if *cache_exists {
                    artifacts.push(json!({
                        "id": "cachePull",
                        "type": "download",
                        "in": cache_url,
                        "out": format!("cache/{cache_key}.sqfs"),
                    }));
                }
                artifacts.push(json!({
                    "id": "output",
                    "type": "upload",
                    "in": format!("output/{artifact_name}"),
                    "out": output_url,
                    "depends": "job",
                }));
                artifacts.push(json!({
                    "id": "cache",
                    "type": "upload",
                    "in": format!("cache/{cache_key}.sqfs"),
                    "out": cache_url,
                    "depends": "job",
                }));
                storage_env.insert("OPEN_RUNTIMES_BUILD_OUTPUT_DIR".into(), "/mnt/code/output".into());
                storage_env
                    .insert("OPEN_RUNTIMES_BUILD_CACHE_ARTIFACT".into(), format!("/mnt/code/cache/{cache_key}.sqfs"));
            }
            StoragePlan::LocalVolume {
                volume,
                compression,
                project_id,
                deployment_id,
                output_dir,
                cache_dir,
                cache_path,
                ..
            } => {
                build_compression = compression.as_str();
                volumes.push(VolumeSpec {
                    source: volume.clone(),
                    path: output_dir.clone(),
                    sub_path: Some(format!("app-{project_id}/{deployment_id}")),
                });
                volumes.push(VolumeSpec {
                    source: volume.clone(),
                    path: cache_dir.clone(),
                    sub_path: Some(format!("app-{project_id}/cache")),
                });
                storage_env.insert("OPEN_RUNTIMES_BUILD_OUTPUT_DIR".into(), output_dir.clone());
                storage_env.insert("OPEN_RUNTIMES_BUILD_CACHE_ARTIFACT".into(), cache_path.clone());
            }
        }
        Ok((build_compression, volumes, storage_env))
    }
}

fn append_remote_source_archive(
    artifacts: &mut Vec<Value>,
    depends: &str,
    storage: &StoragePlan,
    stage_cmd: &mut Option<String>,
) -> Result<(), String> {
    artifacts.push(json!({
        "id": "sourceArchive",
        "type": "archive",
        "in": "source",
        "out": "source-root.tar.gz",
        "format": "tar",
        "compression": "gzip",
        "depends": depends,
    }));
    artifacts.push(json!({
        "id": "sourceSize",
        "type": "stat",
        "in": "source-root.tar.gz",
        "depends": "sourceArchive",
    }));
    match storage {
        StoragePlan::CloudS3 { source_upload_url: Some(url), .. }
        | StoragePlan::CeS3 { source_upload_url: Some(url), .. } => {
            artifacts.push(json!({
                "id": "sourceUpload",
                "type": "upload",
                "in": "source-root.tar.gz",
                "out": url,
                "depends": "sourceArchive",
            }));
        }
        StoragePlan::LocalVolume { staged_source_path: Some(staged), .. } => {
            let dir = std::path::Path::new(staged)
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| "/".to_owned());
            *stage_cmd = Some(format!(
                "{{ {{ 'mkdir' '-p' {} && 'cp' '/mnt/code/source-root.tar.gz' {}; }} || 'true'; }}",
                shell_quote(&dir)?,
                shell_quote(staged)?,
            ));
        }
        _ => {}
    }
    Ok(())
}

fn shell_quote(s: &str) -> Result<String, String> {
    let quoted = escapeshellarg(s.as_bytes()).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&quoted).into_owned())
}

fn format_cpus(cpus: f64) -> String {
    if cpus.fract() == 0.0 { format!("{}", cpus as i64) } else { cpus.to_string() }
}

#[cfg(test)]
mod tests {
    use utopia_config::{Config as _, Environment};

    use super::*;

    #[test]
    fn job_id_matches_php_for_hyphenated_ids() {
        assert_eq!(job_id("project", "d1"), "project-d1-build");
        assert_eq!(job_id("my-project", "d1"), "my-project-d1-10-build");
        assert_eq!(job_id("project", "d-1"), "project-d-1-7-build");
    }

    #[test]
    fn env_var_name_matches_php_variable_key_guard() {
        assert!(is_env_var_name("API_KEY"));
        assert!(is_env_var_name("MY-VAR.1"));
        assert!(is_env_var_name("_PRIVATE"));
        assert!(!is_env_var_name(""));
        assert!(!is_env_var_name("."));
        assert!(!is_env_var_name(".."));
        assert!(!is_env_var_name("..foo"));
        assert!(!is_env_var_name("1ABC"));
        assert!(!is_env_var_name("BAD\tKEY"));
    }

    #[test]
    fn cloud_erofs_site_job_payload_matches_php_wire_shape() {
        let cfg = Config::load(&[&Environment::from_iter([
            ("_APP_EDITION", "cloud"),
            ("_APP_JOBS_ENDPOINT", "http://appwrite.cloud"),
            ("_APP_JOBS_SECRET", "jobs-secret"),
        ])])
        .unwrap();

        let project = ProjectPayload {
            id: "proj-1".into(),
            sequence: "42".into(),
            region: "fra".into(),
            parent_id: "parent-1".into(),
            environment_id: "env-1".into(),
            ..Default::default()
        };
        let resource = ResourcePayload {
            id: "site-1".into(),
            collection: "sites".into(),
            name: "My Site".into(),
            framework: "tanstack-start".into(),
            output_directory: "dist".into(),
            ..Default::default()
        };
        let deployment = DeploymentPayload {
            id: "dep-1".into(),
            r#type: "vcs".into(),
            provider_commit_hash: "abc123".into(),
            entrypoint: "it's.js".into(),
            ..Default::default()
        };
        let runtime =
            RuntimeInfo { image: "openruntimes/node:v5-22".into(), name: "Node.js".into(), version: "22".into() };
        let storage = StoragePlan::CloudS3 {
            format: ArchiveFormat::Erofs,
            cache_key: cache_key("proj-1", "site-1", &runtime.image),
            output_url: "s3://builds/app-proj-1/dep-1/code.erofs".into(),
            cache_url: "s3://builds/app-proj-1/cache/k.sqfs".into(),
            cache_exists: true,
            source_upload_url: None,
        };

        let req = BuildJob {
            config: &cfg,
            signing_key: "signing-key",
            project: &project,
            resource: &resource,
            deployment: &deployment,
            platform: &PlatformPayload { api_hostname: "cloud.appwrite.io".into(), ..Default::default() },
            runtime: &runtime,
            spec: SpecInfo { cpus: 0.5, memory: 512 },
            build_command: "npm run build",
            notice: Some("Node's end of life"),
            scopes: &[],
            variables: &Variables { fingerprint: "secrets-hash".into(), ..Default::default() },
            timeout_secs: 900,
            source: &BuildSource::Uploaded,
            storage: &storage,
        }
        .request()
        .unwrap();

        assert_eq!(req.id, "proj-1-dep-1-6-build");
        assert_eq!(
            req.command,
            r"'echo' 'Node'\''s end of life' && '/usr/local/server/helpers/build.sh' 'npm run build'"
        );
        // tanstack-start enforces 4096 MiB minimum build memory
        assert_eq!(req.memory, 4096);
        assert_eq!(req.environment.get("OPEN_RUNTIMES_BUILD_COMPRESSION").map(String::as_str), Some("skip"));
        assert_eq!(req.environment.get("npm_config_audit").map(String::as_str), Some("false"));
        assert_eq!(
            req.environment.get("OPEN_RUNTIMES_BUILD_MANIFEST").map(String::as_str),
            Some("/mnt/code/manifest.json")
        );
        // Uploaded source URL uses parentId + environmentId for Cloud environments
        let source_in = req.artifacts[0]["in"].as_str().unwrap();
        assert!(source_in.contains("project=parent-1&environment=env-1&token="), "{source_in}");
        // Verify erofs archive artifact compression
        let archive = req.artifacts.iter().find(|a| a["id"] == "archive").unwrap();
        assert_eq!(archive["format"], "erofs");
        assert_eq!(archive["compression"], "lz4hc");
        assert!(archive.get("blockSize").is_none());

        // The chain that fails a build whose own command changed how build.sh packs
        let packed: Vec<(&str, &str)> = req
            .artifacts
            .iter()
            .filter(|a| ["packaging", "metadata", "archive", "output"].contains(&a["id"].as_str().unwrap()))
            .map(|a| (a["id"].as_str().unwrap(), a["depends"].as_str().unwrap()))
            .collect();
        assert_eq!(
            packed,
            [("packaging", "job"), ("metadata", "packaging"), ("archive", "metadata"), ("output", "archive")]
        );
        let metadata = req.artifacts.iter().find(|a| a["id"] == "metadata").unwrap();
        assert_eq!(
            metadata["in"],
            "OPEN_RUNTIMES_ENTRYPOINT='it'\\''s.js'\nOPEN_RUNTIMES_CLEANUP=none\nOPEN_RUNTIMES_COMPRESSION=skip\n"
        );
        assert_eq!(req.meta["secrets"], "secrets-hash");

        let key = req.environment["APPWRITE_SITE_API_KEY"].strip_prefix("ephemeral_").unwrap();
        let claims = jwt::decode("signing-key", key, 900).unwrap();
        assert_eq!(claims["siteId"], "site-1");
        assert_eq!(claims["projectId"], "proj-1");
    }
}
