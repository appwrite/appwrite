//! Case files: `tests/compat/<lib>/cases/*.json`.
//!
//! ```json
//! {
//!   "source": "packages/validators/tests/TextTest.php",
//!   "cases": [
//!     { "name": "short form", "op": "validate", "args": {...}, "expect": true },
//!     { "name": "steps", "steps": [
//!         { "op": "lock.new", "args": {"key": "${ns}:a"}, "bind": "l" },
//!         { "op": "lock.acquire", "args": {"lock": {"$ref": "l"}} }
//!     ]},
//!     { "name": "case-sensitive keys", "requires": ["case-sensitive-files"], "steps": [...] },
//!     { "name": "written by one runtime, read by the other", "interop": true, "steps": [
//!         { "side": "a", "op": "cache.save", "args": {...} },
//!         { "side": "b", "op": "cache.load", "args": {...} }
//!     ]}
//!   ]
//! }
//! ```
//!
//! `expect` is what PHP produced (written by `compat record`); an error is
//! `{"$error": {"class": ..., "message": ...}}`.

use std::path::{Path, PathBuf};

use serde_json::Value;
use utopia_compression::{Algorithm, Zstd};

use super::spec::Mask;

pub struct CaseFile {
    pub path: PathBuf,
    /// The file as authored; `compat record` writes expectations into it.
    pub raw: Value,
    pub sources: Vec<String>,
    pub cases: Vec<Case>,
}

pub struct Case {
    pub name: String,
    pub steps: Vec<Step>,
    /// Run twice, sides a/b as PHP/Rust then Rust/PHP, on one shared namespace.
    pub interop: bool,
    /// State to snapshot and compare; `None` means the spec default.
    pub state: Option<Vec<String>>,
    /// Written in the short single-step form.
    pub short: bool,
    /// What the machine must provide for the case to mean anything
    /// (`case-sensitive-files`; `driver-process`: each runtime in its own
    /// driver process, without arguments, so not in `replay`; `services`: a
    /// service of `compat.json`, such as a fixture server, in a library whose
    /// other cases need none, so `replay` runs it only with
    /// `COMPAT_SERVICES=1`); the case is skipped where it does not.
    pub requires: Vec<String>,
}

/// The requirements a case may list. Anything else is an error in the case
/// file, so a misspelt requirement cannot quietly skip a case everywhere.
const REQUIREMENTS: &[&str] = &["case-sensitive-files", "driver-process", "services"];

/// Whether a case label is selected by `--case`: a label containing the
/// text, or, for `@<file>`, one of the labels the file lists, one per line
/// (a list of cases to re-record).
pub fn selected(filter: &str, label: &str) -> bool {
    static LISTS: std::sync::Mutex<Vec<(String, std::collections::HashSet<String>)>> =
        std::sync::Mutex::new(Vec::new());
    let Some(path) = filter.strip_prefix('@') else { return label.contains(filter) };
    let mut lists = LISTS.lock().unwrap_or_else(|e| e.into_inner());
    if !lists.iter().any(|(p, _)| p == path) {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        lists.push((
            path.to_owned(),
            text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect(),
        ));
    }
    lists.iter().any(|(p, labels)| p == path && labels.contains(label))
}

/// Why this machine cannot run a case with these requirements, if it cannot.
pub fn unmet(requires: &[String]) -> Option<String> {
    requires.iter().find_map(|r| match r.as_str() {
        "case-sensitive-files" => folds_case().then(|| "/tmp/compat-fs folds filename case".to_owned()),
        // Each runtime's own driver process, started without arguments (what
        // a case reading the process's arguments sees); `replay` runs the
        // Rust adapters in its own process instead.
        "driver-process" => None,
        _ => None,
    })
}

/// Whether the shared files directory treats `a` and `A` as one name (the
/// default on macOS), as PHP's tests check before relying on case.
fn folds_case() -> bool {
    static FOLDS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FOLDS.get_or_init(|| {
        let dir = std::path::Path::new("/tmp/compat-fs");
        let probe = dir.join(format!("case-probe-{}", std::process::id()));
        let folds = std::fs::create_dir_all(dir).is_ok()
            && std::fs::write(&probe, b"").is_ok()
            && dir.join(format!("CASE-PROBE-{}", std::process::id())).exists();
        let _ = std::fs::remove_file(&probe);
        folds
    })
}

pub struct Step {
    pub op: String,
    pub args: Value,
    pub bind: Option<String>,
    pub expect: Option<Value>,
    pub side: Option<String>,
    pub mask: Option<Mask>,
}

pub fn load_dir(dir: &Path) -> Result<Vec<CaseFile>, String> {
    paths(dir).iter().map(|p| load_file(p)).collect()
}

/// The case files of `dir`, sorted, unread: a run loads them one at a time,
/// since a library's cases can be far larger parsed than on disk (the
/// database's 836 MB of JSON took 9 GB, more than a CI runner has).
pub fn paths(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> =
        std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| is_case_file(p)).collect();
    paths.sort();
    paths
}

pub fn load_file(path: &Path) -> Result<CaseFile, String> {
    let at = |m: String| format!("{}: {m}", path.display());
    let text = read(path).map_err(at)?;
    let raw: Value = serde_json::from_str(&text).map_err(|e| at(e.to_string()))?;
    let sources = match raw.get("source") {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
        _ => Vec::new(),
    };
    let list = raw.get("cases").and_then(Value::as_array).ok_or_else(|| at("missing `cases`".into()))?;
    let mut cases = Vec::with_capacity(list.len());
    let mut names = std::collections::HashSet::new();
    for c in list {
        let name = c.get("name").and_then(Value::as_str).ok_or_else(|| at("a case has no `name`".into()))?.to_owned();
        if !names.insert(name.clone()) {
            return Err(at(format!("duplicate case name `{name}`")));
        }
        let interop = c.get("interop").and_then(Value::as_bool).unwrap_or(false);
        let state = c
            .get("state")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect());
        let (steps, short) = match c.get("steps").and_then(Value::as_array) {
            Some(list) => (
                list.iter()
                    .map(|s| step(s).map_err(|m| at(format!("case `{name}`: {m}"))))
                    .collect::<Result<Vec<_>, _>>()?,
                false,
            ),
            None => (vec![step(c).map_err(|m| at(format!("case `{name}`: {m}")))?], true),
        };
        for s in &steps {
            match (&s.side, interop) {
                (Some(side), true) if side == "a" || side == "b" => {}
                (None, false) => {}
                (_, true) => return Err(at(format!("case `{name}`: interop steps need `side`: \"a\" or \"b\""))),
                (Some(_), false) => return Err(at(format!("case `{name}`: `side` is only for interop cases"))),
            }
        }
        let requires: Vec<String> = c
            .get("requires")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default();
        if let Some(r) = requires.iter().find(|r| !REQUIREMENTS.contains(&r.as_str())) {
            return Err(at(format!("case `{name}`: unknown requirement `{r}` (known: {})", REQUIREMENTS.join(", "))));
        }
        cases.push(Case { name, steps, interop, state, short, requires });
    }
    Ok(CaseFile { path: path.to_path_buf(), raw, sources, cases })
}

fn step(v: &Value) -> Result<Step, String> {
    let op = v.get("op").and_then(Value::as_str).ok_or("missing `op`")?.to_owned();
    let mask = match v.get("mask") {
        None => None,
        Some(m) => {
            let mask: Mask = serde_json::from_value(m.clone()).map_err(|e| format!("bad `mask`: {e}"))?;
            if mask.reason.trim().is_empty() {
                return Err("`mask` needs a `reason`".into());
            }
            Some(mask)
        }
    };
    Ok(Step {
        op,
        args: v.get("args").cloned().unwrap_or(Value::Object(Default::default())),
        bind: v.get("bind").and_then(Value::as_str).map(str::to_owned),
        expect: v.get("expect").cloned(),
        side: v.get("side").and_then(Value::as_str).map(str::to_owned),
        mask,
    })
}

/// Writes PHP's results into the authored file as `expect`.
/// `results[case][step]` is `None` for steps left as they are.
pub fn write_expectations(file: &CaseFile, results: &[Vec<Option<Value>>]) -> Result<(), String> {
    let mut raw = file.raw.clone();
    let cases = raw.get_mut("cases").and_then(Value::as_array_mut).ok_or("missing cases")?;
    for ((case, parsed), steps) in cases.iter_mut().zip(&file.cases).zip(results) {
        if parsed.short {
            if let Some(Some(v)) = steps.first() {
                set_expect(case, v.clone());
            }
            continue;
        }
        if let Some(list) = case.get_mut("steps").and_then(Value::as_array_mut) {
            for (step, result) in list.iter_mut().zip(steps) {
                if let Some(v) = result {
                    set_expect(step, v.clone());
                }
            }
        }
    }
    let mut text = serde_json::to_string_pretty(&raw).map_err(|e| e.to_string())?;
    text.push('\n');
    write(&file.path, &text).map_err(|e| format!("{}: {e}", file.path.display()))
}

/// The level case files are compressed at: their JSON repeats itself across
/// steps and cases, so the highest levels shrink it about 100 times.
const ZSTD_LEVEL: i64 = 19;

/// Whether `path` is a case file: `<name>.json`, or `<name>.json.zst`
/// compressed with Zstandard.
pub fn is_case_file(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(".json") || n.ends_with(".json.zst"))
}

fn compressed(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "zst")
}

/// The JSON text of a case file, decompressed when it is `.json.zst`.
pub fn read(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let bytes = if compressed(path) { Zstd::new().decompress(&bytes).map_err(|e| e.to_string())? } else { bytes };
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

/// Writes a case file's JSON text, compressed when the file is `.json.zst`.
pub fn write(path: &Path, text: &str) -> Result<(), String> {
    let bytes = if compressed(path) {
        Zstd::with_level(ZSTD_LEVEL).compress(text.as_bytes()).map_err(|e| e.to_string())?
    } else {
        text.as_bytes().to_vec()
    };
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

fn set_expect(target: &mut Value, v: Value) {
    if let Value::Object(o) = target {
        o.insert("expect".into(), v);
    }
}

#[cfg(test)]
mod requirement_tests {
    use super::*;

    #[test]
    fn unknown_requirements_are_rejected() {
        let dir = std::env::temp_dir().join(format!("compat-cases-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.json");
        let case = |r: &str| format!(r#"{{"cases":[{{"name":"c","requires":["{r}"],"op":"x","args":{{}}}}]}}"#);
        std::fs::write(&path, case("case-sensitive-file")).unwrap();
        assert!(load_file(&path).err().is_some_and(|e| e.contains("unknown requirement `case-sensitive-file`")));
        std::fs::write(&path, case("case-sensitive-files")).unwrap();
        assert_eq!(load_file(&path).unwrap().cases[0].requires, ["case-sensitive-files"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
