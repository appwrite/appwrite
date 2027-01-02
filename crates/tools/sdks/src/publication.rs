use std::{fs, path::Path};

use crate::{
    Error, Result,
    config::Sdk,
    console,
    git::Git,
    process::{copy, execute, gh, read, remove},
    release::is_number,
};

/// Pushes an SDK to its repository. Returns whether a pull request can follow.
pub fn push(sdk: &Sdk, target: &Path, source: &Path, message: &str) -> bool {
    console::log("  Preparing git repository...");
    if let Err(error) = try_push(sdk, target, source, message) {
        console::warning(&format!("  Git push failed: {error}"));
        return false;
    }
    true
}

fn try_push(sdk: &Sdk, target: &Path, source: &Path, message: &str) -> Result<()> {
    let (branch, base) = (sdk.git_branch.as_str(), sdk.repo_branch.as_str());
    remove(target);
    fs::create_dir_all(target).map_err(|source| Error::File { path: target.to_owned(), source })?;

    let git = Git::new(target);
    git.run(&["init", "--end-of-options", &target.display().to_string()])?;
    git.run(&["config", "core.ignorecase", "false"])?;
    git.run(&["config", "pull.rebase", "false"])?;
    git.run(&["config", "advice.defaultBranchName", "false"])?;
    git.run(&["remote", "add", "--end-of-options", "origin", &sdk.git_url])?;

    let fetch = |branch: &str| git.run(&["fetch", "origin", "--quiet", "--no-tags", "--depth", "1", branch]);
    let exists = fetch(branch).is_ok();
    if exists {
        // A squash merge leaves the branch diverged from the base. Starting from the base with the
        // branch as a second parent keeps the push a fast-forward, which protected branches allow.
        fetch(base)?;
        git.run(&["checkout", "-f", "-B", branch, "FETCH_HEAD"])?;
        let origin = format!("origin/{branch}");
        git.run(&["merge", "--quiet", "-s", "ours", "--allow-unrelated-histories", "--no-edit", &origin])?;
    } else {
        if fetch(base).and_then(|_| git.run(&["checkout", "-f", base])).is_err() {
            git.run(&["checkout", "-b", base])?;
        }
        git.run(&["checkout", "-b", branch])?;
    }

    // Everything but the workflows of the repository is replaced by what was generated.
    let _ = git.run(&["rm", "-rf", "--cached", "."]);
    let _ = git.run(&["clean", "-fdx", "-e", ".git", "-e", ".github"]);
    copy(&source.join("."), target)?;

    git.run(&["add", "--all"])?;
    git.run(&["update-index", "-q", "--refresh"])?;
    if git.run(&["status", "--porcelain"])?.is_empty() {
        console::log("  No changes to commit, SDK is up to date");
        if !exists {
            return Ok(());
        }
    } else {
        git.run(&["commit", "-m", message])?;
    }

    git.run(&["push", "-u", "origin", branch, "--quiet"])?;
    console::success(&format!("  Pushed to {}", sdk.git_url));
    Ok(())
}

/// Opens the pull request of an SDK, or updates the one that is open. Returns
/// its address.
pub fn open(sdk: &Sdk, target: &Path) -> Option<String> {
    let title = format!("feat: {} SDK update for version {}", sdk.name, sdk.version);
    let body = format!("This PR contains updates to the {} SDK for version {}.", sdk.name, sdk.version);
    let repository = sdk.repository();
    console::log("  Creating pull request...");

    let mut command = gh(&["pr", "create", "--repo", &repository, "--title", &title, "--body", &body]);
    command.args(["--base", &sdk.repo_branch, "--head", &sdk.git_branch]).current_dir(target);
    let output = execute(&mut command);
    let text = output.text();
    if output.success {
        console::success("  Pull request created");
        return text.lines().map(crate::text::trim).find(|line| line.starts_with("https://")).map(str::to_owned);
    }
    if !text.contains("already exists") {
        console::error(&format!("  Failed to create pull request: {text}"));
        return None;
    }
    update(&repository, &sdk.git_branch, &title, &body, text.lines().find_map(address))
}

/// The address of a pull request in a line of an error.
fn address(line: &str) -> Option<String> {
    let line = &line[line.find("https://github.com/")?..];
    let url = line.split([' ', '\t']).next()?.trim_end_matches(['.', ',', ';', ':', ')']);
    is_number(url.rsplit_once("/pull/")?.1).then(|| url.to_owned())
}

fn update(repository: &str, branch: &str, title: &str, body: &str, address: Option<String>) -> Option<String> {
    console::log("  Pull request already exists, updating...");

    let (number, url) = match address {
        Some(url) => (url.rsplit('/').next().unwrap_or_default().to_owned(), url),
        None => {
            let query = ".[0] | (.number|tostring) + \" \" + .url";
            let arguments =
                ["pr", "list", "--repo", repository, "--head", branch, "--json", "number,url", "--jq", query];
            let found = read(&mut gh(&arguments));
            let (number, url) = found.split_once(' ').unwrap_or((&found, ""));
            (number.to_owned(), url.to_owned())
        }
    };
    if number.is_empty() {
        console::error(&format!("  Failed to find existing PR for branch {branch}"));
        return None;
    }

    let output = execute(&mut gh(&[
        "api",
        "--method",
        "PATCH",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        "X-GitHub-Api-Version: 2022-11-28",
        &format!("/repos/{repository}/pulls/{number}"),
        "-f",
        &format!("title={title}"),
        "-f",
        &format!("body={body}"),
    ]));
    if !output.success {
        console::error(&format!("  Failed to update pull request: {}", output.text()));
        return None;
    }
    console::success("  Pull request updated");
    (!url.is_empty()).then_some(url)
}
