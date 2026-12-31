//! The frameworks and templates Functions offers, read once at boot from the files PHP reads.

pub mod frameworks;
pub mod templates;
mod versions;

use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use utopia_database::datetime::Timestamp;

use crate::assets;
use crate::config::Config;
use crate::platform::Hooks;
use crate::unported::Reason;
use frameworks::FunctionFramework;
use templates::FunctionTemplate;
use versions::Versions;

/// A file of the catalogs is missing from this server.
#[derive(Clone, Copy)]
pub struct Unavailable;

impl Reason for Unavailable {
    fn name(self) -> &'static str {
        "compute-catalog-unavailable"
    }

    fn message(self) -> &'static str {
        "The frameworks and templates are unavailable."
    }
}

pub struct Catalogs {
    versions: Versions,
    function_frameworks: Vec<FunctionFramework>,
    framework_config: Vec<(String, FunctionFramework)>,
    pub(crate) events: Option<Map<String, Value>>,
    function_templates: Vec<FunctionTemplate>,
}

impl Catalogs {
    /// `RuntimeStages::latest()`: the latest enabled runtime that can be picked, else the latest
    /// enabled, else the latest version in the catalog.
    pub fn detected_runtime(&self, name: &str, enabled: &[String]) -> Option<String> {
        let versions = self.versions.group(&name.to_uppercase());
        let enabled = allow_list(enabled);
        let allowed = |id: &String| enabled.is_empty() || enabled.contains(id);
        let now = Timestamp::now();
        versions
            .iter()
            .rev()
            .find(|id| allowed(id) && self.versions.selectable(id, now))
            .or_else(|| versions.iter().rev().find(|id| allowed(id)))
            .or_else(|| versions.last())
            .cloned()
    }

    /// `None` when a file is missing or invalid: PHP then serves the lists.
    pub(crate) async fn load(config: &Config, hooks: &dyn Hooks) -> Option<Self> {
        let versions = Versions::load(config).await?;
        let enabled = allow_list(&config.functions_runtimes);

        let entries = read::<Map<String, Value>>(config.asset(assets::FUNCTION_FRAMEWORKS)).await?;
        let framework_config = entries
            .into_iter()
            .map(|(key, value)| serde_json::from_value(value).map(|framework| (key, framework)))
            .collect::<Result<Vec<(String, FunctionFramework)>, _>>()
            .inspect_err(|error| tracing::error!(%error, "invalid function framework"))
            .ok()?;
        let mut function_frameworks = framework_config.iter().map(|(_, item)| item.clone()).collect();
        frameworks::expand(&mut function_frameworks, &versions, &enabled);

        let mut function_templates: Vec<FunctionTemplate> = read(config.asset(assets::FUNCTION_TEMPLATES)).await?;
        function_templates.extend(hooks.function_templates());
        templates::expand(&mut function_templates, &versions, &enabled);

        // A missing file leaves function writes on PHP.
        let events = read(config.asset(assets::EVENTS)).await;
        Some(Self { versions, function_frameworks, framework_config, events, function_templates })
    }

    /// Function writes validate against the host catalog before checking the runtime stage.
    pub fn runtime_ids(&self) -> impl Iterator<Item = &str> {
        self.versions.ids()
    }

    /// PHP validates against the file keys even when a framework has no enabled versions on the list route.
    pub fn function_framework_keys(&self) -> impl Iterator<Item = &str> {
        self.framework_config.iter().map(|(key, _)| key.as_str())
    }
}

/// `Permission::getPermissions()`: the owners and developers of the project's team, of all its
/// projects or of this one.
pub fn permissions(team: &str, project: &str) -> Vec<String> {
    let mut permissions = Vec::new();
    for prefix in [String::new(), format!("project-{project}-")] {
        for action in ["read", "update", "delete"] {
            for role in ["owner", "developer"] {
                permissions.push(format!("{action}(\"team:{team}/{prefix}{role}\")"));
            }
        }
    }
    permissions
}

/// `Runtimes::allowList()`, of a list already split at its commas.
fn allow_list(names: &[String]) -> Vec<String> {
    names.iter().map(|name| name.trim()).filter(|name| !matches!(*name, "" | "0")).map(str::to_owned).collect()
}

async fn read<T: DeserializeOwned>(path: PathBuf) -> Option<T> {
    let bytes = utopia_async::fs::read(&path).await.ok()?;
    serde_json::from_slice(&bytes)
        .inspect_err(|error| tracing::error!(file = %path.display(), %error, "invalid compute catalog"))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::DefaultHooks;

    #[test]
    fn compute_permissions_are_the_owners_and_developers_by_default() {
        assert_eq!(
            DefaultHooks.compute_permissions("t1", "p1"),
            [
                r#"read("team:t1/owner")"#,
                r#"read("team:t1/developer")"#,
                r#"update("team:t1/owner")"#,
                r#"update("team:t1/developer")"#,
                r#"delete("team:t1/owner")"#,
                r#"delete("team:t1/developer")"#,
                r#"read("team:t1/project-p1-owner")"#,
                r#"read("team:t1/project-p1-developer")"#,
                r#"update("team:t1/project-p1-owner")"#,
                r#"update("team:t1/project-p1-developer")"#,
                r#"delete("team:t1/project-p1-owner")"#,
                r#"delete("team:t1/project-p1-developer")"#,
            ]
        );
    }
}
