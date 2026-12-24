//! The catalogs of Sites: the frameworks a site builds with (`app/config/frameworks.php`) and the
//! templates it starts from (`app/config/templates/site.php`).

use std::collections::HashMap;
use std::path::Path;

use appwrite_runtimes::Runtime;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use utopia_database::Document;
use utopia_database::datetime::Timestamp;

use crate::config::Config;
use crate::platform::params::StaticList;
use crate::runtimes::{self, Stages};
use crate::{Error, ErrorType, Result};

/// How a framework renders a site, as `Response\Model\FrameworkAdapter` shows it.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Adapter {
    pub key: String,
    install_command: String,
    build_command: String,
    output_directory: String,
    #[serde(default)]
    fallback_file: Option<String>,
}

/// A framework, as `Response\Model\Framework` shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Framework {
    pub key: String,
    name: String,
    build_runtime: String,
    runtimes: Vec<String>,
    pub adapters: Vec<Adapter>,
}

/// An entry of `app/config/frameworks.json`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FrameworkEntry {
    key: String,
    name: String,
    #[serde(default)]
    build_runtime: String,
    #[serde(default)]
    runtimes: Vec<String>,
    #[serde(default)]
    adapters: serde_json::Map<String, serde_json::Value>,
}

/// A framework of a template, as `Response\Model\TemplateFramework` shows it.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct TemplateFramework {
    key: String,
    name: String,
    #[serde(default)]
    install_command: String,
    #[serde(default)]
    build_command: String,
    #[serde(default)]
    output_directory: String,
    #[serde(default)]
    provider_root_directory: String,
    build_runtime: String,
    #[serde(default)]
    adapter: String,
    #[serde(default)]
    fallback_file: Option<String>,
}

/// A variable of a template, as `Response\Model\TemplateVariable` shows it.
#[derive(Debug, Clone, Deserialize, Serialize)]
struct TemplateVariable {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    value: String,
    #[serde(default)]
    secret: bool,
    #[serde(default)]
    placeholder: String,
    #[serde(default)]
    required: bool,
    #[serde(default, rename = "type")]
    kind: String,
}

/// A template, as `Response\Model\TemplateSite` shows it.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Template {
    key: String,
    name: String,
    #[serde(default)]
    tagline: String,
    #[serde(default)]
    demo_url: Option<String>,
    #[serde(default)]
    screenshot_dark: String,
    #[serde(default)]
    screenshot_light: String,
    use_cases: Vec<String>,
    frameworks: Vec<TemplateFramework>,
    #[serde(default)]
    vcs_provider: String,
    #[serde(default)]
    provider_repository_id: String,
    #[serde(default)]
    provider_owner: String,
    #[serde(default)]
    provider_version: String,
    #[serde(default)]
    variables: Vec<TemplateVariable>,
    #[serde(default)]
    scopes: Vec<String>,
    #[serde(skip_serializing)]
    score: i64,
}

#[derive(Serialize)]
pub struct FrameworkList {
    total: i64,
    frameworks: Vec<Framework>,
}

#[derive(Serialize)]
pub struct TemplateList {
    total: i64,
    templates: Vec<Template>,
}

/// The ID of a row a query selects: the rest of the entry isn't queryable.
struct Id(String);

impl From<&Document> for Id {
    fn from(row: &Document) -> Self {
        Self(row.id().to_owned())
    }
}

/// `None` when the image does not have the file, or it is not the catalog this reads.
async fn load<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let bytes = utopia_async::fs::read(path).await.ok()?;
    serde_json::from_slice(&bytes).inspect_err(|error| tracing::warn!(%error, "an invalid catalog: {path:?}")).ok()
}

/// The frameworks, with a runtime's name (`NODE`) replaced by its versions
/// (`app/config/template-runtimes.php`).
pub(crate) async fn load_frameworks(config: &Config) -> Option<Vec<Framework>> {
    let entries: serde_json::Map<String, serde_json::Value> = load(&config.asset("app/config/frameworks.json")).await?;
    let catalog: Vec<Runtime> = runtimes::catalog().collect();
    entries
        .into_iter()
        .map(|(_, entry)| {
            let entry: FrameworkEntry = serde_json::from_value(entry).ok()?;
            let runtimes = entry
                .runtimes
                .into_iter()
                .flat_map(|name| {
                    let versions: Vec<String> =
                        catalog.iter().filter(|runtime| runtime.key.to_uppercase() == name).map(Runtime::id).collect();
                    if versions.is_empty() { vec![name] } else { versions }
                })
                .collect();
            let adapters = entry
                .adapters
                .into_iter()
                .map(|(_, adapter)| serde_json::from_value(adapter))
                .collect::<std::result::Result<_, _>>()
                .ok()?;
            Some(Framework { key: entry.key, name: entry.name, build_runtime: entry.build_runtime, runtimes, adapters })
        })
        .collect()
}

/// The templates, their screenshots on the console's host.
pub(crate) async fn load_templates(config: &Config) -> Option<Vec<Template>> {
    let mut templates: Vec<Template> = load(&config.asset("app/config/templates/site.json")).await?;
    let host = config.platform.get("consoleHostname").and_then(serde_json::Value::as_str).unwrap_or_default();
    for template in &mut templates {
        for screenshot in [&mut template.screenshot_dark, &mut template.screenshot_light] {
            if screenshot.starts_with('/') {
                *screenshot = format!("{}://{host}{screenshot}", config.link_scheme);
            }
        }
    }
    Some(templates)
}

/// `Runtimes::allowList()`.
fn allow_list(enabled: &[String]) -> Vec<String> {
    enabled.iter().map(|id| id.trim()).filter(|id| !id.is_empty() && *id != "0").map(str::to_owned).collect()
}

/// Why a site may not start building with `runtime`: this server does not enable it, or it is past
/// its end of life.
pub fn check_runtime(runtime: &str, enabled: &[String], stages: &Stages) -> Result<()> {
    let enabled = allow_list(enabled);
    if !enabled.is_empty() && !runtime.is_empty() && !enabled.iter().any(|id| id == runtime) {
        return Err(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            format!("Runtime \"{runtime}\" is not supported"),
        ));
    }
    match stages.deprecation(runtime, Timestamp::now(), "sites") {
        Some(reason) => Err(Error::with_message(ErrorType::FunctionRuntimeDeprecated, reason)),
        None => Ok(()),
    }
}

impl Framework {
    /// The framework with the versions a new site may pick, or `None` when it may pick none.
    fn selectable(&self, enabled: &[String], stages: &Stages, at: Timestamp) -> Option<Self> {
        if self.runtimes.is_empty() {
            return Some(self.clone());
        }
        let runtimes: Vec<String> = self
            .runtimes
            .iter()
            .filter(|id| (enabled.is_empty() || enabled.contains(id)) && stages.selectable(id, at))
            .cloned()
            .collect();
        let first = runtimes.first()?;
        let build_runtime = runtimes::resolve(&self.build_runtime, &runtimes)
            .or_else(|| {
                let runtime = runtimes::catalog().find(|runtime| runtime.id() == *first)?;
                runtimes::latest(runtime.key, &runtimes)
            })
            .unwrap_or_else(|| first.clone());
        Some(Self { build_runtime, runtimes, ..self.clone() })
    }

    /// The queryable attributes ([`crate::database::collections::SITE_FRAMEWORKS`]).
    fn document(&self) -> utopia_database::Result<Document> {
        Document::from_pairs([
            ("$id", self.key.as_str().into()),
            ("key", self.key.as_str().into()),
            ("name", self.name.as_str().into()),
            ("buildRuntime", self.build_runtime.as_str().into()),
            ("runtimes", crate::database::documents::strings(&self.runtimes)),
        ])
    }
}

impl Template {
    /// The template with each framework's build runtime moved off a version that a new site may not
    /// pick.
    fn selectable(&self, enabled: &[String], stages: &Stages, at: Timestamp) -> Self {
        let mut template = self.clone();
        for framework in &mut template.frameworks {
            let default = runtimes::resolve(&framework.build_runtime, enabled);
            let default = default.as_deref().unwrap_or(&framework.build_runtime);
            framework.build_runtime = stages.pick(default, enabled, at);
        }
        template
    }

    /// The queryable attributes ([`crate::database::collections::SITE_TEMPLATES`]).
    fn document(&self) -> utopia_database::Result<Document> {
        let frameworks: Vec<String> = self.frameworks.iter().map(|framework| framework.key.clone()).collect();
        Document::from_pairs([
            ("$id", self.key.as_str().into()),
            ("key", self.key.as_str().into()),
            ("name", self.name.as_str().into()),
            ("useCases", crate::database::documents::strings(&self.use_cases)),
            ("frameworks", crate::database::documents::strings(&frameworks)),
        ])
    }
}

/// The entries `queries` selects, in their order.
async fn page<T>(
    items: Vec<T>,
    key: fn(&T) -> &str,
    document: fn(&T) -> utopia_database::Result<Document>,
    queries: StaticList,
    total: bool,
) -> Result<(Vec<T>, i64)> {
    if queries.is_unfiltered() {
        let count = if total { items.len() as i64 } else { 0 };
        return Ok((items, count));
    }
    let rows = items.iter().map(document).collect::<utopia_database::Result<_>>()?;
    let (ids, total) = queries.find_page::<Id>(rows, total).await?;
    let mut items: HashMap<String, T> = items.into_iter().map(|item| (key(&item).to_owned(), item)).collect();
    let items = ids
        .into_iter()
        .map(|id| items.remove(&id.0).ok_or_else(|| Error::new(ErrorType::GeneralServerError)))
        .collect::<Result<_>>()?;
    Ok((items, total))
}

/// The frameworks a new site may pick on this server.
pub async fn list_frameworks(
    catalog: &[Framework],
    enabled: &[String],
    stages: &Stages,
    queries: StaticList,
    total: bool,
) -> Result<FrameworkList> {
    let (enabled, at) = (allow_list(enabled), Timestamp::now());
    let items = catalog.iter().filter_map(|framework| framework.selectable(&enabled, stages, at)).collect();
    let (frameworks, total) =
        page(items, |framework: &Framework| &framework.key, Framework::document, queries, total).await?;
    Ok(FrameworkList { total, frameworks })
}

/// The templates, best first.
pub async fn list_templates(
    catalog: &[Template],
    enabled: &[String],
    stages: &Stages,
    queries: StaticList,
    total: bool,
) -> Result<TemplateList> {
    let (enabled, at) = (allow_list(enabled), Timestamp::now());
    let mut items: Vec<Template> = catalog.iter().map(|template| template.selectable(&enabled, stages, at)).collect();
    items.sort_by_key(|template| std::cmp::Reverse(template.score));
    let (templates, total) =
        page(items, |template: &Template| &template.key, Template::document, queries, total).await?;
    Ok(TemplateList { total, templates })
}

pub fn template(catalog: &[Template], enabled: &[String], stages: &Stages, key: &str) -> Result<Template> {
    let template = catalog
        .iter()
        .find(|template| template.key == key)
        .ok_or_else(|| Error::new(ErrorType::SiteTemplateNotFound))?;
    Ok(template.selectable(&allow_list(enabled), stages, Timestamp::now()))
}
