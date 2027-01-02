//! Besides the options of every command, `specs` takes:
//!
//! - `--renderer`: the server whose `specs` command prints a document
//!   (default: `/usr/local/bin/appwrite-rust`)
//! - `--unpublished`: the platforms, separated by commas, that the pull request
//!   leaves out

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

use serde::de::IgnoredAny;

use crate::{
    Error, Result,
    config::{self, Config},
    console, file,
    git::Git,
    options::Options,
    process::{copy, execute, gh, remove},
};

const RENDERER: &str = "/usr/local/bin/appwrite-rust";
const REPOSITORY: &str = "appwrite/specs";
const REPOSITORY_URL: &str = "git@github.com:appwrite/specs.git";

/// A document that was written, with its platform unless it holds all of them.
struct Document<'a> {
    platform: Option<&'a str>,
    path: PathBuf,
}

pub fn run(options: &Options) -> Result<ExitCode> {
    let version = options.text("version", 16)?.unwrap_or_else(|| "latest".to_owned());
    let mocks = options.choice("mode", &["normal", "mocks"])? == Some("mocks");
    let git = options.choice("git", &["yes", "no"])?;
    let message = options.text("message", 256)?;
    let branch = options.text("branch", 256)?.unwrap_or_else(|| "main".to_owned());
    let root = config::root(options)?;
    let config = Config::load(&root, options)?;
    let platforms = config.platforms();

    let push = match git {
        Some(git) => git == "yes",
        None => console::confirm("Should we push specs to the appwrite/specs repo? (yes/no)") == "yes",
    };
    let message = match message {
        None if push => console::confirm("Please enter your commit message:"),
        message => message.unwrap_or_default(),
    };
    if push && message.is_empty() {
        return Err(Error::Message("The commit message cannot be empty".to_owned()));
    }

    let directory = root.join("app/config/specs");
    fs::create_dir_all(&directory)
        .map_err(|_| Error::Message(format!("Failed to create specs directory: {}", directory.display())))?;

    let renderer = options.get("renderer").unwrap_or(RENDERER);
    let name = if mocks { "mocks" } else { &version };
    let mut documents = Vec::new();
    for platform in platforms.iter().copied().map(Some).chain([None]) {
        let Some(contents) = render(renderer, platform, mocks) else {
            console::error("Spec generation failed: Rust specification rendering failed");
            return Ok(ExitCode::FAILURE);
        };
        let suffix = platform.map(|platform| format!("-{platform}")).unwrap_or_default();
        let path = directory.join(format!("open-api3-{name}{suffix}.json"));
        file::write(&path, &contents)?;
        console::success(&format!("Saved {}spec file: {}", if mocks { "mocks " } else { "" }, path.display()));
        documents.push(Document { platform, path });
    }

    if push {
        let unpublished: Vec<&str> = options.get("unpublished").unwrap_or_default().split(',').collect();
        let published = |platform: &str| !unpublished.contains(&platform);
        documents.retain(|document| document.platform.is_none_or(published));
        let publication = Publication {
            root: &root,
            version: &version,
            name,
            message: &message,
            base: &branch,
            documents: &documents,
            platforms: platforms.into_iter().filter(|platform| published(platform)).collect(),
        };
        let target = root.join("app/sdks/git/specs/");
        let published = publication.publish(options, &target);
        remove(&target);
        let url = published?;
        console::success(&format!("Removed temp directory '{}'", target.display()));
        if !url.is_empty() {
            console::log("");
            console::log("Pull Request Summary");
            console::log(&format!("Specs PR: {url}"));
            console::log("");
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// The document of a platform, or of all of them.
fn render(renderer: &str, platform: Option<&str>, mocks: bool) -> Option<String> {
    let preview = env::var("_APP_SDK_PREVIEW").is_ok_and(|preview| preview == "enabled");
    let mode = match (mocks, preview) {
        (true, _) => "mocks",
        (false, true) => "preview",
        (false, false) => "normal",
    };
    let mut command = Command::new(renderer);
    command.args(["specs", &format!("--mode={mode}")]);
    if let Some(platform) = platform {
        command.arg(format!("--platform={platform}"));
    }
    let output = execute(&mut command);
    let valid =
        output.success && output.stdout.starts_with('{') && serde_json::from_str::<IgnoredAny>(&output.stdout).is_ok();
    valid.then_some(output.stdout)
}

/// What a pull request of the specs repository gets.
struct Publication<'a> {
    root: &'a Path,
    version: &'a str,
    /// The directory of the documents.
    name: &'a str,
    message: &'a str,
    /// The branch that the pull request targets.
    base: &'a str,
    documents: &'a [Document<'a>],
    platforms: Vec<&'a str>,
}

impl Publication<'_> {
    /// Pushes the documents and examples. Returns the address of the pull request.
    fn publish(&self, options: &Options, target: &Path) -> Result<String> {
        let (version, name) = (self.version, self.name);
        let branch = format!("feat-{version}-specs");
        console::info(&format!("Cloning {REPOSITORY} into {}...", target.display()));
        remove(target);
        create(target)?;
        let git = Git::new(target);
        self.clone(&git, &branch)?;

        create(&target.join("specs").join(name))?;
        for document in self.documents {
            let file = document.path.file_name().unwrap_or_default().display();
            copy(&document.path, &target.join(format!("specs/{name}/{file}")))?;
            console::success(&format!("Copied spec file to repo: specs/{name}/{file}"));
        }

        console::info(&format!("Regenerating SDK examples for version {version}..."));
        let output = execute(&mut self.sdks(options)?);
        if output.success {
            console::success(&format!("Regenerated SDK examples for version {version}"));
        } else {
            console::warning(&format!("SDK examples generation returned non-zero exit code: {}", output.code));
            console::warning(&output.text());
        }
        self.copy_examples(target)?;

        git.run(&["add", "-A"])?;
        if git.run(&["status", "--porcelain"])?.is_empty() {
            console::log("No changes to commit, specs are up to date");
        } else {
            git.run(&["commit", "-m", self.message])?;
            git.run(&["push", "-u", "origin", &branch])?;
            console::success(&format!("Pushed specs to {REPOSITORY} on branch {branch}"));
        }

        Ok(self.open(target, &branch))
    }

    /// Checks out the branch, which is pushed first when it is new.
    fn clone(&self, git: &Git, branch: &str) -> Result<()> {
        git.run(&["init"])?;
        git.run(&["config", "core.ignorecase", "false"])?;
        git.run(&["config", "pull.rebase", "false"])?;
        git.run(&["remote", "add", "origin", REPOSITORY_URL])?;
        git.run(&["fetch", "origin"])?;
        git.run(&["checkout", "-f", self.base]).or_else(|_| git.run(&["checkout", "-b", self.base]))?;
        git.run(&["pull", "origin", self.base])?;
        git.run(&["checkout", "-f", branch]).or_else(|_| git.run(&["checkout", "-b", branch]))?;
        git.run(&["fetch", "origin", branch]).or_else(|_| git.run(&["push", "-u", "origin", branch]))?;
        git.run(&["reset", "--hard", &format!("origin/{branch}")])?;
        Ok(())
    }

    /// The command that generates the examples of every SDK.
    fn sdks(&self, options: &Options) -> Result<Command> {
        let program =
            env::current_exe().map_err(|source| Error::File { path: PathBuf::from("/proc/self/exe"), source })?;
        let mut command = Command::new(program);
        command.args(["sdks", "--platform=*", "--sdk=*", "--git=no", "--mode=examples"]);
        command.arg(format!("--version={}", self.version)).arg(format!("--root={}", self.root.display()));
        if let Some(overlay) = options.get("overlay") {
            command.arg(format!("--overlay={overlay}"));
        }
        Ok(command)
    }

    fn copy_examples(&self, target: &Path) -> Result<()> {
        let version = self.version;
        let source = self.root.join("docs/examples").join(version);
        let Ok(entries) = fs::read_dir(&source) else {
            console::warning(&format!("No SDK examples found at: {}. Skipping examples copy.", source.display()));
            return Ok(());
        };
        let mut folders: Vec<PathBuf> =
            entries.filter_map(|entry| Some(entry.ok()?.path())).filter(|path| path.is_dir()).collect();
        folders.sort();

        let destination = target.join("examples").join(version);
        create(&destination)?;
        for folder in folders {
            let name = folder.file_name().unwrap_or_default().to_string_lossy();
            let platform = name.split('-').next().unwrap_or_default();
            if !self.platforms.contains(&platform) {
                console::info(&format!("Skipping SDK examples for platform '{platform}': examples/{version}/{name}"));
                continue;
            }
            copy(&folder, &destination)?;
            console::success(&format!("Copied SDK examples to repo: examples/{version}/{name}"));
        }
        Ok(())
    }

    /// Opens the pull request. Returns its address, or what went wrong.
    fn open(&self, target: &Path, branch: &str) -> String {
        let version = self.version;
        let title = format!("feat: API specs update for version {version}");
        let body = format!("This PR contains API specification updates and SDK examples for version {version}.");
        let mut command = gh(&["pr", "create", "--repo", REPOSITORY, "--title", &title, "--body", &body]);
        let text = execute(command.args(["--base", self.base, "--head", branch]).current_dir(target)).text();
        if !text.contains("already exists") {
            return text;
        }
        console::warning(&format!("PR already exists for branch {branch}"));
        let mut command = gh(&["pr", "view", "--repo", REPOSITORY, "--json", "url", "-q", ".url"]);
        execute(command.current_dir(target)).text()
    }
}

fn create(directory: &Path) -> Result<()> {
    fs::create_dir_all(directory).map_err(|source| Error::File { path: directory.to_owned(), source })
}
