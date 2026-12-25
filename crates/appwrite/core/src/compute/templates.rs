//! `app/config/templates/function.json`.

use serde::{Deserialize, Serialize};
use utopia_database::Document;
use utopia_database::datetime::Timestamp;

use super::Catalogs;
use super::versions::Versions;
use crate::Result;
use crate::database::documents::strings;
use crate::platform::params::StaticList;

/// `Response\Model\TemplateFunction`.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FunctionTemplate {
    icon: String,
    id: String,
    name: String,
    /// Lists the best templates first.
    #[serde(skip_serializing)]
    score: i64,
    tagline: String,
    permissions: Vec<String>,
    events: Vec<String>,
    cron: String,
    timeout: i64,
    use_cases: Vec<String>,
    #[serde(rename(deserialize = "runtimes"), skip_serializing)]
    sources: Vec<Source>,
    #[serde(skip_deserializing)]
    runtimes: Vec<Runtime>,
    instructions: String,
    vcs_provider: String,
    provider_repository_id: String,
    provider_owner: String,
    provider_version: String,
    variables: Vec<Variable>,
    scopes: Vec<String>,
}

/// The versions one directory of a template's repository supports: a group without `exclude`, or `runtimes`.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    group: Option<String>,
    #[serde(default)]
    runtimes: Vec<String>,
    #[serde(default)]
    exclude: Vec<String>,
    commands: String,
    entrypoint: String,
    provider_root_directory: String,
}

/// `Response\Model\TemplateRuntime`.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Runtime {
    name: String,
    commands: String,
    entrypoint: String,
    provider_root_directory: String,
}

/// `Response\Model\TemplateVariable`.
#[derive(Clone, Deserialize, Serialize)]
struct Variable {
    name: String,
    description: String,
    #[serde(default)]
    value: String,
    #[serde(default)]
    secret: bool,
    placeholder: String,
    required: bool,
    r#type: String,
}

#[derive(Serialize)]
pub struct TemplateList {
    total: i64,
    templates: Vec<FunctionTemplate>,
}

/// The versions of a group that the templates' SDKs support.
fn supported(versions: &Versions, group: &str) -> Vec<String> {
    let mut runtimes = versions.group(if group == "NODE20" { "NODE" } else { group });
    runtimes.retain(|runtime| match group {
        // node-appwrite 29 needs Node 18.17 or newer.
        "NODE" => !matches!(runtime.as_str(), "node-14.5" | "node-16.0"),
        // node-appwrite 32 and mongodb 7 need Node 20 or newer.
        "NODE20" => !matches!(runtime.as_str(), "node-14.5" | "node-16.0" | "node-18.0" | "node-19.0"),
        // appwrite 23 needs Python 3.9 or newer.
        "PYTHON" => runtime != "python-3.8",
        _ => true,
    });
    runtimes
}

/// Each source replaced by its `enabled` versions, best templates first.
pub(super) fn expand(templates: &mut [FunctionTemplate], versions: &Versions, enabled: &[String]) {
    for template in templates.iter_mut() {
        template.runtimes = std::mem::take(&mut template.sources)
            .into_iter()
            .flat_map(|source| {
                let mut names = match &source.group {
                    Some(group) => supported(versions, group),
                    None => source.runtimes.clone(),
                };
                // Unlike the other lists, an empty allowlist enables nothing here, as in PHP.
                names.retain(|name| !source.exclude.contains(name) && enabled.contains(name));
                names.into_iter().map(move |name| Runtime {
                    name,
                    commands: source.commands.clone(),
                    entrypoint: source.entrypoint.clone(),
                    provider_root_directory: source.provider_root_directory.clone(),
                })
            })
            .collect();
    }
    templates.sort_by_key(|template| std::cmp::Reverse(template.score));
}

impl Catalogs {
    /// The templates a new function can start from, with the versions that aren't deprecated.
    pub async fn list_function_templates(&self, queries: StaticList, total: bool) -> Result<TemplateList> {
        let at = Timestamp::now();
        let mut templates = self.function_templates.clone();
        templates.retain_mut(|template| {
            template.runtimes.retain(|runtime| self.versions.selectable(&runtime.name, at));
            !template.runtimes.is_empty()
        });

        let (templates, total) = queries
            .page(templates, total, |template| {
                let runtimes: Vec<String> = template.runtimes.iter().map(|runtime| runtime.name.clone()).collect();
                Document::from_pairs([
                    ("$id", template.id.as_str().into()),
                    ("id", template.id.as_str().into()),
                    ("name", template.name.as_str().into()),
                    ("useCases", strings(&template.use_cases)),
                    ("runtimes", strings(&runtimes)),
                ])
            })
            .await?;
        Ok(TemplateList { total, templates })
    }

    /// A function template, even one without a version that can still be picked.
    pub fn function_template(&self, id: &str) -> Option<FunctionTemplate> {
        let at = Timestamp::now();
        let mut template = self.function_templates.iter().find(|template| template.id == id)?.clone();
        template.runtimes.retain(|runtime| self.versions.selectable(&runtime.name, at));
        Some(template)
    }
}
