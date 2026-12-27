//! The runtime versions a new function can pick.

use std::collections::HashMap;

use appwrite_runtimes::Runtime;
use serde_json::{Map, Value};
use utopia_database::datetime::Timestamp;
use utopia_system::System;

use crate::config::Config;

/// The schedule fields that end a version's support, in the order they take effect.
const STAGES: [&str; 4] = ["deprecatedAt", "frozenAt", "migratedAt", "removedAt"];

pub(super) struct Versions {
    /// The versions this machine runs, oldest first, with the runtime each belongs to.
    all: Vec<(String, &'static str)>,
    /// When a version stops being offered. Empty unless `_APP_COMPUTE_RUNTIME_STAGES` is `enabled`.
    ends: HashMap<String, Timestamp>,
}

impl Versions {
    /// `None` when the schedule can't be read; [`crate::runtimes::Stages`] has checked its content.
    pub(super) async fn load(config: &Config) -> Option<Self> {
        let all = Runtime::all(System::new().arch_enum().ok()).map(|runtime| (runtime.id(), runtime.key)).collect();
        let mut ends = HashMap::new();
        if config.runtime_stages == "enabled" {
            let mut schedule: Map<String, Value> = super::read(config.asset(crate::assets::RUNTIME_STAGES)).await?;
            if let Ok(Value::Object(overrides)) = serde_json::from_str(&config.runtime_stages_overrides) {
                schedule.extend(overrides);
            }
            for (version, dates) in schedule {
                let end = STAGES.iter().find_map(|stage| dates.get(stage)?.as_str());
                if let Some(end) = end.and_then(Timestamp::parse) {
                    ends.insert(version, end);
                }
            }
        }
        Some(Self { all, ends })
    }

    pub(super) fn ids(&self) -> impl Iterator<Item = &str> {
        self.all.iter().map(|(id, _)| id.as_str())
    }

    /// `RuntimeStages::selectable()`: whether `version` is still offered.
    pub(super) fn selectable(&self, version: &str, at: Timestamp) -> bool {
        self.ends.get(version).is_none_or(|end| *end > at)
    }

    /// The versions of a runtime by its name in capitals, such as `NODE` (`app/config/template-runtimes.php`).
    pub(super) fn group(&self, name: &str) -> Vec<String> {
        self.all.iter().filter(|(_, runtime)| runtime.to_uppercase() == name).map(|(id, _)| id.clone()).collect()
    }
}
