//! The runtime lists of Functions and Sites, with each version's place in its lifecycle
//! (`Compute\Base::listRuntimes()` and `Appwrite\Functions\RuntimeStages`).

use std::collections::HashMap;
use std::path::Path;

use appwrite_runtimes::Runtime;
use serde::Serialize;
use serde_json::{Map, Value};
use utopia_database::Document;
use utopia_database::datetime::Timestamp;
use utopia_system::System;

use crate::platform::BootError;
use crate::platform::params::StaticList;
use crate::{Error, ErrorType, Result};

/// Replaces `functions_runtimes` and `sites_runtimes` with the lists in `_APP_COMPUTE_RUNTIMES_FILE` when it is set,
/// as PHP's `Runtimes::enabled()` does. An empty list enables every runtime, so a file that can't be read or lists
/// nothing for one stops the server from starting.
pub async fn fill_enabled(config: &mut crate::config::Config) -> std::result::Result<(), BootError> {
    if config.runtimes_file.is_empty() {
        return Ok(());
    }
    let file = Path::new(&config.runtimes_file);
    let set = |ids: &[String]| ids.iter().any(|id| !matches!(id.trim(), "" | "0"));
    if set(&config.functions_runtimes) || set(&config.sites_runtimes) {
        tracing::warn!(
            file = %file.display(),
            "_APP_COMPUTE_RUNTIMES_FILE is set, so _APP_FUNCTIONS_RUNTIMES and _APP_SITES_RUNTIMES are ignored"
        );
    }
    let contents = utopia_async::fs::read_to_string(file)
        .await
        .map_err(|_| format!("The enabled runtimes file {} can't be read.", file.display()))?;
    let lists: Value =
        serde_json::from_str(&contents).map_err(|error| format!("{} is not valid JSON: {error}", file.display()))?;
    for (kind, ids) in [("functions", &mut config.functions_runtimes), ("sites", &mut config.sites_runtimes)] {
        *ids = enabled_in(&lists, kind).map_err(|reason| format!("{} {reason}", file.display()))?;
    }
    Ok(())
}

/// The ids `{"<kind>": {"node": ["22", "24"]}}` lists for `kind`: `node-22`, `node-24`.
fn enabled_in(lists: &Value, kind: &str) -> std::result::Result<Vec<String>, String> {
    let runtimes = lists
        .get(kind)
        .and_then(Value::as_object)
        .filter(|runtimes| !runtimes.is_empty())
        .ok_or_else(|| format!(r#"must map "{kind}" to each runtime's enabled versions."#))?;
    let mut ids = Vec::new();
    for (runtime, versions) in runtimes {
        let versions = versions
            .as_array()
            .filter(|versions| !versions.is_empty())
            .ok_or_else(|| format!(r#"lists no versions for {kind} runtime "{runtime}"."#))?;
        for version in versions {
            let version = version
                .as_str()
                .filter(|version| !version.is_empty())
                .ok_or_else(|| format!(r#"lists an invalid version for {kind} runtime "{runtime}"."#))?;
            ids.push(format!("{runtime}-{version}"));
        }
    }
    Ok(ids)
}

/// Each stage after `supported`, in order, with the schedule field that starts it.
const STAGES: [(&str, &str); 4] =
    [("deprecated", "deprecatedAt"), ("frozen", "frozenAt"), ("migrated", "migratedAt"), ("removed", "removedAt")];

/// The lifecycle of one runtime version: when it enters each of [`STAGES`], and what replaces it.
#[derive(Debug, Clone, Default)]
struct Lifecycle {
    dates: [Option<Timestamp>; STAGES.len()],
    replacement: Option<String>,
}

impl Lifecycle {
    fn parse(source: &str, runtime: &str, entry: &Value) -> std::result::Result<Self, BootError> {
        let empty = Map::new();
        let entry = match entry {
            Value::Object(entry) => entry,
            // PHP reads `[]` and `{}` as the same empty array.
            Value::Array(items) if items.is_empty() => &empty,
            _ => return Err(format!("{source}[{runtime}] must be an object.").into()),
        };

        let unknown: Vec<&str> = entry
            .keys()
            .map(String::as_str)
            .filter(|key| *key != "replacement" && STAGES.iter().all(|(_, field)| field != key))
            .collect();
        if !unknown.is_empty() {
            return Err(format!("{source}[{runtime}] has unknown fields: {}.", unknown.join(", ")).into());
        }

        let mut lifecycle = Self::default();
        let mut previous = None;
        for ((_, field), date) in STAGES.iter().zip(&mut lifecycle.dates) {
            let Some(value) = entry.get(*field).filter(|value| !value.is_null()) else { continue };
            let at = value
                .as_str()
                // PHP moves an impossible day into the next month, so the date must read back the same.
                .and_then(|text| {
                    Timestamp::parse(text).filter(|at| at.format().strip_suffix(" 00:00:00.000") == Some(text))
                })
                .ok_or_else(|| format!("{source}[{runtime}].{field} must be a date such as 2027-02-01."))?;
            if previous.is_some_and(|previous| at < previous) {
                return Err(format!("{source}[{runtime}].{field} is earlier than the stage before it.").into());
            }
            previous = Some(at);
            *date = Some(at);
        }

        lifecycle.replacement = match entry.get("replacement") {
            None | Some(Value::Null) => None,
            Some(Value::String(name)) if !name.is_empty() && name != runtime => Some(name.clone()),
            Some(_) => return Err(format!("{source}[{runtime}].replacement must name another runtime version.").into()),
        };

        Ok(lifecycle)
    }

    fn stage(&self, at: Timestamp) -> &'static str {
        STAGES
            .iter()
            .zip(&self.dates)
            .rev()
            .find(|(_, date)| date.is_some_and(|date| date <= at))
            .map_or("supported", |((stage, _), _)| stage)
    }
}

/// The schedule `_APP_COMPUTE_RUNTIME_STAGES` selects: none when `disabled`, otherwise
/// `app/config/runtime-stages.json` with the versions of `_APP_COMPUTE_RUNTIME_STAGES_OVERRIDES`
/// in place of the file's. `announce` and `enabled` list the same stages; only `enabled` refuses
/// anything, which PHP does.
#[derive(Debug, Default)]
pub struct Stages(HashMap<String, Lifecycle>);

impl Stages {
    /// Called only in enabled mode, for new functions and changes of runtime.
    pub fn check_function_runtime(&self, runtime: &str, at: Timestamp) -> Result<()> {
        let Some(lifecycle) = self.0.get(runtime) else {
            return Ok(());
        };
        let stage = lifecycle.stage(at);
        if stage == "supported" {
            return Ok(());
        }
        let since = STAGES
            .iter()
            .position(|(name, _)| *name == stage)
            .and_then(|i| lifecycle.dates[i])
            .and_then(|date| time::OffsetDateTime::from_unix_timestamp(date.unix()).ok())
            .map(|date| format!(" since {} {}, {}", date.month(), date.day(), date.year()))
            .unwrap_or_default();
        let example = lifecycle.replacement.as_ref().map(|name| format!(r#", such as "{name}""#)).unwrap_or_default();
        Err(Error::with_message(
            ErrorType::FunctionRuntimeDeprecated,
            format!(
                r#"Runtime "{runtime}" is {stage}{since} because it has reached its end of life. Pick a supported version instead{example}. See https://appwrite.io/docs/products/functions/runtimes/lifecycle"#
            ),
        ))
    }

    /// Fails on an unknown mode, a missing file or an invalid schedule, so that a bad configuration
    /// stops the server from starting, as it stops PHP.
    pub async fn load(mode: &str, file: &Path, overrides: &str) -> std::result::Result<Self, BootError> {
        match mode {
            "" | "disabled" => return Ok(Self::default()),
            "announce" | "enabled" => {}
            _ => {
                return Err(format!(
                    "_APP_COMPUTE_RUNTIME_STAGES must be enabled, announce or disabled, not \"{mode}\"."
                )
                .into());
            }
        }

        let contents = utopia_async::fs::read_to_string(file).await.map_err(|_| {
            format!("_APP_COMPUTE_RUNTIME_STAGES is {mode}, but the schedule {} can't be read.", file.display())
        })?;

        let mut schedule = Self::parse("runtime-stages.json", &contents)?;
        schedule.0.extend(Self::parse("_APP_COMPUTE_RUNTIME_STAGES_OVERRIDES", overrides)?.0);
        Ok(schedule)
    }

    fn parse(source: &str, json: &str) -> std::result::Result<Self, BootError> {
        if json.trim().is_empty() {
            return Ok(Self::default());
        }

        let entries =
            match serde_json::from_str(json).map_err(|error| format!("{source} is not valid JSON: {error}"))? {
                Value::Object(entries) => entries,
                Value::Array(items) if items.is_empty() => Map::new(),
                _ => return Err(format!("{source} must be an object keyed by runtime version.").into()),
            };

        entries
            .iter()
            .map(|(runtime, entry)| Ok((runtime.clone(), Lifecycle::parse(source, runtime, entry)?)))
            .collect::<std::result::Result<_, _>>()
            .map(Self)
    }
}

/// A runtime version, as `Response\Model\Runtime` shows it.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    #[serde(rename = "$id")]
    id: String,
    key: &'static str,
    name: &'static str,
    version: &'static str,
    base: &'static str,
    image: String,
    logo: String,
    supports: Vec<&'static str>,
    stage: &'static str,
    deprecated_at: Option<String>,
    frozen_at: Option<String>,
    migrated_at: Option<String>,
    removed_at: Option<String>,
    replacement: Option<String>,
}

impl Item {
    fn new(runtime: Runtime, stages: &Stages, at: Timestamp) -> Self {
        let id = runtime.id();
        let lifecycle = stages.0.get(&id).cloned().unwrap_or_default();
        let stage = lifecycle.stage(at);
        let Lifecycle { dates, replacement } = lifecycle;
        let [deprecated_at, frozen_at, migrated_at, removed_at] = dates.map(|date| date.map(|date| date.format_tz()));

        Self {
            id,
            key: runtime.key,
            name: runtime.name,
            version: runtime.version,
            base: runtime.base,
            image: runtime.image(),
            logo: format!("{}.png", runtime.key),
            supports: runtime.supports.iter().map(|arch| arch.name()).collect(),
            stage,
            deprecated_at,
            frozen_at,
            migrated_at,
            removed_at,
            replacement,
        }
    }

    /// The queryable attributes ([`crate::database::collections::RUNTIMES`]).
    fn document(&self) -> utopia_database::Result<Document> {
        Document::from_pairs([
            ("$id", self.id.as_str().into()),
            ("key", self.key.into()),
            ("name", self.name.into()),
            ("version", self.version.into()),
            ("base", self.base.into()),
            ("image", self.image.as_str().into()),
            ("logo", self.logo.as_str().into()),
            (
                "supports",
                self.supports
                    .iter()
                    .copied()
                    .map(utopia_database::Value::from)
                    .collect::<utopia_database::Array>()
                    .into(),
            ),
            ("stage", self.stage.into()),
        ])
    }
}

#[derive(Serialize)]
pub struct RuntimeList {
    total: i64,
    runtimes: Vec<Item>,
}

struct Id(String);

impl From<&Document> for Id {
    fn from(row: &Document) -> Self {
        Self(row.id().to_owned())
    }
}

/// The runtimes `enabled` names, or all of this machine's when it names none.
pub async fn list(enabled: &[String], stages: &Stages, queries: StaticList, total: bool) -> Result<RuntimeList> {
    let at = Timestamp::now();
    let enabled: Vec<&str> = enabled.iter().map(|id| id.trim()).filter(|id| !id.is_empty()).collect();
    let items: Vec<Item> = Runtime::all(System::new().arch_enum().ok())
        .map(|runtime| Item::new(runtime, stages, at))
        .filter(|item| enabled.is_empty() || enabled.contains(&item.id.as_str()))
        .collect();

    if queries.is_unfiltered() {
        return Ok(RuntimeList { total: if total { items.len() as i64 } else { 0 }, runtimes: items });
    }

    // The lifecycle dates aren't queryable, so the page brings back only IDs.
    let rows = items.iter().map(Item::document).collect::<utopia_database::Result<_>>()?;
    let mut items: HashMap<String, Item> = items.into_iter().map(|item| (item.id.clone(), item)).collect();
    let (page, total) = queries.find_page::<Id>(rows, total).await?;
    let runtimes = page
        .into_iter()
        .map(|id| items.remove(&id.0).ok_or_else(|| Error::new(ErrorType::GeneralServerError)))
        .collect::<Result<_>>()?;
    Ok(RuntimeList { total, runtimes })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_runtimes_file_lists_each_version_of_a_kind() {
        let lists: Value =
            serde_json::from_str(r#"{"functions": {"node": ["22", "24"], "bun": ["1.3"]}, "sites": {}}"#).unwrap();
        assert_eq!(enabled_in(&lists, "functions").unwrap(), ["node-22", "node-24", "bun-1.3"]);
        assert!(enabled_in(&lists, "sites").is_err());
        assert!(enabled_in(&serde_json::json!({"functions": {"node": []}}), "functions").is_err());
        assert!(enabled_in(&serde_json::json!({"functions": {"node": [22]}}), "functions").is_err());
    }

    const SCHEDULE: &str = r#"{
        "node-16.0": {"deprecatedAt": "2026-12-22", "frozenAt": "2027-02-01", "migratedAt": "2027-04-01", "replacement": "node-26"},
        "python-3.9": {"deprecatedAt": "2026-12-22"}
    }"#;

    fn item(stages: &Stages, id: &str, at: &str) -> Value {
        let runtime = Runtime::all(None).find(|runtime| runtime.id() == id).unwrap();
        serde_json::to_value(Item::new(runtime, stages, Timestamp::parse(at).unwrap())).unwrap()
    }

    /// `RuntimeStagesTest::stages()`.
    #[test]
    fn a_stage_starts_on_its_date() {
        let stages = Stages::parse("test", SCHEDULE).unwrap();
        for (runtime, at, stage) in [
            ("node-16.0", "2026-12-21T23:59:59", "supported"),
            ("node-16.0", "2026-12-22T00:00:00", "deprecated"),
            ("node-16.0", "2027-01-31T23:59:59", "deprecated"),
            ("node-16.0", "2027-02-01T00:00:00", "frozen"),
            ("node-16.0", "2027-06-01T00:00:00", "migrated"),
            ("python-3.9", "2030-01-01T00:00:00", "deprecated"),
            ("node-26", "2030-01-01T00:00:00", "supported"),
        ] {
            assert_eq!(item(&stages, runtime, at)["stage"], stage, "{runtime} at {at}");
        }
    }

    #[test]
    fn an_item_has_every_field_php_shows() {
        let stages = Stages::parse("test", SCHEDULE).unwrap();
        assert_eq!(
            item(&stages, "node-16.0", "2027-01-01"),
            serde_json::json!({
                "$id": "node-16.0",
                "key": "node",
                "name": "Node.js",
                "version": "16.0",
                "base": "node:16.20.2-alpine3.18",
                "image": "openruntimes/node:v5-16.0",
                "logo": "node.png",
                "supports": ["x86", "arm64", "armv7", "armv8"],
                "stage": "deprecated",
                "deprecatedAt": "2026-12-22T00:00:00.000+00:00",
                "frozenAt": "2027-02-01T00:00:00.000+00:00",
                "migratedAt": "2027-04-01T00:00:00.000+00:00",
                "removedAt": null,
                "replacement": "node-26",
            })
        );
    }

    #[utopia_async::test]
    async fn the_mode_selects_the_schedule() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../app/config/runtime-stages.json");
        let stage = |stages: &Stages| item(stages, "node-16.0", "2027-03-01")["stage"].clone();

        for mode in ["", "disabled"] {
            assert_eq!(stage(&Stages::load(mode, Path::new("/nonexistent"), "{node").await.unwrap()), "supported");
        }
        for mode in ["announce", "enabled"] {
            assert_eq!(stage(&Stages::load(mode, &file, "").await.unwrap()), "frozen");
            // An empty override takes a version off the schedule, and no other.
            let stages = Stages::load(mode, &file, r#"{"node-16.0": {}}"#).await.unwrap();
            assert_eq!(stage(&stages), "supported");
            assert_eq!(item(&stages, "node-18.0", "2027-03-01")["stage"], "frozen");
            assert!(Stages::load(mode, Path::new("/nonexistent"), "").await.is_err());
            assert!(Stages::load(mode, &file, "{node").await.is_err());
        }
        assert!(Stages::load("enable", &file, "").await.is_err());
    }

    /// `RuntimeStagesTest::invalidSchedules()`.
    #[test]
    fn an_invalid_schedule_is_refused() {
        for json in [
            "{node",
            r#"["node-16.0"]"#,
            r#"{"node-16.0": "2027-02-01"}"#,
            r#"{"node-16.0": {"frozen": "2027-02-01"}}"#,
            r#"{"node-16.0": {"frozenAt": "February"}}"#,
            r#"{"node-16.0": {"frozenAt": "2027-02-01T00:00:00Z"}}"#,
            r#"{"node-16.0": {"frozenAt": "2027-02-30"}}"#,
            r#"{"node-16.0": {"deprecatedAt": "2027-03-01", "frozenAt": "2027-02-01"}}"#,
            r#"{"node-16.0": {"replacement": "node-16.0"}}"#,
            r#"{"node-16.0": {"replacement": 26}}"#,
        ] {
            assert!(Stages::parse("test", json).is_err(), "{json}");
        }
    }
}
