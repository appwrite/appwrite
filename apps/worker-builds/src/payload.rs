//! Typed deserialization of `Appwrite\Event\Message\Build` queue payloads.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The enriched `v1-builds` queue payload produced by `Appwrite\Event\Message\Build::toArray()`.
#[derive(Debug, Clone, Deserialize)]
pub struct BuildPayload {
    #[serde(default)]
    pub project: ProjectPayload,
    #[serde(default)]
    pub resource: ResourcePayload,
    #[serde(default)]
    pub deployment: DeploymentPayload,
    #[serde(default)]
    pub r#type: String,
    #[serde(default)]
    pub template: Option<TemplatePayload>,
    #[serde(default)]
    pub platform: PlatformPayload,
    #[serde(default)]
    pub timeout: Option<i64>,
    #[serde(default)]
    pub installation: Option<InstallationPayload>,
    #[serde(default, rename = "previewDomain")]
    pub preview_domain: String,
    #[serde(default)]
    pub runtime: Option<RuntimeInfo>,
    #[serde(default)]
    pub spec: Option<SpecInfo>,
    #[serde(default, rename = "buildCommand")]
    pub build_command: Option<String>,
    #[serde(default)]
    pub scopes: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProjectPayload {
    #[serde(default, rename = "$id")]
    pub id: String,
    #[serde(default, rename = "$sequence", deserialize_with = "de_string_or_int")]
    pub sequence: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub database: String,
    #[serde(default)]
    pub region: String,
    #[serde(default, rename = "teamId")]
    pub team_id: String,
    #[serde(default, rename = "teamInternalId", deserialize_with = "de_string_or_int")]
    pub team_internal_id: String,
    #[serde(default, rename = "parentId")]
    pub parent_id: String,
    #[serde(default, rename = "environmentId")]
    pub environment_id: String,
    #[serde(default, rename = "readPermissions")]
    pub read_permissions: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ResourcePayload {
    #[serde(default, rename = "$id")]
    pub id: String,
    #[serde(default, rename = "$sequence", deserialize_with = "de_string_or_int")]
    pub sequence: String,
    #[serde(default, rename = "$collection")]
    pub collection: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub runtime: String,
    #[serde(default, rename = "buildRuntime")]
    pub build_runtime: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub framework: String,
    #[serde(default, rename = "buildSpecification")]
    pub build_specification: String,
    #[serde(default, rename = "outputDirectory")]
    pub output_directory: String,
    #[serde(default, rename = "installationId")]
    pub installation_id: String,
    #[serde(default, rename = "repositoryId")]
    pub repository_id: String,
    #[serde(default, rename = "providerRepositoryId")]
    pub provider_repository_id: String,
    #[serde(default, rename = "providerRootDirectory")]
    pub provider_root_directory: String,
    #[serde(default, rename = "providerSilentMode")]
    pub provider_silent_mode: bool,
    #[serde(default = "default_true", rename = "providerStatuses")]
    pub provider_statuses: bool,
    #[serde(default)]
    pub scopes: Vec<String>,
}

impl ResourcePayload {
    pub fn is_site(&self) -> bool {
        self.collection == "sites"
    }

    pub fn resource_key(&self) -> Result<&'static str, String> {
        match self.collection.as_str() {
            "functions" => Ok("functionId"),
            "sites" => Ok("siteId"),
            other => Err(format!("Invalid resource type \"{other}\"")),
        }
    }

    pub fn version(&self) -> &str {
        if self.is_site() {
            "v5"
        } else if self.version.is_empty() {
            "v2"
        } else {
            &self.version
        }
    }

    pub fn runtime_key(&self) -> &str {
        if self.is_site() { &self.build_runtime } else { &self.runtime }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeploymentPayload {
    #[serde(default, rename = "$id")]
    pub id: String,
    #[serde(default, rename = "$sequence", deserialize_with = "de_string_or_int")]
    pub sequence: String,
    #[serde(default)]
    pub r#type: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub entrypoint: String,
    #[serde(default, rename = "buildCommands")]
    pub build_commands: String,
    #[serde(default, rename = "buildOutput")]
    pub build_output: String,
    #[serde(default, rename = "installationId")]
    pub installation_id: String,
    #[serde(default, rename = "providerRepositoryId")]
    pub provider_repository_id: String,
    #[serde(default, rename = "providerRepositoryOwner")]
    pub provider_repository_owner: String,
    #[serde(default, rename = "providerRepositoryName")]
    pub provider_repository_name: String,
    #[serde(default, rename = "providerRepositoryUrl")]
    pub provider_repository_url: String,
    #[serde(default, rename = "providerBranch")]
    pub provider_branch: String,
    #[serde(default, rename = "providerBranchUrl")]
    pub provider_branch_url: String,
    #[serde(default, rename = "providerCommitHash")]
    pub provider_commit_hash: String,
    #[serde(default, rename = "providerCommitMessage")]
    pub provider_commit_message: String,
    #[serde(default, rename = "providerCommitUrl")]
    pub provider_commit_url: String,
    #[serde(default, rename = "providerCommitAuthor")]
    pub provider_commit_author: String,
    #[serde(default, rename = "providerCommitAuthorUrl")]
    pub provider_commit_author_url: String,
    #[serde(default, rename = "providerCommentId")]
    pub provider_comment_id: String,
    #[serde(default, rename = "providerRootDirectory")]
    pub provider_root_directory: String,
    #[serde(default)]
    pub activate: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TemplatePayload {
    #[serde(default, rename = "repositoryName")]
    pub repository_name: String,
    #[serde(default, rename = "ownerName")]
    pub owner_name: String,
    #[serde(default, rename = "rootDirectory")]
    pub root_directory: String,
    #[serde(default, rename = "referenceType")]
    pub reference_type: String,
    #[serde(default, rename = "referenceValue")]
    pub reference_value: String,
}

impl TemplatePayload {
    pub fn is_present(&self) -> bool {
        !self.repository_name.is_empty()
            && !self.owner_name.is_empty()
            && !self.reference_type.is_empty()
            && !self.reference_value.is_empty()
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PlatformPayload {
    #[serde(default, rename = "apiHostname")]
    pub api_hostname: String,
    #[serde(default, rename = "consoleHostname")]
    pub console_hostname: String,
    #[serde(default, rename = "consoleUrl")]
    pub console_url: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct InstallationPayload {
    #[serde(default, rename = "$id")]
    pub id: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default, rename = "providerInstallationId", deserialize_with = "de_string_or_int")]
    pub provider_installation_id: String,
    #[serde(default)]
    pub personal: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct RuntimeInfo {
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
pub struct SpecInfo {
    pub cpus: f64,
    pub memory: i64,
}

impl SpecInfo {
    /// Fallback table matching `app/config/specifications.php` when `BuildMessage.spec` is absent.
    pub fn from_slug(slug: &str) -> Self {
        match slug {
            "s-0.5vcpu-512mb" => Self { cpus: 0.5, memory: 512 },
            "s-1vcpu-512mb" => Self { cpus: 1.0, memory: 512 },
            "s-1vcpu-1gb" => Self { cpus: 1.0, memory: 1024 },
            "s-2vcpu-2gb" => Self { cpus: 2.0, memory: 2048 },
            "s-2vcpu-4gb" => Self { cpus: 2.0, memory: 4096 },
            "s-4vcpu-4gb" => Self { cpus: 4.0, memory: 4096 },
            "s-4vcpu-8gb" => Self { cpus: 4.0, memory: 8192 },
            "s-8vcpu-4gb" => Self { cpus: 8.0, memory: 4096 },
            "s-8vcpu-8gb" => Self { cpus: 8.0, memory: 8192 },
            _ => Self { cpus: 1.0, memory: 512 },
        }
    }
}

fn default_true() -> bool {
    true
}

fn de_string_or_int<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let val = Value::deserialize(deserializer)?;
    Ok(match val {
        Value::String(s) => s,
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    })
}
