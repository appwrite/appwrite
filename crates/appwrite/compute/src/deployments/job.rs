//! OpenRuntimes job body for deployment submissions. Both manual routes use
//! a signed source download. Remote sources need an additional archive step.
use appwrite_core::config::Config;
use appwrite_core::database::{Project, documents::Attributes};
use appwrite_core::device::{self, Code};
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType};
use appwrite_executor::jobs::{CreateError, Jobs, build_id};
use appwrite_runtimes::{RuntimeInfo, RuntimeRegistry, Specification, specification};
use std::collections::BTreeMap;
use utopia_database::{Document, datetime::Timestamp};
use utopia_storage::{DeviceType, Local};
use utopia_system::env_or;

use appwrite_core::auth::jwt;
use php_std::encoding::rawurlencode;
use php_std::string::escapeshellarg;
use serde::Serialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
const API_KEY_EPHEMERAL: &str = "ephemeral";
const KEY_PURPOSE_CLAIM: &str = "purpose";
const KEY_PURPOSE: &str = "api-key";
const TOKEN_TYPE_SOURCE: &str = "source";

/// Source descriptor for `jobs-service` sidecar artifacts.
#[derive(Debug, Clone)]
enum BuildSource {
    /// Uploaded flat tarball stored on Appwrite's functions/sites device (fetched via presigned GET).
    Uploaded,
    /// Remote archive URL (e.g. GitHub/GitLab/Bitbucket/Gitea presigned tarball).
    ArchiveUrl { url: String, subdir: String, headers: BTreeMap<String, String> },
    /// Remote Git HTTPS clone URL (e.g. Origin).
    GitClone { url: String, reference: String, subdir: String, headers: BTreeMap<String, String> },
}

/// Output & cache storage layout attached to a build job.
#[derive(Debug, Clone)]
enum StoragePlan {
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
enum ArchiveFormat {
    Squashfs,
    Erofs,
    Tar,
}

impl ArchiveFormat {
    fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "squashfs" => Ok(Self::Squashfs),
            "erofs" => Ok(Self::Erofs),
            "tar" => Ok(Self::Tar),
            other => Err(format!("Unsupported _APP_COMPUTE_BUILD_FORMAT \"{other}\"")),
        }
    }

    fn artifact_name(self) -> &'static str {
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
struct CreateJobRequest {
    id: String,
    image: String,
    command: String,
    cpu: f64,
    memory: i64,
    timeout_seconds: i64,
    workspace: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    meta: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    environment: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    artifacts: Vec<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    volumes: Vec<VolumeSpec>,
    callback: CallbackSpec,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct VolumeSpec {
    source: String,
    path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    sub_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct CallbackSpec {
    url: String,
    events: Vec<&'static str>,
    #[serde(skip_serializing_if = "String::is_empty")]
    key: String,
}
/// Validates a variable key against Kubernetes' `IsEnvVarName` rule (`VariableKey::isEnvVarName`).
fn is_env_var_name(key: &str) -> bool {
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
fn cache_key(project_id: &str, resource_id: &str, image: &str) -> String {
    let hex_digest = hex::encode(Sha256::digest(format!("{project_id}:{resource_id}:{image}").as_bytes()));
    hex_digest[..48].to_owned()
}

/// Signs a short-lived HS256 download token matching `Appwrite\Deployment\Token::sign()`.
fn sign_source_token(signing_key: &str, deployment_id: &str, ttl_secs: i64) -> String {
    let mut claims = Map::new();
    claims.insert("deploymentId".to_owned(), Value::String(deployment_id.to_owned()));
    claims.insert("type".to_owned(), Value::String(TOKEN_TYPE_SOURCE.to_owned()));
    jwt::encode(signing_key, claims, ttl_secs)
}

/// Signs the ephemeral API key JWT matching `Deployments::variables()`.
fn sign_ephemeral_api_key(
    signing_key: &str,
    project: &Project,
    resource: &Document,
    scopes: &[String],
    timeout_secs: i64,
) -> String {
    let mut claims = Map::new();
    claims.insert(KEY_PURPOSE_CLAIM.to_owned(), Value::String(KEY_PURPOSE.to_owned()));
    claims.insert("projectId".to_owned(), Value::String(project.id.clone()));
    claims.insert("projectSequence".to_owned(), Value::String(project.sequence.clone()));
    claims.insert("scopes".to_owned(), Value::Array(scopes.iter().cloned().map(Value::String).collect()));
    // `Deployments::claims()`: the function or site the key is minted for
    let resource_claim = if resource.collection() == "sites" { "siteId" } else { "functionId" };
    claims.insert(resource_claim.to_owned(), Value::String(resource.id().to_owned()));
    let token = jwt::encode(signing_key, claims, timeout_secs);
    format!("{API_KEY_EPHEMERAL}_{token}")
}

/// Everything a build's job is made from.
struct BuildJob<'a> {
    config: &'a Config,
    signing_key: &'a str,
    project: &'a Project,
    resource: &'a Document,
    deployment: &'a Document,
    runtime: &'a RuntimeInfo,
    spec: Specification,
    build_command: &'a str,
    /// Written to the build's log before the build starts.
    notice: Option<&'a str>,
    scopes: &'a [String],
    variables: &'a Variables,
    timeout_secs: i64,
    source: &'a BuildSource,
    storage: &'a StoragePlan,
}

/// `OPEN_RUNTIMES_BUILD_COMPRESSION`, the volumes, and the environment a build's storage needs.
type StorageSetup<'a> = (&'a str, Vec<VolumeSpec>, BTreeMap<String, String>);

impl BuildJob<'_> {
    /// The request that creates the job, matching `Deployments::payload()`.
    fn request(&self) -> Result<CreateJobRequest, String> {
        let Self { config, signing_key, project, resource, deployment, runtime, spec, variables, .. } = *self;
        let is_site = resource.collection() == "sites";
        let min_memory = if matches!(resource.string_or_empty("framework").as_str(), "analog" | "tanstack-start") {
            4096
        } else if is_site {
            2048
        } else {
            1024
        };
        let memory = spec.memory.max(min_memory);

        let endpoint = utopia_system::env("_APP_JOBS_ENDPOINT")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("http://{}", config.platform["apiHostname"].as_str().unwrap_or(&config.domain)));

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
        let build_output = if !matches!(deployment.string_or_empty("buildOutput").as_str(), "" | "0") {
            deployment.string_or_empty("buildOutput")
        } else {
            resource.string_or_empty("outputDirectory")
        };

        let system_vars: Vec<(String, String)> = vec![
            ("OPEN_RUNTIMES_ENTRYPOINT".into(), deployment.string_or_empty("entrypoint")),
            ("OPEN_RUNTIMES_OUTPUT_DIRECTORY".into(), build_output),
            ("APPWRITE_VERSION".into(), appwrite_core::VERSION.to_owned()),
            ("APPWRITE_REGION".into(), project.region.clone()),
            ("APPWRITE_DEPLOYMENT_TYPE".into(), deployment.string_or_empty("type")),
            ("APPWRITE_VCS_REPOSITORY_ID".into(), deployment.string_or_empty("providerRepositoryId")),
            ("APPWRITE_VCS_REPOSITORY_NAME".into(), deployment.string_or_empty("providerRepositoryName")),
            ("APPWRITE_VCS_REPOSITORY_OWNER".into(), deployment.string_or_empty("providerRepositoryOwner")),
            ("APPWRITE_VCS_REPOSITORY_URL".into(), deployment.string_or_empty("providerRepositoryUrl")),
            ("APPWRITE_VCS_REPOSITORY_BRANCH".into(), deployment.string_or_empty("providerBranch")),
            ("APPWRITE_VCS_REPOSITORY_BRANCH_URL".into(), deployment.string_or_empty("providerBranchUrl")),
            ("APPWRITE_VCS_COMMIT_HASH".into(), deployment.string_or_empty("providerCommitHash")),
            ("APPWRITE_VCS_COMMIT_MESSAGE".into(), deployment.string_or_empty("providerCommitMessage")),
            ("APPWRITE_VCS_COMMIT_URL".into(), deployment.string_or_empty("providerCommitUrl")),
            ("APPWRITE_VCS_COMMIT_AUTHOR_NAME".into(), deployment.string_or_empty("providerCommitAuthor")),
            ("APPWRITE_VCS_COMMIT_AUTHOR_URL".into(), deployment.string_or_empty("providerCommitAuthorUrl")),
            ("APPWRITE_VCS_ROOT_DIRECTORY".into(), deployment.string_or_empty("providerRootDirectory")),
            (format!("APPWRITE_{prefix}_API_ENDPOINT"), format!("{endpoint}/v1")),
            (format!("APPWRITE_{prefix}_API_KEY"), api_key),
            (format!("APPWRITE_{prefix}_ID"), resource.id().to_owned()),
            (format!("APPWRITE_{prefix}_NAME"), resource.string_or_empty("name")),
            (format!("APPWRITE_{prefix}_DEPLOYMENT"), deployment.id().to_owned()),
            (format!("APPWRITE_{prefix}_PROJECT_ID"), project.id.clone()),
            (format!("APPWRITE_{prefix}_RUNTIME_NAME"), runtime.name.to_owned()),
            (format!("APPWRITE_{prefix}_RUNTIME_VERSION"), runtime.version.to_owned()),
            (format!("APPWRITE_{prefix}_CPUS"), format_cpus(spec.cpus)),
            (format!("APPWRITE_{prefix}_MEMORY"), memory.to_string()),
            ("OPEN_RUNTIMES_NFT".into(), env_or("_APP_OPEN_RUNTIMES_NFT", "enabled").into_owned()),
        ];
        for (k, v) in system_vars {
            env.insert(k, v);
        }
        // PHP adds these helper defaults with array union, preserving existing keys.
        env.entry("OPEN_RUNTIMES_BUILD_INPUT_DIR".into()).or_insert_with(|| "/mnt/code/source".into());
        env.entry("OPEN_RUNTIMES_BUILD_COMPRESSION".into()).or_insert_with(|| build_compression.to_owned());
        if is_site {
            env.entry("OPEN_RUNTIMES_BUILD_MANIFEST".into()).or_insert_with(|| "/mnt/code/manifest.json".into());
        }
        for (k, v) in storage_env {
            env.entry(k).or_insert(v);
        }

        let mut meta = BTreeMap::new();
        meta.insert("projectId".into(), project.id.clone());
        meta.insert("deploymentId".into(), deployment.id().to_owned());
        meta.insert("resourceId".into(), resource.id().to_owned());
        meta.insert("resourceType".into(), resource.collection().to_owned());
        meta.insert("secrets".into(), variables.fingerprint.clone());

        Ok(CreateJobRequest {
            id: build_id(&project.id, deployment.id()),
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
                key: config.jobs_secret.expose().clone(),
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
                let token = sign_source_token(self.signing_key, deployment.id(), ttl);
                let query = if !project.document.string_or_empty("parentId").is_empty() {
                    format!(
                        "type={TOKEN_TYPE_SOURCE}&project={}&environment={}&token={token}",
                        rawurlencode(project.document.string_or_empty("parentId").as_bytes()),
                        rawurlencode(project.document.string_or_empty("environmentId").as_bytes()),
                    )
                } else {
                    format!("type={TOKEN_TYPE_SOURCE}&project={}&token={token}", rawurlencode(project.id.as_bytes()),)
                };
                let source_url = format!(
                    "{endpoint}/v1/{}/{}/deployments/{}/download?{query}",
                    resource.collection(),
                    resource.id(),
                    deployment.id()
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
                        shell_quote(&self.deployment.string_or_empty("entrypoint"))?,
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

struct Variables {
    /// The project's variables, overridden by the resource's own.
    values: BTreeMap<String, String>,
    /// `Redaction::fingerprint()`: the Jobs worker compares it with the variables it masks the
    /// build's logs with, and withholds the logs when a secret changed in between.
    fingerprint: String,
}

impl Variables {
    /// Reads `varsProject` and `vars` of a function or site document.
    fn from_resource(resource: &Document) -> Result<Self, String> {
        let mut values = BTreeMap::new();
        let mut secrets = Vec::new();
        for attribute in ["varsProject", "vars"] {
            for variable in resource.documents(attribute).map_err(|e| format!("Failed reading {attribute}: {e}"))? {
                values.insert(variable.string_or_empty("key"), variable.string_or_empty("value"));
                if matches!(variable.get("secret"), Some(utopia_database::Value::Bool(true))) {
                    secrets.push(format!("{}@{}", variable.id(), variable.string_or_empty("$updatedAt")));
                }
            }
        }
        secrets.sort();
        Ok(Self { values, fingerprint: hex::encode(Sha256::digest(secrets.join("\n"))) })
    }
}

fn build_command(context: &ActionContext<'_>, resource: &Document, deployment: &Document) -> String {
    if resource.collection() != "sites" {
        return deployment.string_or_empty("buildCommands");
    }
    let key = resource.string_or_empty("framework");
    let framework = context.site_frameworks().and_then(|list| list.iter().find(|f| f.key == key));
    [
        framework.map_or("", |f| &f.env_command),
        &deployment.string_or_empty("buildCommands"),
        framework.map_or("", |f| &f.bundle_command),
    ]
    .into_iter()
    .filter(|command| !matches!(*command, "" | "0"))
    .collect::<Vec<_>>()
    .join(" && ")
}

fn archive_format(config: &Config) -> appwrite_core::Result<Option<ArchiveFormat>> {
    if !config.edition.eq_ignore_ascii_case("cloud") {
        return Ok(None);
    }
    ArchiveFormat::parse(&env_or("_APP_COMPUTE_BUILD_FORMAT", "squashfs")).map(Some).map_err(Error::internal)
}

pub(super) fn path(config: &Config, project: &str, id: &str) -> appwrite_core::Result<String> {
    let name = match archive_format(config)? {
        Some(format) => format.artifact_name(),
        None => match env_or("_APP_COMPUTE_BUILD_COMPRESSION", "gzip").as_ref() {
            "none" => "code.tar",
            "squashfs" => "code.sqfs",
            _ => "code.tar.gz",
        },
    };
    Ok(device::code(Code::Builds, project)?.path(&format!("{id}/{name}")))
}

async fn storage(
    context: &ActionContext<'_>,
    resource: &Document,
    deployment: &Document,
    image: &str,
    remote: bool,
) -> appwrite_core::Result<StoragePlan> {
    let project = &context.project().id;
    let id = deployment.id();
    let builds = device::code(Code::Builds, project)?;
    let cache_key = cache_key(project, resource.id(), image);
    let cache_path = builds.path(&format!("cache/{cache_key}.sqfs"));
    let compression = env_or("_APP_COMPUTE_BUILD_COMPRESSION", "gzip").into_owned();
    let path = deployment.string_or_empty("buildPath");
    if builds.kind() == DeviceType::Local {
        let output_dir = php_std::path::dirname(&path);
        let cache_dir = php_std::path::dirname(&cache_path);
        if let Some(local) = builds.as_any().downcast_ref::<Local>() {
            local.create_directory(&output_dir).await;
            local.create_directory(&cache_dir).await;
        }
        return Ok(StoragePlan::LocalVolume {
            volume: env_or("_APP_BUILDS_VOLUME", "appwrite-builds").into_owned(),
            compression,
            project_id: project.clone(),
            deployment_id: id.to_owned(),
            output_dir,
            cache_dir,
            cache_path,
            staged_source_path: remote.then(|| builds.path(&format!("{id}/source.tar.gz"))),
        });
    }
    let settings = device::Settings::from_env().code().map_err(Error::internal)?;
    let output_url = settings.object_url(&path);
    let cache_url = settings.object_url(&cache_path);
    let cache_exists = builds.exists(&cache_path).await.unwrap_or(false);
    let source_upload_url = if remote {
        let folder = if resource.collection() == "sites" { Code::Sites } else { Code::Functions };
        Some(settings.object_url(&device::code(folder, project)?.path(&format!("{id}.gz"))))
    } else {
        None
    };
    Ok(match archive_format(context.config())? {
        Some(format) => {
            StoragePlan::CloudS3 { format, cache_key, output_url, cache_url, cache_exists, source_upload_url }
        }
        None => StoragePlan::CeS3 {
            compression,
            artifact_name: path.rsplit('/').next().unwrap_or_default().to_owned(),
            cache_key,
            output_url,
            cache_url,
            cache_exists,
            source_upload_url,
        },
    })
}

fn source(value: Option<Value>) -> appwrite_core::Result<BuildSource> {
    let Some(value) = value else { return Ok(BuildSource::Uploaded) };
    let subdir = value["subdir"].as_str().unwrap_or_default().to_owned();
    let headers = match value.get("headers") {
        Some(Value::Object(map)) => {
            serde_json::from_value(Value::Object(map.clone())).map_err(|_| Error::internal("Invalid source headers"))?
        }
        _ => BTreeMap::new(),
    };
    if let Some(url) = value["clone"].as_str() {
        return Ok(BuildSource::GitClone {
            url: url.to_owned(),
            reference: value["ref"].as_str().unwrap_or_default().to_owned(),
            subdir,
            headers,
        });
    }
    let url = value["url"].as_str().ok_or_else(|| Error::internal("Missing archive URL"))?.to_owned();
    Ok(BuildSource::ArchiveUrl { url, subdir, headers })
}

pub(super) async fn create(
    context: &ActionContext<'_>,
    resource: &Document,
    deployment: &Document,
    timeout: i64,
    remote: Option<Value>,
) -> appwrite_core::Result<()> {
    if context.is_shadow() || appwrite_core::shadow::dry_run().is_some() {
        return Err(Error::internal("Cannot submit a deployment build in a shadow or dry-run request."));
    }
    let config = context.config();
    let site = resource.collection() == "sites";
    let version = if site { "v5".to_owned() } else { resource.string("version").unwrap_or_else(|| "v2".to_owned()) };
    let key = super::build::runtime_key(resource);
    let registry = RuntimeRegistry::for_host(&config.functions_runtimes);
    let runtime = registry.get(&version, &key).ok_or_else(|| {
        Error::with_message(ErrorType::FunctionRuntimeUnsupported, format!("Runtime \"{key}\" is not supported"))
    })?;
    let variables = Variables::from_resource(resource).map_err(Error::internal)?;
    for key in variables.values.keys() {
        if !is_env_var_name(key) {
            return Err(Error::with_message(
                ErrorType::VariableInvalidKey,
                format!(
                    "Variable key {} is not a valid environment variable name. Update or delete this variable, then retry the deployment.",
                    serde_json::to_string(key).unwrap_or_else(|_| format!("\"{key}\""))
                ),
            ));
        }
    }

    let mut scopes = resource.strings("scopes");
    if !site {
        scopes = appwrite_runtimes::function_scopes(&scopes);
    } else if config.edition.eq_ignore_ascii_case("cloud") && !scopes.iter().any(|s| s == "proxy.invalidations.write") {
        scopes.push("proxy.invalidations.write".into());
    }
    let storage = storage(context, resource, deployment, &runtime.image, remote.is_some()).await?;
    let source = source(remote)?;
    let notice = context.runtime_stages().build_notice(&key, Timestamp::now(), resource.collection());
    let request = BuildJob {
        config,
        signing_key: &config.signing_key,
        project: context.project(),
        resource,
        deployment,
        runtime,
        spec: specification(&resource.string_or_empty("buildSpecification")),
        build_command: &build_command(context, resource, deployment),
        notice: notice.as_deref(),
        scopes: &scopes,
        variables: &variables,
        timeout_secs: timeout,
        source: &source,
        storage: &storage,
    }
    .request()
    .map_err(Error::internal)?;
    let body = serde_json::to_vec(&request).map_err(|_| Error::internal("Failed encoding build job"))?;
    Jobs::new(config.jobs_host.clone(), config.jobs_secret.expose().clone()).create(body).await.map_err(|error| {
        match error {
            CreateError::Http(status) => Error::with_code(ErrorType::GeneralUnknown, "Jobs submission failed", status),
            CreateError::Internal(message) => Error::internal(message),
        }
    })
}
