use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use indexmap::IndexMap;
use serde::Serialize;
use serde_json::{Serializer, Value, json, ser::PrettyFormatter};
use utopia_openapi::Specification;

use crate::{
    Error, Result,
    config::{self, Config, Platform, STATIC, Sdk},
    console, file,
    language::{self, Texts},
    options::Options,
    process::{copy, remove},
    publication, release,
};

const ANSWERS: [&str; 2] = ["yes", "no"];

/// Which SDKs to work on.
struct Selection {
    /// Every platform when there are none.
    platforms: Option<Vec<String>>,
    sdk: Option<String>,
    /// SDKs of any platform.
    sdks: Option<Vec<String>>,
}

impl Selection {
    fn ask(options: &Options, config: &Config) -> Result<Self> {
        let sdks = options.text("sdks", 256)?.filter(|sdks| !sdks.is_empty());
        let mut platform = options.text("platform", 256)?;
        let mut sdk = options.text("sdk", 256)?;
        let valid: Vec<&str> = config.platforms().into_iter().chain([STATIC]).collect();

        if sdks.is_none() {
            platform.get_or_insert_with(|| {
                let names = valid.join("\", \"");
                console::confirm(&format!("Choose Platform (\"{names}\", comma-separated, or \"*\" for all):"))
            });
            let sdk = sdk.get_or_insert_with(|| console::confirm("Choose SDK (\"*\" for all):").to_ascii_lowercase());
            let supported = config.sdks();
            if sdk != "*" && !supported.contains(&sdk.as_str()) {
                let supported = supported.join(", ");
                return Err(Error::Message(format!("Unknown SDK \"{sdk}\" given. Options are: {supported}")));
            }
        }

        let platforms = platform.filter(|platform| platform != "*").map(|platform| -> Vec<String> {
            platform.split(',').map(|name| crate::text::trim(name).to_owned()).collect()
        });
        if let Some(unknown) = platforms.iter().flatten().find(|name| !valid.contains(&name.as_str())) {
            let valid = valid.join(", ");
            return Err(Error::Message(format!("Unknown platform \"{unknown}\". Options are: {valid}")));
        }
        Ok(Self { platforms, sdk, sdks: sdks.map(|sdks| sdks.split(',').map(str::to_owned).collect()) })
    }

    fn has(&self, platform: &str, sdk: &Sdk) -> bool {
        let listed = self.sdks.as_ref().is_some_and(|sdks| sdks.contains(&sdk.key));
        let chosen = self.sdk.as_deref().is_some_and(|name| name == "*" || name == sdk.key);
        let platforms = self.platforms.as_ref().filter(|_| self.sdks.is_none());
        (listed || chosen) && platforms.is_none_or(|platforms| platforms.iter().any(|name| name == platform))
    }
}

/// What to do with each SDK.
enum Task {
    Release { commit: bool },
    Generate(Generation),
}

struct Generation {
    version: String,
    /// Whether only the examples matter.
    examples: bool,
    /// Whether to push the SDKs and open their pull requests.
    push: bool,
    message: String,
}

impl Task {
    fn ask(options: &Options) -> Result<Self> {
        let git = options.choice("git", &ANSWERS)?;
        let message = options.text("message", 256)?.unwrap_or_default();
        let release = options.choice("release", &ANSWERS)? == Some("yes");
        let commit = options.choice("commit", &ANSWERS)? == Some("yes");
        let examples = options.choice("mode", &["full", "examples"])? == Some("examples");
        let version = options.text("version", 256)?;

        if release {
            if examples {
                return Err(Error::Message("Cannot use --release=yes with --mode=examples".to_owned()));
            }
            return Ok(Self::Release { commit });
        }
        let push = !examples
            && match git {
                Some(git) => git == "yes",
                None => console::confirm("Should we use git push? (yes/no)") == "yes",
            };
        let version = version.unwrap_or_else(|| console::confirm("Choose an Appwrite version"));
        Ok(Self::Generate(Generation { version, examples, push, message }))
    }
}

pub fn run(options: &Options) -> Result<ExitCode> {
    let root = config::root(options)?;
    let config = Config::load(&root, options)?;
    let selection = Selection::ask(options, &config)?;
    let task = Task::ask(options)?;

    let mut pulls: IndexMap<&str, IndexMap<&str, String>> = IndexMap::new();
    let mut failed = false;
    for (key, platform) in &config.0 {
        for sdk in platform.sdks.iter().filter(|sdk| selection.has(key, sdk)) {
            if !sdk.enabled {
                console::warning(&format!("{} for {} is disabled", sdk.name, platform.name));
                continue;
            }
            console::log("");

            let generation = match &task {
                Task::Release { commit } => {
                    release::create(sdk, &platform.name, *commit)?;
                    continue;
                }
                Task::Generate(generation) => generation,
            };
            console::info(&format!("━━━ {} SDK ({}, {}) ━━━", sdk.name, platform.name, generation.version));
            let directory = root.join(format!("app/sdks/{key}-{}", sdk.key));
            if !generate(&root, platform, sdk, generation, &directory)? {
                failed = true;
                continue;
            }

            if generation.push && !sdk.git_url.is_empty() {
                let target = root.join(format!("app/sdks/git/{}/", sdk.key));
                let message = if generation.message.is_empty() {
                    format!("chore: update {} SDK to {}", sdk.name, sdk.version)
                } else {
                    generation.message.clone()
                };
                if publication::push(sdk, &target, &directory, &message)
                    && let Some(url) = publication::open(sdk, &target)
                {
                    pulls.entry(&platform.name).or_default().insert(&sdk.name, url);
                }
                remove(&target);
                console::log("  Cleaned up temp directory");
            }

            let examples = root.join(format!("docs/examples/{}/{key}-{}", generation.version, sdk.key));
            if let Err(error) = copy_examples(sdk, &generation.version, &directory, &examples) {
                console::error(&error.to_string());
                failed = true;
            }
        }
    }

    summarize(&pulls);
    Ok(if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS })
}

/// Generates an SDK into a directory. Returns whether all of it was written.
fn generate(root: &Path, platform: &Platform, sdk: &Sdk, generation: &Generation, directory: &Path) -> Result<bool> {
    let (specification, spec) = if sdk.spec.as_deref() == Some("static") {
        console::log("  Using static SDK spec...");
        let server = Specification::parse(&read_spec(root, &generation.version, "server")?)?;
        (empty(&server.info.version)?, None)
    } else {
        console::log("  Fetching API spec...");
        let spec = read_spec(root, &generation.version, &sdk.family)?;
        (Specification::parse(&spec)?, Some(spec))
    };

    let docs = root.join("docs/sdks").join(&sdk.key);
    let text = |path: PathBuf| if path.exists() { file::read(&path) } else { Ok(String::new()) };
    let texts = Texts {
        readme: text(docs.join("README.md"))?,
        getting_started: match sdk.getting_started.as_deref() {
            Some("") => String::new(),
            Some(path) => file::read(Path::new(path))?,
            None => text(docs.join("GETTING_STARTED.md"))?,
        },
        examples: text(docs.join("EXAMPLES.md"))?,
        changelog: sdk.read_changelog()?,
    };
    let generator = language::generator(sdk, &platform.key, specification, &texts)?;
    console::log(if generation.examples { "  Generating examples..." } else { "  Generating SDK..." });

    // Everything in the directory is pushed, so nothing of an earlier run may stay.
    remove(directory);
    let mut result = generator.generate(directory).map_err(Error::from);
    if result.is_ok() {
        let what = if generation.examples { "Examples" } else { "SDK" };
        console::success(&format!("  {what} generated at {}", directory.display()));
        // A preview puts the spec of a branch over the exact one that the published SDK was built from.
        if let Some(spec) = spec.filter(|_| !generation.examples && platform.key == "console" && sdk.key == "web") {
            result = add_spec(directory, &spec);
        }
    }
    if let Err(error) = &result {
        console::error(&error.to_string());
    }
    Ok(result.is_ok())
}

fn read_spec(root: &Path, version: &str, family: &str) -> Result<String> {
    let path = root.join(format!("app/config/specs/open-api3-{version}-{family}.json"));
    if !path.exists() {
        return Err(Error::Message(format!(
            "Spec file not found: {}. Please run \"docker compose exec appwrite appwrite-rust specs --version={version} --output=/usr/src/code/app/config/specs\" first to generate the specs.",
            path.display()
        )));
    }
    file::read(&path)
}

/// A document without an API, for the SDKs that hold none.
fn empty(version: &str) -> Result<Specification> {
    let document = json!({
        "openapi": "3.0.0",
        "info": {
            "title": "Appwrite",
            "description": "Appwrite backend as a service",
            "version": version,
            "license": {
                "name": "BSD-3-Clause",
                "url": "https://raw.githubusercontent.com/appwrite/appwrite/master/LICENSE",
            },
        },
        "paths": {},
    });
    Ok(Specification::parse(&document.to_string())?)
}

/// Ships the spec that an SDK was generated from in its package, as `spec.json`.
fn add_spec(directory: &Path, spec: &str) -> Result<()> {
    let target = directory.join("spec.json");
    file::write(&target, spec)?;

    let path = directory.join("package.json");
    let mut package: Value = file::read_json(&path)?;
    let name = Value::from("spec.json");
    if let Some(files) = package["files"].as_array_mut().filter(|files| !files.contains(&name)) {
        files.push(name);
    }
    package["exports"]["./spec.json"] = "./spec.json".into();

    let mut contents = Vec::new();
    let mut serializer = Serializer::with_formatter(&mut contents, PrettyFormatter::with_indent(b"    "));
    package.serialize(&mut serializer).map_err(|source| Error::Json { path: path.clone(), source })?;
    file::write(&path, &format!("{}\n", String::from_utf8_lossy(&contents)))?;

    console::success(&format!("  Spec added at {}", target.display()));
    Ok(())
}

fn copy_examples(sdk: &Sdk, version: &str, directory: &Path, target: &Path) -> Result<()> {
    if version == "latest" {
        return Ok(());
    }
    let titles: Vec<&str> = match &sdk.doc_directories {
        Some(directories) => directories.keys().map(String::as_str).collect(),
        None => vec![""],
    };
    for title in titles {
        let path = if title.is_empty() { String::new() } else { format!("/{}", title.to_ascii_lowercase()) };
        let source = PathBuf::from(format!("{}/docs/examples{path}", directory.display()));
        if !source.is_dir() {
            console::warning(&format!("  No code examples found at: {}", source.display()));
            continue;
        }

        let destination = format!("{}{path}", target.display());
        fs::create_dir_all(&destination).map_err(|source| Error::File { path: PathBuf::from(&destination), source })?;
        copy(&source, target)?;
        let label = if title.is_empty() { String::new() } else { format!(" ({title})") };
        console::success(&format!("  Examples{label} copied to {destination}"));
    }
    Ok(())
}

fn summarize(pulls: &IndexMap<&str, IndexMap<&str, String>>) {
    if pulls.is_empty() {
        return;
    }
    console::log("");
    console::info("━━━ Pull Request Summary ━━━");
    for (platform, sdks) in pulls {
        console::log("");
        console::info(&format!("  {platform}:"));
        for (sdk, url) in sdks {
            console::log(&format!("    {sdk}: {url}"));
        }
    }
    console::log("");
}
