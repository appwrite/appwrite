//! A library's tasks: the programs it ships besides its API (data imports,
//! code generators, maintenance commands), which a converted crate ports as
//! binaries (crates/CONVERSION.md §2 rule 6).
//!
//! A PHP package's tasks are discovered, never listed by hand, so a new
//! script cannot be missed:
//!
//! - every `bin` of its `composer.json`;
//! - every `composer.json` script, except development tooling (scripts named
//!   `test`, `lint`, `format`, `analyze`, `check`, `refactor`, `bench` and
//!   the like, or `<name>:<anything>` of those). A script that only runs a
//!   PHP file of the package (`php import.php all --commit=true`) is a way to
//!   run that file's task, not a task of its own;
//! - every PHP file outside `src/`, `tests/` and `vendor/` that is a program:
//!   a file whose first statement (after `declare`, `namespace` and `use`)
//!   is `return` is data or configuration (`data/data.php`, `rector.php`),
//!   not a program.
//!
//! Each task is then ported (an entry of `tasks` in `spec.json`: the Rust
//! binary that replaces it and the case files that run both against
//! fixtures) or waived (`tasks_waived`, with a reason: examples,
//! benchmarks). Anything else is pending.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

use super::cases;
use super::engine::Engine;
use super::spec::{self, Spec};

/// A task declared in `spec.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskSpec {
    /// What the task does, for the docs when the binary has no doc comment.
    #[serde(default)]
    pub doc: String,
    /// The PHP entry point it ports: a repository path (`packages/emails/import.php`,
    /// a composer `bin`), or `<package dir>/composer.json#<script>`.
    pub php: String,
    /// The Rust binary that replaces it.
    pub rust: RustTask,
    /// Case files (relative to `tests/compat/<lib>/`) that run both runtimes'
    /// tasks against fixtures.
    pub covered_by: Vec<String>,
    /// Repository paths of the data files the Rust task writes.
    #[serde(default)]
    pub writes: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RustTask {
    /// The crate's package name (`utopia-emails`).
    pub package: String,
    /// The binary (`emails-import`): `src/bin/<bin>.rs` or a `[[bin]]`.
    pub bin: String,
}

impl RustTask {
    /// How to run it from the repository root.
    pub fn command(&self) -> String {
        format!("cargo run -p {} --bin {}", self.package, self.bin)
    }
}

/// What kind of PHP entry point a task is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A `bin` of `composer.json`.
    Bin,
    /// A `composer.json` script that does not just run one of the package's files.
    Script,
    /// A PHP program outside `src/` and `tests/`.
    File,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Bin => "bin",
            Kind::Script => "script",
            Kind::File => "file",
        }
    }
}

/// A PHP task.
#[derive(Debug, Clone)]
pub struct Entry {
    /// The repository path of the program, or `<dir>/composer.json#<script>`.
    pub id: String,
    pub kind: Kind,
    /// The package directory (repository path) it runs from.
    pub dir: String,
    /// How PHP runs it, from the package directory.
    pub command: String,
    /// Composer scripts that run it (`composer import:all` → `php import.php all --commit=true`).
    pub scripts: Vec<(String, String)>,
}

/// Script names that are development tooling, not tasks of the library.
const DEV_SCRIPTS: &[&str] = &[
    "test",
    "tests",
    "lint",
    "format",
    "fix",
    "cs",
    "analyze",
    "analyse",
    "check",
    "phpstan",
    "psalm",
    "pint",
    "rector",
    "refactor",
    "bench",
    "benchmark",
    "coverage",
    "infection",
    "mutation",
];

fn dev_script(name: &str) -> bool {
    let base = name.split(':').next().unwrap_or(name);
    DEV_SCRIPTS.contains(&base)
}

/// The package directories of a spec: the parents of its `php.src` entries.
pub fn package_dirs(spec: &Spec) -> Vec<String> {
    let mut dirs: Vec<String> =
        spec.php.src.iter().filter_map(|s| s.trim_end_matches('/').strip_suffix("/src")).map(str::to_owned).collect();
    dirs.dedup();
    dirs
}

/// The tasks of the PHP package in `dir` (relative to `root`), by id.
pub fn discover(root: &Path, dir: &str) -> Vec<Entry> {
    let base = root.join(dir);
    let manifest = std::fs::read_to_string(base.join("composer.json")).ok();
    let mut files = Vec::new();
    programs(&base, &base, &mut files);
    files.sort();
    discover_in(dir, manifest.as_deref(), files)
}

/// The tasks of a package the PHP driver's image holds (`vendor/`, not on
/// the host), from what its `$programs` operation read there: `composer.json`
/// and the PHP files outside `src/`, `stubs/`, `tests/` and `vendor/` with their source.
pub fn discover_listed(dir: &str, listing: &Value) -> Vec<Entry> {
    let mut files: Vec<String> = listing["files"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, source)| !source.as_str().is_some_and(returns_first))
        .map(|(rel, _)| rel.clone())
        .collect();
    files.sort();
    discover_in(dir, listing["composer"].as_str(), files)
}

/// The tasks of the package in `dir`, from its `composer.json` and its
/// programs (paths relative to `dir`).
fn discover_in(dir: &str, manifest: Option<&str>, files: Vec<String>) -> Vec<Entry> {
    let manifest: Value = manifest.and_then(|t| serde_json::from_str(t).ok()).unwrap_or(Value::Null);
    let mut entries: Vec<Entry> = Vec::new();
    for rel in files {
        entries.push(Entry {
            id: format!("{dir}/{rel}"),
            kind: Kind::File,
            dir: dir.to_owned(),
            command: format!("php {rel}"),
            scripts: Vec::new(),
        });
    }
    for bin in manifest["bin"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        let id = format!("{dir}/{bin}");
        if let Some(e) = entries.iter_mut().find(|e| e.id == id) {
            e.kind = Kind::Bin;
            continue;
        }
        let name = bin.rsplit('/').next().unwrap_or(bin);
        entries.push(Entry {
            id,
            kind: Kind::Bin,
            dir: dir.to_owned(),
            command: format!("vendor/bin/{name}"),
            scripts: Vec::new(),
        });
    }
    if let Some(scripts) = manifest["scripts"].as_object() {
        for (name, command) in scripts {
            if dev_script(name) {
                continue;
            }
            let commands: Vec<&str> = match command {
                Value::String(s) => vec![s.as_str()],
                Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
                _ => Vec::new(),
            };
            let line = commands.join(" && ");
            let runs = match commands.as_slice() {
                [only] => runs_php_file(only),
                _ => None,
            };
            if let Some(file) = runs
                && let Some(e) = entries.iter_mut().find(|e| e.id == format!("{dir}/{file}"))
            {
                e.scripts.push((name.clone(), line));
                continue;
            }
            entries.push(Entry {
                id: format!("{dir}/composer.json#{name}"),
                kind: Kind::Script,
                dir: dir.to_owned(),
                command: format!("composer {name}"),
                scripts: vec![(name.clone(), line)],
            });
        }
    }
    entries
}

/// The PHP file a script runs, when it only runs one (`php import.php all`,
/// `@php bin/tool`).
fn runs_php_file(command: &str) -> Option<String> {
    let mut words = command.split_whitespace();
    let php = words.next()?;
    if php != "php" && php != "@php" {
        return None;
    }
    while let Some(word) = words.next() {
        match word {
            // Options of the PHP binary that take a value (`-d memory_limit=1G`).
            "-d" | "-c" | "-z" => {
                words.next();
            }
            "-f" => return words.next().map(|f| f.trim_start_matches("./").to_owned()),
            w if w.starts_with('-') => {}
            file => return Some(file.trim_start_matches("./").to_owned()),
        }
    }
    None
}

/// PHP programs under `dir`, relative to `base`: not in `src/`, `tests/`,
/// `vendor/` or hidden directories, and not data or configuration.
fn programs(base: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            // `stubs/` declares classes for static analysis (the ones the utopia
            // extension registers): nothing there runs.
            if dir == base && matches!(name.as_str(), "src" | "stubs" | "tests" | "vendor" | "node_modules") {
                continue;
            }
            programs(base, &path, out);
        } else if name.ends_with(".php")
            && let Ok(source) = std::fs::read_to_string(&path)
            && !returns_first(&source)
            && let Ok(rel) = path.strip_prefix(base)
        {
            out.push(rel.to_string_lossy().into_owned());
        }
    }
}

/// Whether a PHP file's first statement, after the opening tag, comments and
/// `declare`, `namespace` and `use` statements, is `return`: data or
/// configuration an `include` reads, not a program.
pub fn returns_first(source: &str) -> bool {
    let mut rest = source.trim_start_matches('\u{feff}');
    if let Some(after) = rest.strip_prefix("#!") {
        rest = after.split_once('\n').map_or("", |(_, r)| r);
    }
    rest = rest.trim_start();
    let Some(after) = rest.strip_prefix("<?php") else { return false };
    rest = after;
    loop {
        rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix("/*") {
            rest = after.split_once("*/").map_or("", |(_, r)| r);
        } else if rest.starts_with("//") || (rest.starts_with('#') && !rest.starts_with("#[")) {
            rest = rest.split_once('\n').map_or("", |(_, r)| r);
        } else if ["declare", "namespace", "use"].iter().any(|k| keyword(rest, k)) {
            rest = rest.split_once(';').map_or("", |(_, r)| r);
        } else {
            return keyword(rest, "return");
        }
    }
}

/// Whether `text` starts with the keyword `word` (not a longer name).
fn keyword(text: &str, word: &str) -> bool {
    text.len() >= word.len()
        && text[..word.len()].eq_ignore_ascii_case(word)
        && text[word.len()..].chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
}

/// The tasks of a library with a spec: discovered, ported, waived, pending
/// and what is wrong with the declared ones.
#[derive(Debug, Default)]
pub struct Report {
    pub entries: Vec<Entry>,
    /// Task id -> spec task name, for ported tasks.
    pub ported: BTreeMap<String, String>,
    /// Task id -> reason.
    pub waived: BTreeMap<String, String>,
    pub pending: Vec<String>,
    /// Declared tasks that do not hold (entry not found, binary missing,
    /// no cases).
    pub broken: Vec<String>,
    /// Waivers that match no task.
    pub dangling: Vec<String>,
}

impl Report {
    pub fn total(&self) -> usize {
        self.entries.len()
    }

    pub fn ok(&self) -> bool {
        self.pending.is_empty() && self.broken.is_empty() && self.dangling.is_empty()
    }
}

/// The tasks of a library's PHP packages: discovered on the host, or, for a
/// package only the PHP driver's image holds (`vendor/`), through the driver
/// (`$programs`).
pub fn entries(engine: Option<&mut Engine>, root: &Path, spec: &Spec) -> Result<Vec<Entry>, String> {
    let (here, image): (Vec<String>, Vec<String>) = package_dirs(spec).into_iter().partition(|d| root.join(d).is_dir());
    let mut out: Vec<Entry> = here.iter().flat_map(|d| discover(root, d)).collect();
    if !image.is_empty()
        && let Some(engine) = engine
    {
        let listing = engine.php_programs(&image)?;
        for dir in &image {
            out.extend(discover_listed(dir, &listing[dir.as_str()]));
        }
    }
    Ok(out)
}

/// Checks a library's tasks, discovered on the host, against its spec.
pub fn check(root: &Path, lib: &str, spec: &Spec) -> Report {
    let entries = package_dirs(spec).iter().flat_map(|d| discover(root, d)).collect();
    check_entries(root, lib, spec, entries)
}

/// Checks a library's tasks (see [`entries`]) against its spec.
pub fn check_entries(root: &Path, lib: &str, spec: &Spec, entries: Vec<Entry>) -> Report {
    let mut r = Report { entries, ..Report::default() };
    let ids: BTreeSet<&str> = r.entries.iter().map(|e| e.id.as_str()).collect();
    for (name, task) in &spec.tasks {
        if !ids.contains(task.php.as_str()) {
            r.broken.push(format!("{name}: the PHP task `{}` does not exist", task.php));
        }
        if let Some(why) = rust_bin_missing(root, spec, &task.rust) {
            r.broken.push(format!("{name}: {why}"));
        }
        if task.covered_by.is_empty() {
            r.broken.push(format!("{name}: no case file covers it (`covered_by`)"));
        }
        for file in &task.covered_by {
            let path = spec::lib_dir(root, lib).join(file);
            match cases::load_file(&path) {
                Ok(f) if !f.cases.is_empty() => {}
                Ok(_) => r.broken.push(format!("{name}: {file} has no cases")),
                Err(e) => r.broken.push(format!("{name}: {e}")),
            }
        }
        r.ported.insert(task.php.clone(), name.clone());
    }
    for entry in &r.entries {
        if r.ported.contains_key(&entry.id) {
            continue;
        }
        if let Some(reason) = spec.tasks_waived.get(&entry.id) {
            r.waived.insert(entry.id.clone(), reason.clone());
        } else {
            r.pending.push(entry.id.clone());
        }
    }
    r.ported.retain(|id, _| ids.contains(id.as_str()));
    for (id, reason) in &spec.tasks_waived {
        if !ids.contains(id.as_str()) {
            r.dangling.push(id.clone());
        } else if reason.trim().is_empty() {
            r.broken.push(format!("{id}: waived without a reason"));
        }
    }
    r
}

/// Why the Rust binary of a task does not exist, if it does not.
fn rust_bin_missing(root: &Path, spec: &Spec, rust: &RustTask) -> Option<String> {
    let Some(dir) = spec.rust["crate"].as_str() else {
        return Some("the spec names no Rust crate (`rust.crate`)".to_owned());
    };
    let manifest = std::fs::read_to_string(root.join(dir).join("Cargo.toml")).unwrap_or_default();
    let package = manifest
        .lines()
        .find_map(|l| l.trim().strip_prefix("name = \"").and_then(|r| r.strip_suffix('"')))
        .unwrap_or_default();
    if package != rust.package {
        return Some(format!("{dir} is the package `{package}`, not `{}`", rust.package));
    }
    let declared = manifest.split("[[bin]]").skip(1).any(|t| t.contains(&format!("name = \"{}\"", rust.bin)));
    if declared || root.join(dir).join("src/bin").join(format!("{}.rs", rust.bin)).is_file() {
        None
    } else {
        Some(format!("{dir} has no binary `{}` (src/bin/{}.rs)", rust.bin, rust.bin))
    }
}

/// The tasks of a library for the docs (`compat crates`): each PHP task with
/// its state, and for ported ones the Rust binary, its documentation (see
/// [`BinDoc`]) and what it writes.
pub fn docs(
    engine: Option<&mut Engine>,
    root: &Path,
    lib: &str,
    php_dir: Option<&str>,
    rust_dir: Option<&str>,
) -> Vec<Value> {
    let spec = spec::load(root, lib).ok();
    let report = spec.as_ref().map(|s| match entries(engine, root, s) {
        Ok(found) => check_entries(root, lib, s, found),
        Err(_) => check(root, lib, s),
    });
    let entries = match (&report, php_dir) {
        (Some(r), _) => r.entries.clone(),
        (None, Some(dir)) => discover(root, dir),
        (None, None) => Vec::new(),
    };
    let mut out = Vec::new();
    for entry in &entries {
        let php = json!({
            "id": entry.id,
            "kind": entry.kind.as_str(),
            "dir": entry.dir,
            "command": entry.command,
            "scripts": entry.scripts.iter().map(|(n, c)| json!({ "name": n, "command": c })).collect::<Vec<_>>(),
        });
        let name = entry.id.rsplit(['/', '#']).next().unwrap_or(&entry.id).trim_end_matches(".php");
        let declared = spec.as_ref().and_then(|s| s.tasks.iter().find(|(_, t)| t.php == entry.id));
        if let Some((name, task)) = declared {
            let source = rust_dir
                .map(|d| root.join(d).join("src/bin").join(format!("{}.rs", task.rust.bin)))
                .and_then(|p| std::fs::read_to_string(p).ok())
                .unwrap_or_default();
            let doc = module_doc(&source);
            let doc = BinDoc::parse(if doc.is_empty() { &task.doc } else { &doc });
            out.push(json!({
                "name": name,
                "status": "ported",
                "bin": task.rust.bin,
                "package": task.rust.package,
                "command": task.rust.command(),
                "summary": doc.summary,
                "usage": doc.usage,
                "doc": doc.text,
                "commands": doc.lists.get("Commands").cloned().unwrap_or_default(),
                "arguments": doc.lists.get("Arguments").cloned().unwrap_or_default(),
                "environment": doc.lists.get("Environment").cloned().unwrap_or_default(),
                "exit_codes": doc.lists.get("Exit codes").cloned().unwrap_or_default(),
                "php_notes": doc.php_notes,
                "writes": task.writes,
                "cases": task.covered_by,
                "php": php,
            }));
        } else if let Some(reason) = report.as_ref().and_then(|r| r.waived.get(&entry.id)) {
            out.push(json!({ "name": name, "status": "waived", "reason": reason, "php": php }));
        } else {
            out.push(json!({ "name": name, "status": "pending", "php": php }));
        }
    }
    out
}

/// A task binary's `//!` documentation, split for the docs site: the first
/// paragraph, the shell examples, the `- `name`: description` lists under
/// `# Commands`, `# Arguments`, `# Environment` and `# Exit codes`, the rest
/// as Markdown, and the paragraphs about PHP (the migration view's).
#[derive(Debug, Default)]
pub struct BinDoc {
    pub summary: String,
    pub usage: Vec<String>,
    pub text: String,
    pub lists: BTreeMap<String, Vec<Value>>,
    pub php_notes: String,
}

/// The sections whose lists become tables.
const LISTS: &[&str] = &["Commands", "Arguments", "Environment", "Exit codes"];

impl BinDoc {
    pub fn parse(doc: &str) -> Self {
        let (doc, php_notes) = migration_notes(doc);
        let mut out = BinDoc { php_notes, ..Default::default() };
        let mut rest: Vec<String> = Vec::new();
        let mut section: Option<&str> = None;
        for block in blocks(&doc) {
            if let Some(heading) = block.strip_prefix("# ") {
                section = LISTS.iter().copied().find(|s| *s == heading.trim());
                if section.is_none() {
                    rest.push(block);
                }
                continue;
            }
            if let Some(code) = block.strip_prefix("```sh\n").and_then(|b| b.strip_suffix("\n```")) {
                out.usage.push(code.to_owned());
                continue;
            }
            match section {
                Some(name) if block.starts_with("- ") => {
                    out.lists.entry(name.to_owned()).or_default().extend(list_items(&block));
                }
                _ if out.summary.is_empty() && section.is_none() => out.summary = block.replace('\n', " "),
                _ => rest.push(block),
            }
        }
        out.text = rest.join("\n\n");
        out
    }
}

/// Blank-line separated blocks, keeping fenced code in one block.
fn blocks(doc: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    let mut fenced = false;
    for line in doc.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if !fenced && line.trim().is_empty() {
            if !current.is_empty() {
                out.push(current.join("\n"));
                current.clear();
            }
            continue;
        }
        current.push(line);
    }
    if !current.is_empty() {
        out.push(current.join("\n"));
    }
    out
}

/// `- `name`: description` items (a description may continue on indented
/// lines) as `{name, description}`.
fn list_items(block: &str) -> Vec<Value> {
    let mut items: Vec<(String, String)> = Vec::new();
    for line in block.lines() {
        if let Some(item) = line.strip_prefix("- ") {
            let (name, description) = match item.strip_prefix('`').and_then(|r| r.split_once('`')) {
                Some((name, rest)) => (name.to_owned(), rest.trim_start_matches(':').trim().to_owned()),
                None => (String::new(), item.trim().to_owned()),
            };
            items.push((name, description));
        } else if let Some((_, description)) = items.last_mut() {
            description.push(' ');
            description.push_str(line.trim());
        }
    }
    items.into_iter().map(|(name, description)| json!({ "name": name, "description": description })).collect()
}

/// The `//!` doc comment at the top of a Rust source file.
fn module_doc(source: &str) -> String {
    let mut lines = Vec::new();
    for line in source.lines() {
        let t = line.trim_start();
        if let Some(text) = t.strip_prefix("//!") {
            lines.push(text.strip_prefix(' ').unwrap_or(text));
        } else if !t.is_empty() || !lines.is_empty() {
            break;
        }
    }
    lines.join("\n").trim().to_owned()
}

/// Doc text for the official docs, and the PHP notes that belong to the
/// migration view: paragraphs and tables that mention PHP, sections under a
/// heading that does, and a leading PHP name (`` `getHost()`: ``). Code
/// blocks stay with the text.
fn migration_notes(doc: &str) -> (String, String) {
    let mut keep: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut php_section = false;
    for block in paragraphs(doc) {
        let first = block.lines().next().unwrap_or_default().trim_start();
        if first.starts_with('#') {
            php_section = mentions_php(first);
            if php_section {
                notes.push(block);
            } else {
                keep.push(block);
            }
            continue;
        }
        if php_section || (!first.starts_with("```") && mentions_php(&block)) {
            notes.push(block);
            continue;
        }
        keep.push(block);
    }
    // `getHost()`: the host. → the host. (and `getHost()` becomes a note)
    if let Some(lead) = keep.first_mut()
        && let Some((name, rest)) = php_lead(lead)
    {
        notes.insert(0, format!("PHP: `{name}`"));
        *lead = rest;
        if lead.trim().is_empty() {
            keep.remove(0);
        }
    }
    (keep.join("\n\n"), notes.join("\n\n"))
}

fn mentions_php(text: &str) -> bool {
    // "PHP" as a word: `PHPass` names a hash, not the runtime.
    let word = text.match_indices("PHP").any(|(i, _)| {
        let before = text[..i].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        let after = text[i + 3..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        before && after
    });
    word || text.contains("utopia-php") || text.contains("Utopia\\")
}

/// A leading `` `name(...)` `` followed by `:` or `.` naming a PHP method.
fn php_lead(text: &str) -> Option<(String, String)> {
    let rest = text.strip_prefix('`')?;
    let (name, after) = rest.split_once('`')?;
    let php = name.contains('(')
        && (name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
            || name.contains("::")
            || name.starts_with("new "));
    if !php || name.contains("::") && !name.contains('(') {
        return None;
    }
    let after = after.trim_start();
    let after = after.strip_prefix(':').or_else(|| after.strip_prefix(" and").map(|_| after)).unwrap_or(after);
    let after = after.trim_start_matches(['.', ',']).trim_start();
    // Capitalise what is left: "the host." → "The host."
    let mut chars = after.chars();
    let rest = match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    };
    Some((name.to_owned(), rest))
}

/// Blank-line separated blocks, keeping fenced code in one block.
fn paragraphs(doc: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    let mut fenced = false;
    for line in doc.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if !fenced && line.trim().is_empty() {
            if !current.is_empty() {
                out.push(current.join("\n"));
                current.clear();
            }
            continue;
        }
        current.push(line);
    }
    if !current.is_empty() {
        out.push(current.join("\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_and_configuration_are_not_programs() {
        assert!(returns_first("<?php\n\nreturn [\n    'a.com',\n];\n"));
        assert!(returns_first("<?php\n/** Lists */\n\nreturn ['com' => []];"));
        assert!(returns_first(
            "<?php\n\ndeclare(strict_types=1);\n\nuse Rector\\Config\\RectorConfig;\n\nreturn RectorConfig::configure();\n"
        ));
        assert!(!returns_first("<?php\n\n$data = file_get_contents('x');\nreturn;\n"));
        assert!(!returns_first("#!/usr/bin/env php\n<?php\nrequire 'vendor/autoload.php';\n"));
        assert!(!returns_first("<?php\n// returns nothing\n$cli->run();\n"));
        assert!(!returns_first("<?php\nreturned();\n"));
    }

    #[test]
    fn tasks_are_ported_waived_or_pending() {
        // A package with a program, a composer bin, a script and a benchmark,
        // and a crate with one binary.
        let root = std::env::temp_dir().join(format!("compat-tasks-{}", std::process::id()));
        let write = |path: &str, text: &str| {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(
            "packages/x/composer.json",
            r#"{"bin": ["bin/x"], "scripts": {"test": "phpunit", "sync": "php sync.php --all", "build": "make"}}"#,
        );
        write("packages/x/sync.php", "<?php\nrequire 'vendor/autoload.php';\n");
        write("packages/x/bin/x", "#!/usr/bin/env php\n<?php\n$cli->run();\n");
        write("packages/x/bench/run.php", "<?php\necho 1;\n");
        write("packages/x/data/list.php", "<?php\nreturn [];\n");
        write("crates/utopia/x/Cargo.toml", "[package]\nname = \"utopia-x\"\n");
        write("crates/utopia/x/src/bin/x-sync.rs", "//! Syncs.\nfn main() {}\n");
        write("tests/compat/x/cases/sync.json", r#"{"cases": [{"name": "syncs", "op": "sync.run"}]}"#);
        let spec = |tasks: Value, waived: Value| -> Spec {
            serde_json::from_value(json!({
                "lib": "x", "php": { "src": ["packages/x/src"] }, "rust": { "crate": "crates/utopia/x" }, "ops": {},
                "tasks": tasks, "tasks_waived": waived,
            }))
            .unwrap()
        };

        let none = check(&root, "x", &spec(json!({}), json!({})));
        assert_eq!(
            none.pending,
            ["packages/x/bench/run.php", "packages/x/sync.php", "packages/x/bin/x", "packages/x/composer.json#build"]
        );
        assert!(!none.ok());

        let task = json!({ "sync": {
            "php": "packages/x/sync.php", "rust": { "package": "utopia-x", "bin": "x-sync" }, "covered_by": ["cases/sync.json"]
        }});
        let waived = json!({
            "packages/x/bench/run.php": "A benchmark",
            "packages/x/bin/x": "An example",
            "packages/x/composer.json#build": "Builds the docs",
        });
        let done = check(&root, "x", &spec(task.clone(), waived));
        assert!(done.ok(), "{done:?}");
        assert_eq!(done.ported.len(), 1);
        assert_eq!(done.waived.len(), 3);
        assert_eq!(done.entries.iter().find(|e| e.id == "packages/x/sync.php").unwrap().scripts.len(), 1);

        let broken = json!({ "sync": {
            "php": "packages/x/gone.php", "rust": { "package": "utopia-x", "bin": "x-gone" }, "covered_by": []
        }});
        let bad = check(&root, "x", &spec(broken, json!({ "packages/x/old.php": "Removed" })));
        assert_eq!(bad.broken.len(), 3, "{:?}", bad.broken);
        assert_eq!(bad.dangling, ["packages/x/old.php"]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn scripts_that_run_a_file() {
        assert_eq!(runs_php_file("php import.php all --commit=true").as_deref(), Some("import.php"));
        assert_eq!(runs_php_file("@php -d memory_limit=1G ./bin/tool").as_deref(), Some("bin/tool"));
        assert_eq!(runs_php_file("phpunit --testsuite unit"), None);
    }

    #[test]
    fn discovers_the_packages_tasks() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let ids = |dir: &str| discover(&root, dir).into_iter().map(|e| e.id).collect::<Vec<_>>();
        // The import script, with the five composer scripts that run it; not
        // its data files or rector.php.
        let emails = discover(&root, "packages/emails");
        assert_eq!(emails.len(), 1);
        assert_eq!(emails[0].id, "packages/emails/import.php");
        assert_eq!(emails[0].scripts.len(), 5);
        assert_eq!(ids("packages/domains"), ["packages/domains/data/import.php"]);
        // packages/agents has no scripts since its redesign.
        assert!(ids("packages/agents").is_empty());
        assert_eq!(ids("packages/nats").len(), 4);
        assert!(ids("packages/dsn").is_empty());
    }

    #[test]
    fn discovers_a_listed_package() {
        // As the PHP driver's `$programs` reads a `vendor/` package of the image.
        let listing = json!({
            "composer": r#"{"scripts": {"test": "phpunit", "start": ["docker compose up -d"]}}"#,
            "files": {
                "bin/cli.php": "<?php\nrequire 'vendor/autoload.php';\n",
                "rector.php": "<?php\n\nuse Rector\\Config\\RectorConfig;\n\nreturn RectorConfig::configure();\n",
            },
        });
        let found = discover_listed("vendor/x/y", &listing);
        let ids: Vec<&str> = found.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["vendor/x/y/bin/cli.php", "vendor/x/y/composer.json#start"]);
        assert!(discover_listed("vendor/x/z", &Value::Null).is_empty());
    }

    #[test]
    fn bin_docs() {
        let doc = BinDoc::parse(
            "Imports the list.\n\n```sh\ncargo run --bin x\n```\n\nRebuild after.\n\n# Arguments\n\n- `--commit=<bool>`: write it\n  (default `false`).\n\n# Exit codes\n\n- `0`: done.\n\nPHP: `php import.php`.",
        );
        assert_eq!(doc.summary, "Imports the list.");
        assert_eq!(doc.usage, ["cargo run --bin x"]);
        assert_eq!(doc.text, "Rebuild after.");
        assert_eq!(
            doc.lists["Arguments"],
            [json!({ "name": "--commit=<bool>", "description": "write it (default `false`)." })]
        );
        assert_eq!(doc.lists["Exit codes"][0]["name"], "0");
        assert!(doc.php_notes.contains("php import.php"));
    }

    #[test]
    fn development_scripts() {
        assert!(dev_script("test") && dev_script("test:e2e") && dev_script("bench") && dev_script("lint"));
        assert!(!dev_script("import") && !dev_script("import:all") && !dev_script("sync"));
    }
}
