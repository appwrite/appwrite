//! Typed deserialization of `Appwrite\Event\Message\Build` queue payloads.

use std::collections::BTreeMap;

use appwrite_core::database::documents::Attributes;
use appwrite_runtimes::specification;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use utopia_database::{Document, Value as DbValue};

/// `app/config/frameworks.json`: the commands that wrap a site's build command.
const FRAMEWORKS: &str = include_str!("../../../app/config/frameworks.json");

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
    #[serde(default)]
    pub runtime: Option<RuntimeInfo>,
    #[serde(default)]
    pub spec: Option<SpecInfo>,
    #[serde(default, rename = "buildCommand")]
    pub build_command: Option<String>,
    #[serde(default)]
    pub scopes: Option<Vec<String>>,
}

impl BuildPayload {
    /// Reads a queue message. PHP sends an attribute that was never set as `null`, which stands
    /// for the attribute's default as much as leaving it out does.
    pub fn parse(mut message: Value) -> Result<Self, String> {
        strip_nulls(&mut message);
        serde_json::from_value(message).map_err(|e| format!("Invalid build payload: {e}"))
    }
}

/// Reads a database document as the payload type the queue carries for it.
pub fn from_document<T: serde::de::DeserializeOwned>(document: &Document) -> Result<T, String> {
    let mut value = document_json(document);
    strip_nulls(&mut value);
    serde_json::from_value(value).map_err(|e| format!("Invalid document \"{}\": {e}", document.id()))
}

/// A document as JSON, its nested documents included.
pub fn document_json(document: &Document) -> Value {
    DbValue::Array(document.array_copy()).to_json()
}

fn strip_nulls(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.retain(|_, v| !v.is_null());
            map.values_mut().for_each(strip_nulls);
        }
        Value::Array(items) => items.iter_mut().for_each(strip_nulls),
        _ => {}
    }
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

/// The variables a build receives and the fingerprint of the secret ones, both from one read of
/// its function or site.
#[derive(Debug, Clone, Default)]
pub struct Variables {
    /// The project's variables, overridden by the resource's own.
    pub values: BTreeMap<String, String>,
    /// `Redaction::fingerprint()`: the Jobs worker compares it with the variables it masks the
    /// build's logs with, and withholds the logs when a secret changed in between.
    pub fingerprint: String,
}

impl Variables {
    /// Reads `varsProject` and `vars` of a function or site document.
    pub fn from_resource(resource: &Document) -> Result<Self, String> {
        let mut values = BTreeMap::new();
        let mut secrets = Vec::new();
        for attribute in ["varsProject", "vars"] {
            for variable in resource.documents(attribute).map_err(|e| format!("Failed reading {attribute}: {e}"))? {
                values.insert(variable.string_or_empty("key"), variable.string_or_empty("value"));
                if matches!(variable.get("secret"), Some(DbValue::Bool(true))) {
                    secrets.push(format!("{}@{}", variable.id(), variable.string_or_empty("$updatedAt")));
                }
            }
        }
        secrets.sort();
        Ok(Self { values, fingerprint: hex::encode(Sha256::digest(secrets.join("\n"))) })
    }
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
    /// The specification of a message queued before the API resolved it.
    pub fn from_slug(slug: &str) -> Self {
        let spec = specification(slug);
        Self { cpus: spec.cpus, memory: spec.memory }
    }
}

/// `Deployments::command()`, for a message queued before the API resolved it: the deployment's
/// build command, wrapped for a site with its framework's env and bundle commands.
pub fn build_command(resource: &ResourcePayload, deployment: &DeploymentPayload) -> String {
    if !resource.is_site() {
        return deployment.build_commands.clone();
    }
    let frameworks: Value = serde_json::from_str(FRAMEWORKS).unwrap_or_default();
    let framework = &frameworks[resource.framework.as_str()];
    [
        framework["envCommand"].as_str().unwrap_or_default(),
        &deployment.build_commands,
        framework["bundleCommand"].as_str().unwrap_or_default(),
    ]
    .into_iter()
    .filter(|command| !command.is_empty())
    .collect::<Vec<_>>()
    .join(" && ")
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn attributes_php_sends_as_null_read_as_their_defaults() {
        let payload = BuildPayload::parse(json!({
            "type": "deployment",
            "project": { "$id": "p", "$sequence": 7, "teamId": null },
            "resource": { "$id": "f", "$collection": "functions", "installationId": null, "scopes": null, "providerStatuses": null },
            "deployment": { "$id": "d", "providerCommentId": null, "activate": null, "buildOutput": null },
            "template": [],
            "timeout": null,
            "installation": null,
            "runtime": null,
        }))
        .unwrap();

        assert_eq!(payload.project.sequence, "7");
        assert!(payload.resource.provider_statuses);
        assert!(!payload.deployment.activate);
        assert!(payload.runtime.is_none());
        assert!(!payload.template.unwrap().is_present());
    }

    #[test]
    fn a_site_s_build_command_is_wrapped_as_php_wraps_it() {
        let deployment = DeploymentPayload { build_commands: "npm run build".into(), ..Default::default() };
        let site = |framework: &str| ResourcePayload {
            collection: "sites".into(),
            framework: framework.into(),
            ..Default::default()
        };

        assert_eq!(
            build_command(&site("nextjs"), &deployment),
            "source /usr/local/server/helpers/next-js/env.sh && npm run build && bash /usr/local/server/helpers/next-js/bundle.sh"
        );
        assert_eq!(build_command(&site("vite"), &deployment), "npm run build");
        let function = ResourcePayload { collection: "functions".into(), ..site("nextjs") };
        assert_eq!(build_command(&function, &deployment), "npm run build");
    }

    /// `php -r 'echo hash("sha256", "a@2026-01-02T00:00:00.000+00:00\nb@2026-01-01T00:00:00.000+00:00");'`
    #[test]
    fn variables_override_the_project_s_and_fingerprint_only_secrets() {
        let variable = |id: &str, key: &str, value: &str, secret: bool, updated: &str| json!({ "$id": id, "key": key, "value": value, "secret": secret, "$updatedAt": updated });
        let DbValue::Array(resource) = DbValue::from_json(&json!({
            "$id": "f",
            "varsProject": [
                variable("b", "TOKEN", "project", true, "2026-01-01T00:00:00.000+00:00"),
                variable("c", "PLAIN", "plain", false, "2026-01-01T00:00:00.000+00:00"),
            ],
            "vars": [variable("a", "TOKEN", "own", true, "2026-01-02T00:00:00.000+00:00")],
        })) else {
            panic!("not an array")
        };
        let resource = Document::new(resource).unwrap();

        let variables = Variables::from_resource(&resource).unwrap();
        assert_eq!(variables.values["TOKEN"], "own");
        assert_eq!(variables.values["PLAIN"], "plain");
        assert_eq!(variables.fingerprint, "b54eb46e8768893d8672a6692b2db716234dbd896df2e27b09fc32b2d75a798e");
    }
}
