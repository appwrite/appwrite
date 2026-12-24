//! The frameworks and templates Functions offers, read once at boot from the files PHP reads.

pub mod frameworks;
pub mod templates;
mod versions;

use std::path::PathBuf;

use serde::de::{DeserializeOwned, Error as _};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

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
    function_templates: Vec<FunctionTemplate>,
}

impl Catalogs {
    /// `None` when a file is missing or invalid: PHP then serves the lists.
    pub(crate) async fn load(config: &Config, hooks: &dyn Hooks) -> Option<Self> {
        let versions = Versions::load(config).await?;
        let enabled = allow_list(&config.functions_runtimes);

        let Entries(mut function_frameworks) =
            read::<Entries<FunctionFramework>>(config.asset("app/config/function-frameworks.json")).await?;
        frameworks::expand(&mut function_frameworks, &versions, &enabled);

        let mut function_templates: Vec<FunctionTemplate> =
            read(config.asset("app/config/templates/function.json")).await?;
        function_templates.extend(hooks.function_templates());
        templates::expand(&mut function_templates, &versions, &enabled);

        Some(Self { versions, function_frameworks, function_templates })
    }
}

/// `Permission::getPermissions()`: the owners and developers of the project's team, of all its
/// projects or of this one.
pub(crate) fn permissions(team: &str, project: &str) -> Vec<String> {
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

/// The entries of a file keyed by ID, in file order.
#[derive(Deserialize)]
#[serde(bound = "T: DeserializeOwned")]
struct Entries<T>(#[serde(deserialize_with = "values")] Vec<T>);

/// The values of an object, in its order.
fn values<'de, D: Deserializer<'de>, T: DeserializeOwned>(deserializer: D) -> Result<Vec<T>, D::Error> {
    Map::<String, Value>::deserialize(deserializer)?
        .into_iter()
        .map(|(_, value)| serde_json::from_value(value).map_err(D::Error::custom))
        .collect()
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
