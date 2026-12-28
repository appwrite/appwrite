//! Git Smart HTTP against a real `git`, over a local server.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use sha1::{Digest, Sha1};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;
use tokio::process::Command;
use utopia_vcs::smart_http::{
    FileEntry, GitError, ObjectMap, SmartHttpRemote, TreeEntry, create_branch, create_tag, decode_packfile,
    http_client, is_valid_directory, merge_files_into_tree, parse_tree, pkt_line, push_files, serialize_tree,
};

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
fn tree_sort_order_treats_directories_as_slash_suffixed() {
    let entries = vec![
        TreeEntry { mode: 0o040000, name: "foo".into(), oid: [1; 20] },
        TreeEntry { mode: 0o100644, name: "foo-bar".into(), oid: [2; 20] },
        TreeEntry { mode: 0o100644, name: "foo.txt".into(), oid: [3; 20] },
    ];
    let raw = serialize_tree(entries);
    let parsed = parse_tree(&raw).unwrap();
    let names: Vec<&str> = parsed.iter().map(|e| std::str::from_utf8(&e.name).unwrap()).collect();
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

/// A bare repository, served over Smart HTTP and removed when dropped.
struct Repository {
    dir: PathBuf,
    remote: SmartHttpRemote,
}

impl Repository {
    async fn create() -> Self {
        let dir = std::env::temp_dir().join(format!("utopia-vcs-{}", php_std::system::uniqid("", true)));
        std::fs::create_dir_all(&dir).unwrap();
        let url = start_git_http_server(Arc::new(dir.clone())).await;
        let repository = Repository { dir, remote: SmartHttpRemote { url, headers: vec![], secrets: vec![] } };
        repository.git(&["init", "--bare"], b"").await;
        repository.git(&["config", "uploadpack.allowFilter", "true"], b"").await;
        repository
    }

    /// What a `git` command in the repository prints, given `input`.
    async fn git(&self, args: &[&str], input: &[u8]) -> Vec<u8> {
        let mut child = Command::new("git")
            .arg("-C")
            .arg(&self.dir)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input).await.unwrap();
        let output = child.wait_with_output().await.unwrap();
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        output.stdout
    }

    /// The same, as trimmed text.
    async fn text(&self, args: &[&str]) -> String {
        String::from_utf8(self.git(args, b"").await).unwrap().trim().to_owned()
    }

    async fn push(&self, branch: &str, base: Option<&str>, root: &str, files: &[FileEntry]) -> String {
        push_files(&http_client(), &self.remote, branch, base, root, files, "Push", "Utopia", "vcs@utopia.dev")
            .await
            .unwrap()
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn file(path: &str, mode: u32, content: &[u8]) -> FileEntry {
    FileEntry { path: path.split('/').map(str::to_owned).collect(), mode, content: content.to_vec() }
}

#[tokio::test]
async fn pushes_branches_and_tags_that_git_accepts() {
    let repository = Repository::create().await;
    let remote = &repository.remote;
    let client = http_client();

    // Into an empty repository.
    let first = repository
        .push("main", None, "", &[file("README.md", 0o100644, b"keep me\n"), file("app/old.txt", 0o100644, b"v1\n")])
        .await;

    // Under a directory of a populated branch, whose files stay.
    let second = repository
        .push(
            "main",
            None,
            "functions/starter",
            &[file("src/main.js", 0o100644, b"export default 1;\n"), file("run.sh", 0o100755, b"#!/bin/sh\n")],
        )
        .await;
    assert_eq!(repository.text(&["rev-parse", "refs/heads/main"]).await, second);
    assert_eq!(repository.text(&["rev-parse", "refs/heads/main^"]).await, first);
    let tree = repository.text(&["ls-tree", "-r", "--format=%(objectmode) %(path)", "refs/heads/main"]).await;
    assert_eq!(
        tree.lines().collect::<Vec<_>>(),
        [
            "100644 README.md",
            "100644 app/old.txt",
            "100755 functions/starter/run.sh",
            "100644 functions/starter/src/main.js"
        ]
    );

    // Onto a new branch, forked from the fallback.
    let docs = repository.push("feat/docs", Some("main"), "", &[file("docs.md", 0o100644, b"hello\n")]).await;
    assert_eq!(repository.text(&["rev-parse", "refs/heads/feat/docs"]).await, docs);
    assert_eq!(repository.text(&["rev-parse", "refs/heads/feat/docs^"]).await, second);

    // Refs that carry no new commit.
    assert_eq!(create_branch(&client, remote, "release/v1", "main").await.unwrap(), second);
    assert_eq!(repository.text(&["rev-parse", "refs/heads/release/v1"]).await, second);
    for (tag, message, kind) in [("v1-light", "", "commit"), ("v1", "Release 1.0.0", "tag")] {
        let tagged = create_tag(&client, remote, tag, &second, message, "Utopia", "vcs@utopia.dev").await.unwrap();
        assert_eq!(tagged, second);
        assert_eq!(repository.text(&["cat-file", "-t", &format!("refs/tags/{tag}")]).await, kind);
        assert_eq!(repository.text(&["rev-parse", &format!("refs/tags/{tag}^{{commit}}")]).await, second);
    }
    assert!(repository.text(&["cat-file", "-p", "refs/tags/v1"]).await.ends_with("Release 1.0.0"));

    repository.git(&["fsck", "--full", "--strict"], b"").await;
}

/// Git takes any bytes as a filename or a message: a push beside them must
/// leave them as they are.
#[tokio::test]
async fn a_push_keeps_names_that_are_not_utf8() {
    let repository = Repository::create().await;
    let blob = String::from_utf8(repository.git(&["hash-object", "-w", "--stdin"], b"old\n").await).unwrap();
    let mut entry = format!("100644 blob {}\t", blob.trim()).into_bytes();
    entry.extend_from_slice(b"caf\xe9.txt\0");
    let tree = String::from_utf8(repository.git(&["mktree", "-z"], &entry).await).unwrap();
    let commit = repository.git(&["commit-tree", tree.trim()], b"ajout du caf\xe9\n").await;
    let commit = String::from_utf8(commit).unwrap();
    repository.git(&["update-ref", "refs/heads/main", commit.trim()], b"").await;

    repository.push("main", None, "", &[file("new.txt", 0o100644, b"new\n")]).await;

    let names = repository.git(&["ls-tree", "-z", "--name-only", "refs/heads/main"], b"").await;
    assert_eq!(names, b"caf\xe9.txt\0new.txt\0");
    assert_eq!(repository.text(&["rev-parse", "refs/heads/main^"]).await, commit.trim());
}

#[tokio::test]
async fn pushing_the_same_files_again_adds_no_commit() {
    let repository = Repository::create().await;
    let files = [file("src/main.js", 0o100644, b"export default 1;\n")];
    repository.push("main", None, "", &[file("README.md", 0o100644, b"hello\n")]).await;

    let first = repository.push("main", None, "app", &files).await;
    assert_eq!(repository.push("main", None, "app", &files).await, first);
    assert_eq!(repository.text(&["rev-list", "--count", "refs/heads/main"]).await, "2");
}

#[tokio::test]
async fn a_dot_in_the_root_directory_is_not_a_directory_of_its_own() {
    let repository = Repository::create().await;
    repository.push("main", None, "a/./b/.", &[file("i.js", 0o100644, b"1\n")]).await;

    assert_eq!(repository.text(&["ls-tree", "-r", "--name-only", "refs/heads/main"]).await, "a/b/i.js");
    repository.git(&["fsck", "--full", "--strict"], b"").await;
}

#[test]
fn a_file_git_would_not_check_out_is_refused() {
    for segment in ["", ".", "..", ".git", ".GIT", "a/b", "a\0b"] {
        let file = FileEntry { path: vec!["dir".to_owned(), segment.to_owned()], mode: 0o100644, content: vec![] };
        let merged = merge_files_into_tree(None, &ObjectMap::new(), "", &[file]);
        assert!(matches!(merged, Err(GitError::InvalidPath(_))), "{segment:?}");
    }
}

#[tokio::test]
async fn a_branch_name_cannot_add_to_the_push_command() {
    let repository = Repository::create().await;
    let files = [file("a", 0o100644, b"a")];
    for branch in ["a b", "a\0report-status", "a\nb"] {
        let pushed = push_files(&http_client(), &repository.remote, branch, None, "", &files, "Push", "U", "u@u").await;
        assert!(matches!(pushed, Err(GitError::InvalidPath(_))), "{branch:?}");
    }
    assert_eq!(repository.text(&["for-each-ref"]).await, "");
}

#[test]
fn credentials_are_not_printed() {
    let remote = SmartHttpRemote::from_url("https://git%40acme:pa%2Fss@git.test/a/b.git", vec![]);
    assert_eq!(remote.headers[0].1, format!("Basic {}", php_std::encoding::base64_encode(b"git@acme:pa/ss")));
    assert_eq!(format!("{remote:?}"), r#"SmartHttpRemote { url: "https://git.test/a/b.git", .. }"#);
}

/// A pack of one or more entries, each its header bytes and what follows them deflated.
fn pack(entries: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut pack = b"PACK\0\0\0\x02".to_vec();
    pack.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    for (header, data) in entries {
        pack.extend_from_slice(header);
        let mut deflated = ZlibEncoder::new(Vec::new(), Compression::fast());
        deflated.write_all(data).unwrap();
        pack.extend_from_slice(&deflated.finish().unwrap());
    }
    let checksum = Sha1::digest(&pack);
    pack.extend_from_slice(&checksum);
    pack
}

#[test]
fn a_delta_is_applied_to_its_base() {
    // Blob "abc", then a delta on it: copy two bytes from offset 1, insert "d".
    let blob: (&[u8], &[u8]) = (&[0x33], b"abc");
    let distance = pack(&[blob]).len() - 32;
    let objects = decode_packfile(&pack(&[blob, (&[0x67, distance as u8], b"\x03\x03\x91\x01\x02\x01d")])).unwrap();
    assert!(objects.values().any(|(_, data)| data == b"bcd"));
    assert_eq!(objects.len(), 2);
}

#[test]
fn a_malformed_pack_is_an_error() {
    let blob: (&[u8], &[u8]) = (&[0x33], b"abc");
    let distance = (pack(&[blob]).len() - 32) as u8;
    let packs = [
        ("a delta that ends in a copy", pack(&[blob, (&[0x63, distance], b"\x03\x03\x91")])),
        ("a copy past the base", pack(&[blob, (&[0x65, distance], b"\x03\x03\x91\x02\x09")])),
        ("an insert past the delta", pack(&[blob, (&[0x64, distance], b"\x03\x03\x09a")])),
        ("a delta on nothing", pack(&[(&[0x63, 5], b"\x03\x03\x91")])),
        ("a delta of an endless size", pack(&[blob, (&[0x6c, distance], &[0xff; 12])])),
        ("an object of 2^46 bytes", pack(&[(&[0xb0, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01], b"")])),
        ("an object of an endless size", pack(&[(&[0xff; 16], b"")])),
        ("an object over its size", pack(&[(&[0x31], &[0; 100_000])])),
        ("an object under its size", pack(&[(&[0x3f], b"abc")])),
        ("a missing entry", pack(&[(&[], b"")])),
    ];
    for (name, pack) in packs {
        assert!(matches!(decode_packfile(&pack), Err(GitError::Corrupt(_))), "{name}");
    }
}

#[test]
fn a_pack_that_unpacks_to_too_much_is_refused() {
    // 64 KiB, and a delta of a few bytes for each time it is copied.
    let base = vec![0; 0x10000];
    let blob: (&[u8], &[u8]) = (&[0xb0, 0x80, 0x20], &base);
    let distance = pack(&[blob]).len() - 32;
    let unpack = |copies: usize| {
        let mut delta = varint(base.len());
        delta.extend(varint(copies * base.len()));
        delta.extend(std::iter::repeat_n(0x80, copies));
        let mut header = vec![0xe0 | (delta.len() & 0x0f) as u8];
        header.extend(varint(delta.len() >> 4));
        header.extend([0x80 | ((distance >> 7) - 1) as u8, (distance & 0x7f) as u8]);
        decode_packfile(&pack(&[blob, (&header, &delta)]))
    };

    assert_eq!(unpack(16).unwrap().len(), 2);
    assert!(matches!(unpack(9_000), Err(GitError::Corrupt(message)) if message.contains("unpacks to more than")));
}

/// A size as a pack writes it: seven bits a byte, the lowest first.
fn varint(mut size: usize) -> Vec<u8> {
    let mut out = Vec::new();
    while size > 0x7f {
        out.push(0x80 | (size & 0x7f) as u8);
        size >>= 7;
    }
    out.push(size as u8);
    out
}
