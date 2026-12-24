//! What a project can switch on and off: auth methods, services and protocols, from `app/config`.
use crate::config::Config;
use crate::platform::Hooks;
use indexmap::IndexMap;
use serde::Deserialize;

/// One entry, `key` naming it in the project's stored map.
#[derive(Clone, Debug)]
pub struct Switch {
    pub id: String,
    pub key: String,
    /// What a project without a stored value has.
    pub enabled: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Switches {
    pub auth_methods: Vec<Switch>,
    pub services: Vec<Switch>,
    pub protocols: Vec<Switch>,
}

#[derive(Deserialize)]
struct Entry {
    key: String,
    enabled: Option<bool>,
    optional: Option<bool>,
}

impl Switches {
    pub(crate) async fn load(config: &Config, hooks: &dyn Hooks) -> Self {
        let mut switches = Self {
            auth_methods: load(config, "app/config/auth-methods.json").await,
            services: load(config, "app/config/services.json").await,
            protocols: load(config, "app/config/protocols.json").await,
        };
        hooks.switches(&mut switches);

        switches
    }
}

/// Empty without a readable file. An entry that says it is not optional cannot be switched.
async fn load(config: &Config, file: &str) -> Vec<Switch> {
    let Ok(bytes) = utopia_async::fs::read(&config.asset(file)).await else { return Vec::new() };
    let entries: IndexMap<String, Entry> = serde_json::from_slice(&bytes).unwrap_or_default();

    entries
        .into_iter()
        .filter(|(_, entry)| entry.optional != Some(false))
        .map(|(id, entry)| Switch { id, key: entry.key, enabled: entry.enabled.unwrap_or(true) })
        .collect()
}
