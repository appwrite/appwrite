//! Template tarball fetcher/unpacker and `utopia_vcs::smart_http` re-exports.
//!
//! All Git Smart HTTP (`upload-pack`, `receive-pack`), packfile v2 codec, and in-memory tree/commit
//! builders live in [`utopia_vcs::smart_http`]. This module adds GitHub codeload `.tar.gz` template
//! extraction with `rsync --safe-links --exclude .git` semantics.

use std::io::{Cursor, Read};

use flate2::read::GzDecoder;
use utopia_client::Client;
pub use utopia_vcs::smart_http::{
    FileEntry as TemplateFile, GitError, ObjectKind, SmartHttpRemote, TreeEntry, ZERO_OID, create_branch, create_tag,
    http_client, is_valid_directory, normalize_root_directory, parse_tree, pkt_line, push_files, serialize_tree,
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

/// Pushes template files under `root_directory` onto `branch` via [`utopia_vcs::smart_http::push_files`].
#[allow(clippy::too_many_arguments)]
pub async fn push_template_commit(
    client: &Client,
    remote: &SmartHttpRemote,
    branch: &str,
    root_directory: &str,
    template_files: &[TemplateFile],
    commit_message: &str,
    author_name: &str,
    author_email: &str,
) -> Result<String, GitError> {
    push_files(client, remote, branch, None, root_directory, template_files, commit_message, author_name, author_email)
        .await
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::Path;
    use std::process::Stdio;
    use std::sync::Arc;

    use flate2::Compression;
    use flate2::write::GzEncoder;
    use http_body_util::{BodyExt, Full};
    use hyper::body::Bytes;
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use hyper::{Request, Response, StatusCode};
    use hyper_util::rt::TokioIo;
    use tokio::io::AsyncWriteExt;
    use tokio::net::TcpListener;
    use tokio::process::Command;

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
    fn directory_validator_blocks_escapes_git_and_control_chars() {
        assert!(is_valid_directory(""));
        assert!(is_valid_directory("functions/hello"));
        assert!(is_valid_directory("./nested/dir"));
        assert!(!is_valid_directory("../escape"));
        assert!(!is_valid_directory("a/../b"));
        assert!(!is_valid_directory(".git/hooks"));
        assert!(!is_valid_directory("foo/.GIT"));
        assert!(!is_valid_directory("bad\npath"));
        assert!(!is_valid_directory("bad\x00path"));
        assert!(!is_valid_directory("bad\x7fpath"));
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

    #[test]
    fn tree_sort_order_treats_directories_as_slash_suffixed() {
        let entries = vec![
            TreeEntry { mode: 0o040000, name: "foo".into(), oid: [1; 20] },
            TreeEntry { mode: 0o100644, name: "foo-bar".into(), oid: [2; 20] },
            TreeEntry { mode: 0o100644, name: "foo.txt".into(), oid: [3; 20] },
        ];
        let raw = serialize_tree(entries);
        let parsed = parse_tree(&raw).unwrap();
        let names: Vec<&str> = parsed.iter().map(|e| e.name.as_str()).collect();
        // '-' (0x2d) < '.' (0x2e) < '/' (0x2f)
        assert_eq!(names, vec!["foo-bar", "foo.txt", "foo"]);
    }

    /// Spawns a local Smart HTTP server backed by real `git upload-pack --stateless-rpc` and
    /// `git receive-pack --stateless-rpc` over a bare repository, proving our pure-Rust Smart HTTP
    /// client produces 100% real-Git-verified commits, branches, and tags.
    async fn start_git_http_server(repo_dir: Arc<std::path::PathBuf>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else { break };
                let repo_dir = repo_dir.clone();
                tokio::spawn(async move {
                    let svc = service_fn(move |req: Request<hyper::body::Incoming>| {
                        let repo_dir = repo_dir.clone();
                        async move { handle_git_http(req, &repo_dir).await }
                    });
                    let _ = http1::Builder::new().serve_connection(TokioIo::new(stream), svc).await;
                });
            }
        });
        format!("http://{addr}/repo.git")
    }

    async fn handle_git_http(
        req: Request<hyper::body::Incoming>,
        repo_dir: &Path,
    ) -> Result<Response<Full<Bytes>>, std::convert::Infallible> {
        let path = req.uri().path().to_owned();
        let query = req.uri().query().unwrap_or("").to_owned();
        let body = req.into_body().collect().await.unwrap().to_bytes();

        if path.ends_with("/info/refs") {
            let service = query.strip_prefix("service=").unwrap_or("");
            let subcmd = service.strip_prefix("git-").unwrap_or("");
            let output = Command::new("git")
                .args([subcmd, "--stateless-rpc", "--advertise-refs"])
                .arg(repo_dir)
                .output()
                .await
                .unwrap();
            let mut resp_bytes = pkt_line(format!("# service={service}\n").as_bytes());
            resp_bytes.extend_from_slice(b"0000");
            resp_bytes.extend_from_slice(&output.stdout);
            return Ok(Response::builder()
                .status(StatusCode::OK)
                .header("content-type", format!("application/x-{service}-advertisement"))
                .body(Full::new(Bytes::from(resp_bytes)))
                .unwrap());
        }

        let subcmd = if path.ends_with("/git-upload-pack") {
            "upload-pack"
        } else if path.ends_with("/git-receive-pack") {
            "receive-pack"
        } else {
            return Ok(Response::builder().status(StatusCode::NOT_FOUND).body(Full::new(Bytes::new())).unwrap());
        };

        let mut child = Command::new("git")
            .args([subcmd, "--stateless-rpc"])
            .arg(repo_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        {
            let mut stdin = child.stdin.take().unwrap();
            stdin.write_all(&body).await.unwrap();
        }
        let output = child.wait_with_output().await.unwrap();
        Ok(Response::builder()
            .status(StatusCode::OK)
            .header("content-type", format!("application/x-git-{subcmd}-result"))
            .body(Full::new(Bytes::from(output.stdout)))
            .unwrap())
    }

    #[tokio::test]
    async fn smart_http_push_branch_and_tags_pass_git_fsck() {
        let tmp = std::env::temp_dir().join(format!("appwrite-smart-http-test-{}", php_std::system::uniqid("", true)));
        std::fs::create_dir_all(&tmp).unwrap();
        let init = Command::new("git").args(["init", "--bare"]).arg(&tmp).output().await.unwrap();
        assert!(init.status.success());
        let cfg = Command::new("git")
            .arg("-C")
            .arg(&tmp)
            .args(["config", "uploadpack.allowFilter", "true"])
            .output()
            .await
            .unwrap();
        assert!(cfg.status.success());

        let url = start_git_http_server(Arc::new(tmp.clone())).await;
        let client = http_client();
        let remote = SmartHttpRemote { url, headers: vec![], secrets: vec![] };

        // 1. Push initial commit into a completely empty repository.
        let initial = vec![
            TemplateFile { path: vec!["README.md".into()], mode: 0o100644, content: b"keep me\n".to_vec() },
            TemplateFile { path: vec!["app".into(), "old.txt".into()], mode: 0o100644, content: b"v1\n".to_vec() },
        ];
        let sha1 = push_template_commit(
            &client,
            &remote,
            "main",
            "",
            &initial,
            "Initial commit",
            "Appwrite",
            "team@appwrite.io",
        )
        .await
        .unwrap();
        assert_eq!(sha1.len(), 40);

        // 2. Push a template into `functions/starter` on the populated branch, preserving README.md and app/old.txt!
        let tpl = vec![
            TemplateFile {
                path: vec!["src".into(), "main.js".into()],
                mode: 0o100644,
                content: b"export default () => {};\n".to_vec(),
            },
            TemplateFile { path: vec!["run.sh".into()], mode: 0o100755, content: b"#!/bin/sh\n".to_vec() },
        ];
        let sha2 = push_template_commit(
            &client,
            &remote,
            "main",
            "functions/starter",
            &tpl,
            "Create starter function",
            "Appwrite",
            "team@appwrite.io",
        )
        .await
        .unwrap();
        assert_eq!(sha2.len(), 40);
        assert_ne!(sha1, sha2);

        // 3. Push a file onto a brand-new branch forked from `main` via fallback_base_branch.
        let extra = vec![TemplateFile { path: vec!["docs.md".into()], mode: 0o100644, content: b"hello\n".to_vec() }];
        let sha3 = push_files(
            &client,
            &remote,
            "feat/docs",
            Some("main"),
            "",
            &extra,
            "Add docs",
            "Utopia VCS",
            "vcs@utopia.dev",
        )
        .await
        .unwrap();
        assert_ne!(sha3, sha2);

        // 4. Create a branch pointing at `main` (zero-object ref update).
        let branch_sha = create_branch(&client, &remote, "release/v1", "main").await.unwrap();
        assert_eq!(branch_sha, sha2);

        // 5. Create both a lightweight tag and an annotated tag.
        let lw_sha =
            create_tag(&client, &remote, "v1.0.0-light", &sha2, "", "Utopia VCS", "vcs@utopia.dev").await.unwrap();
        assert_eq!(lw_sha, sha2);

        let ann_sha = create_tag(&client, &remote, "v1.0.0", &sha2, "Release 1.0.0", "Utopia VCS", "vcs@utopia.dev")
            .await
            .unwrap();
        assert_eq!(ann_sha, sha2);

        // Verify everything with real `git fsck --full --strict`, `git ls-tree`, `git rev-parse`, and `git cat-file`!
        let fsck = Command::new("git").arg("-C").arg(&tmp).args(["fsck", "--full", "--strict"]).output().await.unwrap();
        assert!(fsck.status.success(), "git fsck failed: {}", String::from_utf8_lossy(&fsck.stderr));

        let ls =
            Command::new("git").arg("-C").arg(&tmp).args(["ls-tree", "-r", "refs/heads/main"]).output().await.unwrap();
        let tree_listing = String::from_utf8_lossy(&ls.stdout);
        assert!(tree_listing.contains("100644 blob") && tree_listing.contains("\tREADME.md"), "{tree_listing}");
        assert!(tree_listing.contains("\tapp/old.txt"), "{tree_listing}");
        assert!(tree_listing.contains("\tfunctions/starter/src/main.js"), "{tree_listing}");
        assert!(
            tree_listing.contains("100755 blob") && tree_listing.contains("\tfunctions/starter/run.sh"),
            "{tree_listing}"
        );

        let parent =
            Command::new("git").arg("-C").arg(&tmp).args(["rev-parse", "refs/heads/main^"]).output().await.unwrap();
        assert_eq!(String::from_utf8_lossy(&parent.stdout).trim(), sha1);

        let feat_parent = Command::new("git")
            .arg("-C")
            .arg(&tmp)
            .args(["rev-parse", "refs/heads/feat/docs^"])
            .output()
            .await
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&feat_parent.stdout).trim(), sha2);

        let rel_tip = Command::new("git")
            .arg("-C")
            .arg(&tmp)
            .args(["rev-parse", "refs/heads/release/v1"])
            .output()
            .await
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&rel_tip.stdout).trim(), sha2);

        let lw_tip = Command::new("git")
            .arg("-C")
            .arg(&tmp)
            .args(["rev-parse", "refs/tags/v1.0.0-light"])
            .output()
            .await
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&lw_tip.stdout).trim(), sha2);

        let ann_target = Command::new("git")
            .arg("-C")
            .arg(&tmp)
            .args(["rev-parse", "refs/tags/v1.0.0^{commit}"])
            .output()
            .await
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&ann_target.stdout).trim(), sha2);

        let ann_type = Command::new("git")
            .arg("-C")
            .arg(&tmp)
            .args(["cat-file", "-t", "refs/tags/v1.0.0"])
            .output()
            .await
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&ann_type.stdout).trim(), "tag");

        let ann_body = Command::new("git")
            .arg("-C")
            .arg(&tmp)
            .args(["cat-file", "-p", "refs/tags/v1.0.0"])
            .output()
            .await
            .unwrap();
        assert!(String::from_utf8_lossy(&ann_body.stdout).contains("Release 1.0.0"));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
