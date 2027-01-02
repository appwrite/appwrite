use std::io::Write;

use tempfile::NamedTempFile;

use crate::{
    Error, Result,
    config::Sdk,
    console,
    process::{execute, gh, read},
    text::trim,
};

/// Creates the GitHub release of an SDK, or shows it unless `commit` is set.
pub fn create(sdk: &Sdk, platform: &str, commit: bool) -> Result<()> {
    let version = sdk.version.as_str();
    console::info(&format!("━━━ {} SDK ({platform}, {version}) ━━━", sdk.name));

    let mut notes = notes(&sdk.read_changelog()?, version);
    if notes.is_empty() {
        notes = format!("Release version {version}");
    }
    let repository = sdk.repository();
    if repository == "/" {
        console::warning("  Not a releasable SDK, skipping");
        return Ok(());
    }

    let existing = read(&mut gh(&["release", "view", version, "--repo", &repository, "--json", "url", "--jq", ".url"]));
    if !existing.is_empty() {
        console::warning(&format!("  Release {version} already exists, skipping"));
        console::log(&format!("  {existing}"));
        return Ok(());
    }
    if let Some(tag) = released(&repository, &sdk.repo_branch) {
        console::warning(&format!("  Latest commit already released ({tag}), skipping"));
        return Ok(());
    }

    let previous = read(&mut gh(&[
        "release",
        "list",
        "--repo",
        &repository,
        "--limit",
        "1",
        "--json",
        "tagName",
        "--jq",
        ".[0].tagName",
    ]));
    let changes =
        if previous.is_empty() { format!("releases/tag/{version}") } else { format!("compare/{previous}...{version}") };
    let notes =
        format!("## What's Changed\n\n{notes}\n\n**Full Changelog**: https://github.com/{repository}/{changes}");
    let prerelease = is_prerelease(version);

    if !commit {
        console::info("  [DRY RUN] Would create release:");
        console::log(&format!("    Repository:       {repository}"));
        console::log(&format!("    Version:          {version}"));
        console::log(&format!("    Title:            {version}"));
        console::log(&format!("    Target Branch:    {}", sdk.repo_branch));
        console::log(&format!("    Prerelease:       {}", if prerelease { "yes" } else { "no" }));
        console::log(&format!("    Previous Version: {}", if previous.is_empty() { "N/A" } else { &previous }));
        console::log("    Release Notes:");
        console::log(&format!("    {}", notes.replace('\n', "\n    ")));
        return Ok(());
    }

    console::log(&format!("  Creating release {version}..."));
    let file = write(&notes)?;
    let mut command = gh(&["release", "create", version, "--repo", &repository, "--title", version, "--notes-file"]);
    command.arg(file.path()).args(["--target", &sdk.repo_branch]);
    if prerelease {
        command.arg("--prerelease");
    }
    let output = execute(&mut command);
    if !output.success {
        console::error(&format!("  Failed to create release: {}", output.text()));
        return Ok(());
    }
    console::success(&format!("  Release {version} created"));
    if let Some(url) = output.text().lines().find(|line| line.contains("https://github.com/")) {
        console::log(&format!("  {}", trim(url)));
    }
    Ok(())
}

/// The newest release, if it has the latest commit of the branch.
fn released(repository: &str, branch: &str) -> Option<String> {
    let latest = read(&mut gh(&["api", &format!("repos/{repository}/commits/{branch}"), "--jq", ".sha"]));
    if latest.is_empty() {
        return None;
    }
    let tag = read(&mut gh(&["api", &format!("repos/{repository}/releases"), "--jq", ".[0] | .tag_name"]));
    if tag.is_empty() {
        return None;
    }
    let commit = read(&mut gh(&["api", &format!("repos/{repository}/git/ref/tags/{tag}"), "--jq", ".object.sha"]));
    (commit == latest).then_some(tag)
}

fn write(notes: &str) -> Result<NamedTempFile> {
    let failed = |source| Error::File { path: std::env::temp_dir(), source };
    let mut file = tempfile::Builder::new().prefix("release_notes_").tempfile().map_err(failed)?;
    file.write_all(notes.as_bytes()).map_err(failed)?;
    Ok(file)
}

/// What a changelog says about a version, whose header is like `## 0.14.0`.
fn notes(changelog: &str, version: &str) -> String {
    let lines: Vec<&str> = changelog.split('\n').collect();
    let title = |index: usize| {
        let line = lines[index].strip_prefix('#')?;
        let title = line.strip_prefix('#').unwrap_or(line);
        let is_header = match title.chars().next() {
            Some(character) => matches!(character, ' ' | '\t' | '\r' | '\u{b}' | '\u{c}'),
            None => index + 1 < lines.len(),
        };
        is_header.then(|| trim(title))
    };

    let Some(start) = (0..lines.len()).find(|index| lines[*index].starts_with("##") && title(*index) == Some(version))
    else {
        return String::new();
    };
    let end = (start + 1..lines.len()).find(|index| title(*index).is_some()).unwrap_or(lines.len());
    trim(&lines[start + 1..end].join("\n")).to_owned()
}

fn is_prerelease(version: &str) -> bool {
    let Some((core, _)) = version.split_once('-') else { return false };
    let parts: Vec<&str> = core.strip_prefix('v').unwrap_or(core).split('.').collect();
    parts.len() == 3 && parts.iter().all(|part| is_number(part))
}

pub fn is_number(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}
