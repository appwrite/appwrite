//! Template tarball fetcher/unpacker and `utopia_vcs::smart_http` re-exports.
//!
//! All Git Smart HTTP (`upload-pack`, `receive-pack`), packfile v2 codec, and in-memory tree/commit
//! builders live in [`utopia_vcs::smart_http`]. This module adds GitHub codeload `.tar.gz` template
//! extraction with `rsync --safe-links --exclude .git` semantics.

use std::io::{Cursor, Read};

use flate2::read::GzDecoder;
use utopia_client::Client;
pub use utopia_vcs::smart_http::{
    FileEntry as TemplateFile, GitError, SmartHttpRemote, http_client, is_valid_directory, normalize_root_directory,
    push_files,
};

/// Downloads a public GitHub template tarball from `codeload.github.com` and extracts files
/// under `template_root_directory`, enforcing `--safe-links` and skipping `.git`.
pub async fn fetch_template_tarball(
    client: &Client,
    owner: &str,
    repository: &str,
    reference: &str,
    template_root_directory: &str,
) -> Result<Vec<TemplateFile>, GitError> {
    let root = normalize_root_directory(template_root_directory).map_err(|_| {
        GitError::InvalidPath("Template root directory must stay inside the template repository.".to_owned())
    })?;
    let encoded_ref = encode_git_ref_path(reference);
    let url = format!("https://codeload.github.com/{owner}/{repository}/tar.gz/{encoded_ref}");
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| GitError::Remote(format!("Unable to download template archive: {e}")))?;
    if !resp.status().is_success() {
        return Err(GitError::Remote(format!("Unable to clone template repository: HTTP {}", resp.status().as_u16())));
    }
    unpack_template_tar_gz(resp.body().as_ref(), &root, true)
}

/// Unpacks a `.tar.gz` archive in memory. When `strip_top_dir` is true (GitHub codeload archives),
/// strips the leading archive root folder before applying `root_directory`.
///
/// Mirrors `rsync -av --safe-links --exclude .git`:
/// - Skips `.git` anywhere in the path.
/// - Preserves executable bits (`0o100755` vs `0o100644`).
/// - Keeps symlinks only when their target resolves strictly inside `root_directory` (drops
///   escaping or absolute symlinks silently, just like `rsync --safe-links`).
pub fn unpack_template_tar_gz(
    gz_bytes: &[u8],
    root_directory: &str,
    strip_top_dir: bool,
) -> Result<Vec<TemplateFile>, GitError> {
    let root_segments: Vec<&str> = root_directory.split('/').filter(|s| !s.is_empty()).collect();
    let decoder = GzDecoder::new(Cursor::new(gz_bytes));
    let mut archive = tar::Archive::new(decoder);
    let entries = archive.entries().map_err(|e| GitError::Corrupt(format!("Invalid template archive: {e}")))?;

    let mut files = Vec::new();
    let mut saw_root = root_segments.is_empty();

    for entry in entries {
        let mut entry = entry.map_err(|e| GitError::Corrupt(format!("Corrupt tar entry: {e}")))?;
        let entry_type = entry.header().entry_type();
        let raw_path = entry
            .path()
            .map_err(|e| GitError::Corrupt(format!("Invalid tar entry path: {e}")))?
            .to_string_lossy()
            .into_owned();

        let mut parts: Vec<&str> = raw_path.split('/').filter(|s| !s.is_empty() && *s != ".").collect();
        if strip_top_dir {
            if parts.is_empty() {
                continue;
            }
            parts.remove(0);
        }
        if parts.iter().any(|s| *s == ".." || s.eq_ignore_ascii_case(".git")) {
            continue;
        }
        if !parts.starts_with(&root_segments) {
            continue;
        }
        saw_root = true;
        let rel: Vec<String> = parts[root_segments.len()..].iter().map(|s| (*s).to_owned()).collect();
        if rel.is_empty() {
            continue;
        }

        if entry_type.is_file() {
            let mode = entry.header().mode().unwrap_or(0o644);
            let git_mode = if (mode & 0o111) != 0 { 0o100755 } else { 0o100644 };
            let mut content = Vec::new();
            entry.read_to_end(&mut content).map_err(|e| GitError::Corrupt(format!("Failed reading tar file: {e}")))?;
            files.push(TemplateFile { path: rel, mode: git_mode, content });
        } else if entry_type.is_symlink() {
            let Ok(Some(target)) = entry.link_name() else { continue };
            let target_str = target.to_string_lossy();
            if is_safe_relative_symlink(&rel, &target_str) {
                files.push(TemplateFile { path: rel, mode: 0o120000, content: target_str.as_bytes().to_vec() });
            }
        }
    }

    if !saw_root {
        return Err(GitError::InvalidPath(format!("Root directory \"{root_directory}\" not found in the repository.")));
    }

    Ok(files)
}

/// Checks whether a symlink at `rel_path` pointing to `target` stays inside the tree root
/// (`rsync --safe-links` semantics).
fn is_safe_relative_symlink(rel_path: &[String], target: &str) -> bool {
    if target.is_empty() || target.starts_with('/') {
        return false;
    }
    let mut depth: isize = rel_path.len().saturating_sub(1) as isize;
    for seg in target.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => depth += 1,
        }
    }
    true
}

/// Encodes a git ref for URL path interpolation while keeping `/` intact (e.g. `feature/foo`).
fn encode_git_ref_path(reference: &str) -> String {
    let mut out = String::with_capacity(reference.len());
    for byte in reference.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(byte as char);
            }
            b => {
                out.push('%');
                out.push_str(&format!("{b:02X}"));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::GzEncoder;

    use super::*;

    fn make_tar_gz(entries: &[(&str, u32, &[u8], Option<&str>)]) -> Vec<u8> {
        let mut tar_buf = Vec::new();
        {
            let mut builder = tar::Builder::new(&mut tar_buf);
            for (path, mode, data, symlink) in entries {
                let mut header = tar::Header::new_gnu();
                header.set_mode(*mode);
                if let Some(target) = symlink {
                    header.set_entry_type(tar::EntryType::Symlink);
                    header.set_size(0);
                    builder.append_link(&mut header, path, target).unwrap();
                } else {
                    header.set_entry_type(tar::EntryType::Regular);
                    header.set_size(data.len() as u64);
                    builder.append_data(&mut header, path, *data).unwrap();
                }
            }
            builder.finish().unwrap();
        }
        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        gz.write_all(&tar_buf).unwrap();
        gz.finish().unwrap()
    }

    #[test]
    fn unpack_template_enforces_safe_links_and_excludes_git() {
        let archive = make_tar_gz(&[
            ("repo-main/tpl/index.js", 0o644, b"console.log(1);", None),
            ("repo-main/tpl/run.sh", 0o755, b"#!/bin/sh\necho hi", None),
            ("repo-main/tpl/.git/config", 0o644, b"secret", None),
            ("repo-main/tpl/sub/ok-link", 0o777, b"", Some("../index.js")),
            ("repo-main/tpl/sub/bad-escape", 0o777, b"", Some("../../outside")),
            ("repo-main/tpl/bad-abs", 0o777, b"", Some("/etc/passwd")),
            ("repo-main/other/ignored.txt", 0o644, b"nope", None),
        ]);

        let files = unpack_template_tar_gz(&archive, "tpl", true).unwrap();
        let names: Vec<(Vec<String>, u32)> = files.iter().map(|f| (f.path.clone(), f.mode)).collect();
        assert_eq!(
            names,
            vec![
                (vec!["index.js".into()], 0o100644),
                (vec!["run.sh".into()], 0o100755),
                (vec!["sub".into(), "ok-link".into()], 0o120000),
            ]
        );
    }
}
