//! `app/config/function-frameworks.json`.

use serde::{Deserialize, Serialize};
use utopia_database::Document;
use utopia_database::datetime::Timestamp;

use super::Catalogs;
use super::versions::Versions;
use crate::Result;
use crate::database::documents::strings;
use crate::platform::params::StaticList;

/// `Response\Model\FunctionFramework`.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FunctionFramework {
    key: String,
    name: String,
    /// The group of versions that run the framework, such as `NODE`.
    #[serde(rename(deserialize = "runtimes"), skip_serializing)]
    group: String,
    #[serde(skip_deserializing)]
    runtimes: Vec<String>,
    entrypoint: String,
    install_command: String,
}

#[derive(Serialize)]
pub struct FrameworkList {
    total: i64,
    frameworks: Vec<FunctionFramework>,
}

/// Each group replaced by its versions, limited to the `enabled` ones; a framework left with none is dropped.
pub(super) fn expand(frameworks: &mut Vec<FunctionFramework>, versions: &Versions, enabled: &[String]) {
    frameworks.retain_mut(|framework| {
        framework.runtimes = versions.group(&framework.group);
        framework.runtimes.retain(|runtime| enabled.is_empty() || enabled.contains(runtime));
        !framework.runtimes.is_empty()
    });
}

impl Catalogs {
    pub fn supports_framework(&self, name: &str, runtime: &str) -> bool {
        self.function_frameworks
            .iter()
            .any(|framework| framework.key == name && framework.runtimes.iter().any(|id| id == runtime))
    }

    /// Write validation uses the unfiltered runtime family, including versions hidden from lists.
    pub fn function_framework(&self, key: &str) -> Option<&FunctionFramework> {
        self.framework_config.iter().find(|(id, _)| id == key).map(|(_, item)| item)
    }

    pub fn framework_defaults<'a>(
        &self,
        framework: &'a FunctionFramework,
        runtime: &str,
    ) -> Result<(&'a str, &'a str)> {
        if !self.versions.group(&framework.group).iter().any(|id| id == runtime) {
            return Err(crate::Error::with_message(
                crate::ErrorType::FunctionRuntimeUnsupported,
                format!(r#"{} does not support runtime "{runtime}"."#, framework.name),
            ));
        }
        Ok((&framework.entrypoint, &framework.install_command))
    }

    /// The frameworks a new function can pick, with the versions that aren't deprecated.
    pub async fn list_function_frameworks(&self, queries: StaticList, total: bool) -> Result<FrameworkList> {
        let at = Timestamp::now();
        let mut frameworks = self.function_frameworks.clone();
        frameworks.retain_mut(|framework| {
            framework.runtimes.retain(|runtime| self.versions.selectable(runtime, at));
            !framework.runtimes.is_empty()
        });

        let (frameworks, total) = queries
            .page(frameworks, total, |framework| {
                Document::from_pairs([
                    ("$id", framework.key.as_str().into()),
                    ("key", framework.key.as_str().into()),
                    ("name", framework.name.as_str().into()),
                    ("runtimes", strings(&framework.runtimes)),
                ])
            })
            .await?;
        Ok(FrameworkList { total, frameworks })
    }
}
