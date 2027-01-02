//! The SDKs of a release, from `app/config/sdks.json`.
//!
//! A product that adds SDKs or releases them from elsewhere passes an overlay:
//! the same platforms, but with `sdks` as an object by key. What an SDK has in
//! the overlay replaces what it has in the configuration, and `exclude` adds to
//! it. Without a `changelog`, `docs/sdks/<key>/CHANGELOG.md` of the product is
//! used if it exists. Paths are relative to the directory of the overlay.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use indexmap::IndexMap;
use sdk_generator::Exclusions;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::{Error, Result, file, options::Options};

/// The platforms in the order that messages list them, before those of an overlay.
const PLATFORMS: [&str; 3] = ["client", "server", "console"];

/// The platform of the SDKs that hold no API.
pub const STATIC: &str = "static";

/// The platforms by key.
pub struct Config(pub IndexMap<String, Platform>);

#[derive(Debug, Deserialize)]
pub struct Platform {
    pub key: String,
    pub name: String,
    pub sdks: Vec<Sdk>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sdk {
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    pub enabled: bool,
    #[serde(default)]
    pub url: String,
    pub family: String,
    /// `static` when the SDK holds no API.
    pub spec: Option<String>,
    pub namespace: Option<String>,
    pub description: Option<String>,
    pub short_description: Option<String>,
    /// The path of the changelog, empty when there is none.
    #[serde(default)]
    pub changelog: String,
    /// The path of the introduction, empty when there is none.
    pub getting_started: Option<String>,
    #[serde(default)]
    pub git_url: String,
    #[serde(default)]
    pub git_user_name: String,
    #[serde(default)]
    pub git_repo_name: String,
    /// The branch that a release is pushed to.
    #[serde(default)]
    pub git_branch: String,
    /// The branch that the pull request targets.
    #[serde(default = "default_branch")]
    pub repo_branch: String,
    /// The directories of the examples by title, when there are several.
    pub doc_directories: Option<IndexMap<String, String>>,
    pub composer_vendor: Option<String>,
    pub composer_package: Option<String>,
    pub pip_package: Option<String>,
    #[serde(default)]
    pub exclude: Exclusions,
}

fn default_branch() -> String {
    "main".to_owned()
}

impl Sdk {
    pub fn repository(&self) -> String {
        format!("{}/{}", self.git_user_name, self.git_repo_name)
    }

    pub fn read_changelog(&self) -> Result<String> {
        if self.changelog.is_empty() { Ok("# Change Log".to_owned()) } else { file::read(Path::new(&self.changelog)) }
    }
}

impl Config {
    pub fn load(root: &Path, options: &Options) -> Result<Self> {
        let directory = root.join("app/config");
        let mut platforms: Map<String, Value> = file::read_json(&directory.join("sdks.json"))?;
        for sdk in platforms.values_mut().filter_map(|platform| platform["sdks"].as_array_mut()).flatten() {
            resolve(sdk, &directory, "");
        }

        if let Some(path) = options.get("overlay") {
            let path = file::canonical(Path::new(path))?;
            let directory = path.parent().unwrap_or(Path::new("/"));
            for (key, platform) in file::read_json::<Map<String, Value>>(&path)? {
                let base = platforms.entry(key).or_insert_with(|| Value::Object(Map::new()));
                overlay(base, platform, directory);
            }
        }

        // A preview publishes nothing and shows everything that a pull request adds to the API.
        if env::var("_APP_SDK_PREVIEW").is_ok_and(|preview| preview == "enabled") {
            for sdk in platforms.values_mut().filter_map(|platform| platform["sdks"].as_array_mut()).flatten() {
                if let Some(sdk) = sdk.as_object_mut() {
                    sdk.shift_remove("exclude");
                }
            }
        }

        let platforms = Value::Object(platforms);
        let platforms = serde_json::from_value(platforms)
            .map_err(|source| Error::Json { path: directory.join("sdks.json"), source })?;
        Ok(Self(platforms))
    }

    /// The platforms that have an API.
    pub fn platforms(&self) -> Vec<&str> {
        let added = self.0.keys().map(String::as_str).filter(|key| *key != STATIC && !PLATFORMS.contains(key));
        PLATFORMS.into_iter().chain(added).collect()
    }

    /// The keys of every SDK, each once.
    pub fn sdks(&self) -> Vec<&str> {
        let mut keys: Vec<&str> = Vec::new();
        for sdk in self.0.values().flat_map(|platform| &platform.sdks) {
            if !keys.contains(&sdk.key.as_str()) {
                keys.push(&sdk.key);
            }
        }
        keys
    }
}

fn overlay(platform: &mut Value, overlay: Value, directory: &Path) {
    let Value::Object(mut overlay) = overlay else { return };
    let mut changes = match overlay.shift_remove("sdks") {
        Some(Value::Object(changes)) => changes,
        _ => Map::new(),
    };
    let mut sdks = match platform["sdks"].take() {
        Value::Array(sdks) => sdks,
        _ => Vec::new(),
    };

    for sdk in sdks.iter_mut().filter_map(Value::as_object_mut) {
        let key = sdk["key"].as_str().unwrap_or_default().to_owned();
        let Value::Object(mut change) = changes.shift_remove(&key).unwrap_or_else(|| Value::Object(Map::new())) else {
            continue;
        };
        let exclude = merge(sdk.get("exclude"), change.get("exclude"));
        if !exclude.is_empty() {
            change.insert("exclude".to_owned(), Value::Object(exclude));
        }
        let default = format!("/../../docs/sdks/{key}/CHANGELOG.md");
        let changelog = absolute(directory, change.get("changelog").and_then(Value::as_str).unwrap_or(&default));
        if changelog.is_empty() {
            change.shift_remove("changelog");
        } else {
            change.insert("changelog".to_owned(), changelog.into());
        }
        sdk.extend(change);
    }
    for (key, sdk) in changes {
        let mut added = Map::new();
        added.insert("key".to_owned(), key.into());
        if let Value::Object(sdk) = sdk {
            added.extend(sdk);
        }
        sdks.push(Value::Object(added));
    }
    for sdk in &mut sdks {
        resolve(sdk, directory, "/../");
    }

    overlay.insert("sdks".to_owned(), Value::Array(sdks));
    if let Some(platform) = platform.as_object_mut() {
        platform.extend(overlay);
    }
}

/// The exclusions of both, the base first.
fn merge(base: Option<&Value>, added: Option<&Value>) -> Map<String, Value> {
    let mut merged = base.and_then(Value::as_object).cloned().unwrap_or_default();
    for (kind, exclusions) in added.and_then(Value::as_object).into_iter().flatten() {
        match (merged.get_mut(kind).and_then(Value::as_array_mut), exclusions) {
            (Some(list), Value::Array(exclusions)) => list.extend(exclusions.iter().cloned()),
            _ => {
                merged.insert(kind.clone(), exclusions.clone());
            }
        }
    }
    merged
}

/// Makes the paths of an SDK that start with `prefix` absolute.
fn resolve(sdk: &mut Value, directory: &Path, prefix: &str) {
    for name in ["changelog", "gettingStarted"] {
        if let Some(path) = sdk.get(name).and_then(Value::as_str).filter(|path| path.starts_with(prefix)) {
            sdk[name] = absolute(directory, path).into();
        }
    }
}

/// A path of the configuration, or nothing when it does not exist.
fn absolute(directory: &Path, path: &str) -> String {
    let path = format!("{}{path}", directory.display());
    fs::canonicalize(path).map_or_else(|_| String::new(), |path| path.display().to_string())
}

/// The directory with `app/` and `docs/`.
pub fn root(options: &Options) -> Result<PathBuf> {
    file::canonical(Path::new(options.get("root").unwrap_or(".")))
}
