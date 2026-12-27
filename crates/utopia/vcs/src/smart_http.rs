//! Pure-Rust Git Smart HTTP client (`upload-pack` + `receive-pack`), packfile v2 reader/writer,
//! and in-memory Git tree/commit/tag builder.
//!
//! Pure-Rust Git protocol implementation so every `utopia-vcs` write operation
//! (`create_file`, `create_branch`, `create_tag`, and template-into-repo pushes) runs inside
//! `distroless/static` with zero subprocesses.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::io::Write;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use flate2::write::ZlibEncoder;
use flate2::{Compression, Decompress, FlushDecompress, Status};
use sha1::{Digest, Sha1};
use thiserror::Error;
use utopia_client::{Client, Method, RequestBuilder};

/// Zero SHA-1 OID used by Git Smart HTTP for absent refs (empty repo / new branch or tag).
pub const ZERO_OID: [u8; 20] = [0u8; 20];

/// The most bytes a remote's response, or the objects unpacked from it, may take. A remote without
/// partial clones sends every file of the branch.
const MAX_PACK_SIZE: usize = 512 * 1024 * 1024;

/// Git object types as encoded in packfile v2 headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectKind {
    /// Commit object (`commit`).
    Commit,
    /// Tree object (`tree`).
    Tree,
    /// Blob object (`blob`).
    Blob,
    /// Annotated tag object (`tag`).
    Tag,
}

impl ObjectKind {
    fn tag_str(self) -> &'static str {
        match self {
            Self::Commit => "commit",
            Self::Tree => "tree",
            Self::Blob => "blob",
            Self::Tag => "tag",
        }
    }

    fn pack_type(self) -> u8 {
        match self {
            Self::Commit => 1,
            Self::Tree => 2,
            Self::Blob => 3,
            Self::Tag => 4,
        }
    }
}

/// Decoded Git objects keyed by 20-byte SHA-1 OID.
pub type ObjectMap = HashMap<[u8; 20], (ObjectKind, Vec<u8>)>;
/// A newly constructed Git object ready for packfile encoding.
pub type RawObject = (ObjectKind, Vec<u8>);

/// Errors returned by pure-Rust Git Smart HTTP operations.
#[derive(Debug, Error)]
pub enum GitError {
    /// User-facing validation error (e.g. path escapes repository).
    #[error("{0}")]
    InvalidPath(String),
    /// Remote HTTP or Git protocol failure.
    #[error("{0}")]
    Remote(String),
    /// Corrupt Git object or packfile.
    #[error("{0}")]
    Corrupt(String),
}

/// Validates a repository-relative directory path (exact parity with `Appwrite\Vcs\Validator\Directory`).
///
/// Rejects ASCII control characters (`0..=31`, `127`), `..` segments, and `.git` (case-insensitive).
pub fn is_valid_directory(value: &str) -> bool {
    if value.bytes().any(|b| b <= 31 || b == 127) {
        return false;
    }
    for segment in value.split('/') {
        if segment == ".." || segment.eq_ignore_ascii_case(".git") {
            return false;
        }
    }
    true
}

/// Whether a tree entry may have this name: Git refuses to check out the others.
fn is_valid_segment(segment: &str) -> bool {
    !matches!(segment, "" | "." | "..")
        && !segment.eq_ignore_ascii_case(".git")
        && !segment.bytes().any(|b| b == b'/' || b == 0)
}

/// Normalizes a validated repository-relative root directory (`ltrim(ltrim(rtrim($dir, '/'), '.'), '/')`).
pub fn normalize_root_directory(raw: &str) -> Result<String, GitError> {
    if !is_valid_directory(raw) {
        return Err(GitError::InvalidPath("Root directory must stay inside the repository.".to_owned()));
    }
    let s = raw.trim_end_matches('/');
    let s = s.trim_start_matches('.');
    let s = s.trim_start_matches('/');
    Ok(s.to_owned())
}

/// A file entry to merge into a Git tree (regular file, executable, or safe symlink).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    /// Repository-relative path segments. One that is empty, `.`, `..` or `.git`, or holds a `/` or
    /// a NUL byte, is refused by [`merge_files_into_tree`].
    pub path: Vec<String>,
    /// Git mode: `0o100644` (regular), `0o100755` (executable), or `0o120000` (symlink).
    pub mode: u32,
    /// Raw file bytes (or symlink target bytes for mode `0o120000`).
    pub content: Vec<u8>,
}

/// Credentials & headers for a Git Smart HTTP remote.
#[derive(Clone)]
pub struct SmartHttpRemote {
    /// Base repository URL without trailing slash or inline userinfo.
    pub url: String,
    /// Optional HTTP headers (e.g. `Authorization: Basic ...` or `Bearer ...`).
    pub headers: Vec<(String, String)>,
    /// Sensitive strings scrubbed from error messages before surfacing.
    pub secrets: Vec<String>,
}

impl fmt::Debug for SmartHttpRemote {
    /// The headers and secrets are credentials: neither is printed.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmartHttpRemote").field("url", &self.url).finish_non_exhaustive()
    }
}

impl SmartHttpRemote {
    /// Builds a `SmartHttpRemote` from a clean URL and Basic auth credentials (scrubbing both the
    /// raw password and the encoded header token from any error messages).
    pub fn basic_auth(url: impl Into<String>, user: &str, pass: &str) -> Self {
        let mut headers = Vec::new();
        let mut secrets = Vec::new();
        if !pass.is_empty() {
            secrets.push(pass.to_owned());
            let encoded = STANDARD.encode(format!("{user}:{pass}"));
            secrets.push(encoded.clone());
            headers.push(("Authorization".to_owned(), format!("Basic {encoded}")));
        }
        Self { url: url.into(), headers, secrets }
    }

    /// Builds a `SmartHttpRemote` from a raw clone URL (extracting any inline `user:pass@` into an
    /// `Authorization: Basic` header and converting `entire://` to `https://`) plus extra headers.
    pub fn from_url(raw_url: &str, extra_headers: Vec<(String, String)>) -> Self {
        let mut headers = extra_headers;
        let mut secrets = Vec::new();
        for (_, v) in &headers {
            if let Some(tok) = v.strip_prefix("Bearer ").or_else(|| v.strip_prefix("Basic ")) {
                secrets.push(tok.to_owned());
            }
        }
        let normalized = match raw_url.strip_prefix("entire://") {
            Some(rest) => format!("https://{rest}"),
            None => raw_url.to_owned(),
        };
        let (clean_url, basic) = split_url_userinfo(&normalized);
        if let Some((user, pass)) = basic {
            // A token may stand alone, as the user.
            secrets.push(if pass.is_empty() { user.clone() } else { pass.clone() });
            let encoded = STANDARD.encode(format!("{user}:{pass}"));
            secrets.push(encoded.clone());
            headers.push(("Authorization".to_owned(), format!("Basic {encoded}")));
        }
        Self { url: clean_url, headers, secrets }
    }

    fn scrub(&self, message: String) -> String {
        let mut out = message;
        for secret in &self.secrets {
            if !secret.is_empty() {
                out = out.replace(secret, "[REDACTED]");
            }
        }
        out
    }
}

/// Builds a `utopia_client::Client` suitable for Git Smart HTTP and archive transfers.
pub fn http_client() -> Client {
    http_client_with_tls(false)
}

/// Builds a `utopia_client::Client` suitable for Git Smart HTTP, optionally allowing self-signed
/// TLS certificates.
pub fn http_client_with_tls(self_signed: bool) -> Client {
    Client::new()
        .with_ssl_verification(!self_signed)
        .with_follow_redirects(true)
        .with_max_redirects(10)
        .with_timeout(Duration::from_secs(300))
}

/// Computes the canonical Git SHA-1 object ID (`"<kind> <len>\0<data>"`).
pub fn hash_object(kind: ObjectKind, data: &[u8]) -> [u8; 20] {
    let mut hasher = Sha1::new();
    hasher.update(kind.tag_str().as_bytes());
    hasher.update(b" ");
    hasher.update(data.len().to_string().as_bytes());
    hasher.update(b"\0");
    hasher.update(data);
    hasher.finalize().into()
}

/// A parsed entry inside a Git tree object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeEntry {
    /// Git mode (`0o040000`, `0o100644`, `0o100755`, `0o120000`).
    pub mode: u32,
    /// Entry filename: any bytes but NUL and `/`, UTF-8 or not.
    pub name: Vec<u8>,
    /// 20-byte SHA-1 OID.
    pub oid: [u8; 20],
}

impl TreeEntry {
    /// Whether this entry is a subtree (directory).
    pub fn is_tree(&self) -> bool {
        self.mode == 0o040000
    }

    /// Git sorts tree entries by raw bytes, with directory names sorted as if followed by `'/'`.
    fn sort_key(&self) -> Vec<u8> {
        let mut key = self.name.clone();
        if self.is_tree() {
            key.push(b'/');
        }
        key
    }
}

/// Parses a raw Git tree object body into entries.
pub fn parse_tree(data: &[u8]) -> Result<Vec<TreeEntry>, GitError> {
    let mut entries = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let sp = data[i..]
            .iter()
            .position(|&b| b == b' ')
            .ok_or_else(|| GitError::Corrupt("Malformed git tree entry (missing space)".to_owned()))?;
        let mode_str = std::str::from_utf8(&data[i..i + sp])
            .map_err(|_| GitError::Corrupt("Malformed git tree mode".to_owned()))?;
        let mode = u32::from_str_radix(mode_str, 8)
            .map_err(|_| GitError::Corrupt(format!("Invalid octal mode in git tree: {mode_str}")))?;
        i += sp + 1;

        let nul = data[i..]
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| GitError::Corrupt("Malformed git tree entry (missing NUL)".to_owned()))?;
        let name = data[i..i + nul].to_vec();
        i += nul + 1;

        if i + 20 > data.len() {
            return Err(GitError::Corrupt("Truncated OID in git tree".to_owned()));
        }
        let mut oid = [0u8; 20];
        oid.copy_from_slice(&data[i..i + 20]);
        i += 20;

        entries.push(TreeEntry { mode, name, oid });
    }
    Ok(entries)
}

/// Serializes tree entries into canonical sorted Git tree bytes.
pub fn serialize_tree(mut entries: Vec<TreeEntry>) -> Vec<u8> {
    entries.sort_by_key(TreeEntry::sort_key);
    let mut out = Vec::new();
    for entry in entries {
        let mode_str = format!("{:o}", entry.mode);
        out.extend_from_slice(mode_str.as_bytes());
        out.push(b' ');
        out.extend_from_slice(&entry.name);
        out.push(0);
        out.extend_from_slice(&entry.oid);
    }
    out
}

/// Extracts the 20-byte root tree OID from a raw Git commit object body.
pub fn parse_commit_tree(commit_data: &[u8]) -> Result<[u8; 20], GitError> {
    // Only the header is read: an author or message may be in another encoding.
    for line in commit_data.split(|&b| b == b'\n') {
        if let Some(oid) = line.strip_prefix(b"tree ") {
            return decode_oid(String::from_utf8_lossy(oid).trim());
        }
        if line.is_empty() {
            break;
        }
    }
    Err(GitError::Corrupt("Commit object missing tree header".to_owned()))
}

/// Builds a canonical Git commit object body.
pub fn build_commit_body(
    tree_oid: [u8; 20],
    parent_oid: Option<[u8; 20]>,
    author_name: &str,
    author_email: &str,
    timestamp_secs: u64,
    message: &str,
) -> Vec<u8> {
    let mut body = String::new();
    body.push_str(&format!("tree {}\n", hex::encode(tree_oid)));
    if let Some(parent) = parent_oid {
        body.push_str(&format!("parent {}\n", hex::encode(parent)));
    }
    body.push_str(&format!("author {author_name} <{author_email}> {timestamp_secs} +0000\n"));
    body.push_str(&format!("committer {author_name} <{author_email}> {timestamp_secs} +0000\n\n"));
    body.push_str(message);
    if !message.ends_with('\n') {
        body.push('\n');
    }
    body.into_bytes()
}

/// Builds a canonical Git annotated tag object body.
pub fn build_tag_body(
    target_oid: [u8; 20],
    tag_name: &str,
    tagger_name: &str,
    tagger_email: &str,
    timestamp_secs: u64,
    message: &str,
) -> Vec<u8> {
    let mut body = format!(
        "object {}\ntype commit\ntag {tag_name}\ntagger {tagger_name} <{tagger_email}> {timestamp_secs} +0000\n\n{message}",
        hex::encode(target_oid),
    );
    if !body.ends_with('\n') {
        body.push('\n');
    }
    body.into_bytes()
}

enum MergeNode {
    Existing { mode: u32, oid: [u8; 20] },
    NewBlob { mode: u32, data: Vec<u8> },
    Dir(BTreeMap<Vec<u8>, MergeNode>),
}

/// Merges `files` under `root_directory` into an optional existing root tree (`existing_tree_oid`
/// resolved through `existing_objects`), returning `(new_root_tree_oid, new_objects)`.
pub fn merge_files_into_tree(
    existing_tree_oid: Option<[u8; 20]>,
    existing_objects: &ObjectMap,
    root_directory: &str,
    files: &[FileEntry],
) -> Result<([u8; 20], Vec<RawObject>), GitError> {
    let mut root = match existing_tree_oid {
        Some(oid) => load_tree_node(oid, existing_objects)?,
        None => MergeNode::Dir(BTreeMap::new()),
    };

    let prefix: Vec<String> =
        root_directory.split('/').filter(|s| !matches!(*s, "" | ".")).map(str::to_owned).collect();

    for file in files {
        let mut full_path = prefix.clone();
        full_path.extend(file.path.iter().cloned());
        if let Some(segment) = full_path.iter().find(|segment| !is_valid_segment(segment)) {
            return Err(GitError::InvalidPath(format!("Invalid path segment: {segment:?}")));
        }
        insert_file(&mut root, &full_path, file.mode, file.content.clone(), existing_objects)?;
    }

    let mut new_objects: Vec<RawObject> = Vec::new();
    let mut seen_oids: HashMap<[u8; 20], ()> = HashMap::new();
    let new_root_oid = materialize_node(&root, &mut new_objects, &mut seen_oids);
    Ok((new_root_oid, new_objects))
}

fn load_tree_node(oid: [u8; 20], existing: &ObjectMap) -> Result<MergeNode, GitError> {
    let Some((ObjectKind::Tree, raw)) = existing.get(&oid) else {
        return Err(GitError::Corrupt(format!("Missing tree object {} in fetched pack", hex::encode(oid))));
    };
    let mut map = BTreeMap::new();
    for entry in parse_tree(raw)? {
        map.insert(entry.name, MergeNode::Existing { mode: entry.mode, oid: entry.oid });
    }
    Ok(MergeNode::Dir(map))
}

fn insert_file(
    node: &mut MergeNode,
    path: &[String],
    mode: u32,
    content: Vec<u8>,
    existing: &ObjectMap,
) -> Result<(), GitError> {
    let Some((first, rest)) = path.split_first() else {
        return Ok(());
    };
    let MergeNode::Dir(children) = node else {
        return Err(GitError::InvalidPath("Path conflict between file and directory".to_owned()));
    };
    if rest.is_empty() {
        children.insert(first.clone().into_bytes(), MergeNode::NewBlob { mode, data: content });
        return Ok(());
    }
    let child = match children.remove(first.as_bytes()) {
        Some(MergeNode::Dir(sub)) => MergeNode::Dir(sub),
        Some(MergeNode::Existing { mode: 0o040000, oid }) => load_tree_node(oid, existing)?,
        _ => MergeNode::Dir(BTreeMap::new()),
    };
    let child = children.entry(first.clone().into_bytes()).or_insert(child);
    insert_file(child, rest, mode, content, existing)
}

fn materialize_node(node: &MergeNode, out: &mut Vec<RawObject>, seen: &mut HashMap<[u8; 20], ()>) -> [u8; 20] {
    match node {
        MergeNode::Existing { oid, .. } => *oid,
        MergeNode::NewBlob { data, .. } => {
            let oid = hash_object(ObjectKind::Blob, data);
            if seen.insert(oid, ()).is_none() {
                out.push((ObjectKind::Blob, data.clone()));
            }
            oid
        }
        MergeNode::Dir(children) => {
            let mut entries = Vec::with_capacity(children.len());
            for (name, child) in children {
                let (mode, oid) = match child {
                    MergeNode::Existing { mode, oid } => (*mode, *oid),
                    MergeNode::NewBlob { mode, .. } => (*mode, materialize_node(child, out, seen)),
                    MergeNode::Dir(_) => (0o040000, materialize_node(child, out, seen)),
                };
                entries.push(TreeEntry { mode, name: name.clone(), oid });
            }
            let raw = serialize_tree(entries);
            let oid = hash_object(ObjectKind::Tree, &raw);
            if seen.insert(oid, ()).is_none() {
                out.push((ObjectKind::Tree, raw));
            }
            oid
        }
    }
}

/// Encodes a single Git pkt-line (`4` lowercase hex digits length + payload).
pub fn pkt_line(payload: &[u8]) -> Vec<u8> {
    let total = payload.len() + 4;
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(format!("{total:04x}").as_bytes());
    out.extend_from_slice(payload);
    out
}

/// Parses Git pkt-lines from `buf`. `None` elements represent flush (`0000`) packets.
pub fn parse_pkt_lines(mut buf: &[u8]) -> Result<Vec<Option<&[u8]>>, GitError> {
    let mut lines = Vec::new();
    while !buf.is_empty() {
        if buf.len() < 4 {
            return Err(GitError::Remote("Truncated git pkt-line header".to_owned()));
        }
        let len_str =
            std::str::from_utf8(&buf[..4]).map_err(|_| GitError::Remote("Invalid git pkt-line length".to_owned()))?;
        let len = usize::from_str_radix(len_str, 16)
            .map_err(|_| GitError::Remote(format!("Invalid git pkt-line length: {len_str}")))?;
        buf = &buf[4..];
        if len == 0 {
            lines.push(None);
            continue;
        }
        if len == 1 || len == 2 {
            continue;
        }
        if len < 4 || buf.len() < len - 4 {
            return Err(GitError::Remote("Truncated git pkt-line body".to_owned()));
        }
        let body = &buf[..len - 4];
        buf = &buf[len - 4..];
        lines.push(Some(body));
    }
    Ok(lines)
}

/// Builds a Git v2 packfile containing `objects` (zlib-compressed, with SHA-1 trailer).
pub fn encode_packfile(objects: &[RawObject]) -> Result<Vec<u8>, GitError> {
    let mut pack = Vec::new();
    pack.extend_from_slice(b"PACK");
    pack.extend_from_slice(&2u32.to_be_bytes());
    pack.extend_from_slice(&(objects.len() as u32).to_be_bytes());

    for (kind, data) in objects {
        let mut size = data.len();
        let mut first = (kind.pack_type() << 4) | ((size & 0x0f) as u8);
        size >>= 4;
        if size > 0 {
            first |= 0x80;
        }
        pack.push(first);
        while size > 0 {
            let mut byte = (size & 0x7f) as u8;
            size >>= 7;
            if size > 0 {
                byte |= 0x80;
            }
            pack.push(byte);
        }
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(data).map_err(|e| GitError::Corrupt(format!("zlib encode failed: {e}")))?;
        let compressed = encoder.finish().map_err(|e| GitError::Corrupt(format!("zlib finish failed: {e}")))?;
        pack.extend_from_slice(&compressed);
    }

    let trailer: [u8; 20] = Sha1::digest(&pack).into();
    pack.extend_from_slice(&trailer);
    Ok(pack)
}

/// Decodes a Git v2 packfile into a map of `oid -> (ObjectKind, raw_bytes)`, resolving both
/// `OBJ_OFS_DELTA` and `OBJ_REF_DELTA`.
pub fn decode_packfile(pack: &[u8]) -> Result<ObjectMap, GitError> {
    if pack.len() < 32 || &pack[..4] != b"PACK" {
        return Err(GitError::Corrupt("Invalid packfile header".to_owned()));
    }
    let version = u32::from_be_bytes([pack[4], pack[5], pack[6], pack[7]]);
    if version != 2 && version != 3 {
        return Err(GitError::Corrupt(format!("Unsupported packfile version {version}")));
    }
    let count = u32::from_be_bytes([pack[8], pack[9], pack[10], pack[11]]) as usize;
    let body = &pack[..pack.len() - 20];
    let expected_sha = &pack[pack.len() - 20..];
    let actual_sha: [u8; 20] = Sha1::digest(body).into();
    if actual_sha != expected_sha {
        return Err(GitError::Corrupt("Packfile SHA-1 checksum mismatch".to_owned()));
    }

    let mut pos = 12usize;
    let mut unpacked = 0usize;
    let mut offsets: HashMap<usize, [u8; 20]> = HashMap::new();
    let mut objects: ObjectMap = HashMap::new();
    let mut pending_ref_deltas: Vec<([u8; 20], Vec<u8>)> = Vec::new();

    for _ in 0..count {
        let entry_offset = pos;
        let mut byte = next_byte(body, &mut pos)?;
        let obj_type = (byte >> 4) & 0x07;
        let mut size = (byte & 0x0f) as usize;
        let mut shift = 4;
        while (byte & 0x80) != 0 {
            byte = next_byte(body, &mut pos)?;
            size |= size_bits(byte, shift)?;
            shift += 7;
        }

        let base = match obj_type {
            1..=4 => None,
            6 => {
                let mut byte = next_byte(body, &mut pos)?;
                let mut distance = (byte & 0x7f) as usize;
                while (byte & 0x80) != 0 {
                    byte = next_byte(body, &mut pos)?;
                    distance = distance
                        .checked_add(1)
                        .and_then(|d| d.checked_mul(128))
                        .ok_or_else(|| GitError::Corrupt("OFS_DELTA overflow".to_owned()))?
                        | (byte & 0x7f) as usize;
                }
                let oid = entry_offset.checked_sub(distance).and_then(|offset| offsets.get(&offset));
                Some(*oid.ok_or_else(|| GitError::Corrupt("Missing OFS_DELTA base object".to_owned()))?)
            }
            7 => {
                let oid = body.get(pos..pos + 20).and_then(|oid| oid.try_into().ok());
                pos += 20;
                Some(oid.ok_or_else(|| GitError::Corrupt("Truncated REF_DELTA base OID".to_owned()))?)
            }
            other => return Err(GitError::Corrupt(format!("Unknown packfile object type {other}"))),
        };

        reserve(&mut unpacked, size)?;
        let (data, consumed) = zlib_decompress_one(&body[pos..], size)?;
        pos += consumed;
        let object = match base {
            None => {
                let kind = match obj_type {
                    1 => ObjectKind::Commit,
                    2 => ObjectKind::Tree,
                    3 => ObjectKind::Blob,
                    _ => ObjectKind::Tag,
                };
                (kind, data)
            }
            Some(oid) => match objects.get(&oid) {
                Some((kind, base)) => (*kind, apply_git_delta(base, &data, &mut unpacked)?),
                None => {
                    pending_ref_deltas.push((oid, data));
                    continue;
                }
            },
        };
        let oid = hash_object(object.0, &object.1);
        offsets.insert(entry_offset, oid);
        objects.insert(oid, object);
    }

    while !pending_ref_deltas.is_empty() {
        let before = pending_ref_deltas.len();
        let mut remaining = Vec::new();
        for (base_oid, delta) in pending_ref_deltas {
            if let Some((kind, base)) = objects.get(&base_oid) {
                let object = (*kind, apply_git_delta(base, &delta, &mut unpacked)?);
                objects.insert(hash_object(object.0, &object.1), object);
            } else {
                remaining.push((base_oid, delta));
            }
        }
        if remaining.len() == before {
            return Err(GitError::Corrupt("Unresolved REF_DELTA in packfile".to_owned()));
        }
        pending_ref_deltas = remaining;
    }

    Ok(objects)
}

/// The byte at `pos`, which moves past it.
fn next_byte(data: &[u8], pos: &mut usize) -> Result<u8, GitError> {
    let byte = data.get(*pos).ok_or_else(|| GitError::Corrupt("Unexpected EOF in packfile".to_owned()))?;
    *pos += 1;
    Ok(*byte)
}

/// The seven bits a byte adds to a size. No object is large enough to need the ones refused.
fn size_bits(byte: u8, shift: u32) -> Result<usize, GitError> {
    if shift >= usize::BITS - 7 {
        return Err(GitError::Corrupt("Packfile object size overflow".to_owned()));
    }
    Ok(((byte & 0x7f) as usize) << shift)
}

/// Counts `size` more bytes about to be unpacked.
fn reserve(unpacked: &mut usize, size: usize) -> Result<(), GitError> {
    *unpacked = unpacked.saturating_add(size);
    if *unpacked > MAX_PACK_SIZE {
        return Err(GitError::Corrupt(format!("Packfile unpacks to more than {MAX_PACK_SIZE} bytes")));
    }
    Ok(())
}

/// Inflates the zlib stream `input` starts with, and how many bytes it took. The stream must hold
/// the size its header declared.
fn zlib_decompress_one(input: &[u8], expected_size: usize) -> Result<(Vec<u8>, usize), GitError> {
    let mut decomp = Decompress::new(true);
    let mut out = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let before_in = decomp.total_in() as usize;
        let before_out = decomp.total_out() as usize;
        let status = decomp
            .decompress(&input[before_in..], &mut chunk, FlushDecompress::None)
            .map_err(|e| GitError::Corrupt(format!("zlib decode failed: {e}")))?;
        let produced = (decomp.total_out() as usize) - before_out;
        out.extend_from_slice(&chunk[..produced]);
        let ended = matches!(status, Status::StreamEnd);
        if out.len() > expected_size || (ended && out.len() != expected_size) {
            return Err(GitError::Corrupt("Packfile object size mismatch".to_owned()));
        }
        if ended {
            return Ok((out, decomp.total_in() as usize));
        }
        if (decomp.total_in() as usize) >= input.len() && produced == 0 {
            return Err(GitError::Corrupt("Truncated zlib stream in packfile".to_owned()));
        }
    }
}

fn apply_git_delta(base: &[u8], delta: &[u8], unpacked: &mut usize) -> Result<Vec<u8>, GitError> {
    let mut i = 0usize;
    let read_size = |i: &mut usize| -> Result<usize, GitError> {
        let mut size = 0usize;
        let mut shift = 0;
        loop {
            let byte = next_byte(delta, i)?;
            size |= size_bits(byte, shift)?;
            if (byte & 0x80) == 0 {
                return Ok(size);
            }
            shift += 7;
        }
    };
    if read_size(&mut i)? != base.len() {
        return Err(GitError::Corrupt("Delta base size mismatch".to_owned()));
    }
    let result_size = read_size(&mut i)?;
    reserve(unpacked, result_size)?;
    let mut out = Vec::new();
    while i < delta.len() {
        let cmd = next_byte(delta, &mut i)?;
        let copied = if (cmd & 0x80) != 0 {
            let mut offset = 0usize;
            let mut size = 0usize;
            for bit in 0..4 {
                if (cmd & (1 << bit)) != 0 {
                    offset |= (next_byte(delta, &mut i)? as usize) << (8 * bit);
                }
            }
            for bit in 0..3 {
                if (cmd & (0x10 << bit)) != 0 {
                    size |= (next_byte(delta, &mut i)? as usize) << (8 * bit);
                }
            }
            if size == 0 {
                size = 0x10000;
            }
            base.get(offset..offset + size)
        } else if cmd > 0 {
            let start = i;
            i += cmd as usize;
            delta.get(start..i)
        } else {
            return Err(GitError::Corrupt("Invalid delta opcode 0".to_owned()));
        };
        out.extend_from_slice(copied.ok_or_else(|| GitError::Corrupt("Delta out of bounds".to_owned()))?);
        if out.len() > result_size {
            break;
        }
    }
    if out.len() != result_size {
        return Err(GitError::Corrupt("Delta output size mismatch".to_owned()));
    }
    Ok(out)
}

/// Discovered refs and server capabilities from `GET /info/refs?service=...`.
#[derive(Debug, Clone)]
pub struct DiscoveredRefs {
    /// Ref name (`refs/heads/main`, ...) -> 20-byte OID.
    pub refs: HashMap<String, [u8; 20]>,
    /// Server-advertised capabilities.
    pub capabilities: Vec<String>,
}

/// Commits and pushes `files` under `root_directory` onto `branch` over Git Smart HTTP.
///
/// When `fallback_base_branch` is provided and `branch` does not yet exist on the remote, the new
/// commit inherits `fallback_base_branch`'s tree and parent commit (creating `branch` from it).
/// Returns the new commit SHA (40 lowercase hex chars), or the branch's own when it already holds
/// the files, so pushing again after a lost response adds no second commit.
#[expect(clippy::too_many_arguments, reason = "the arguments of the PHP method")]
pub async fn push_files(
    client: &Client,
    remote: &SmartHttpRemote,
    branch: &str,
    fallback_base_branch: Option<&str>,
    root_directory: &str,
    files: &[FileEntry],
    commit_message: &str,
    author_name: &str,
    author_email: &str,
) -> Result<String, GitError> {
    let root_dir = normalize_root_directory(root_directory)?;
    let ref_name = format!("refs/heads/{branch}");

    let receive_refs = discover_refs(client, remote, "git-receive-pack").await?;
    let old_oid = receive_refs.refs.get(&ref_name).copied().unwrap_or(ZERO_OID);
    let base_oid = if old_oid != ZERO_OID {
        old_oid
    } else if let Some(fb) = fallback_base_branch {
        receive_refs.refs.get(&format!("refs/heads/{fb}")).copied().unwrap_or(ZERO_OID)
    } else {
        ZERO_OID
    };

    let (existing_tree_oid, existing_objects) = if base_oid != ZERO_OID {
        let upload_refs = discover_refs(client, remote, "git-upload-pack").await?;
        let supports_filter = upload_refs.capabilities.iter().any(|c| c == "filter");
        let pack = fetch_shallow_pack(client, remote, base_oid, supports_filter).await?;
        let objects = decode_packfile(&pack)?;
        let Some((ObjectKind::Commit, commit_bytes)) = objects.get(&base_oid) else {
            return Err(GitError::Corrupt(format!("Fetched pack did not contain commit {}", hex::encode(base_oid))));
        };
        let tree_oid = parse_commit_tree(commit_bytes)?;
        (Some(tree_oid), objects)
    } else {
        (None, HashMap::new())
    };

    let (new_tree_oid, mut new_objects) =
        merge_files_into_tree(existing_tree_oid, &existing_objects, &root_dir, files)?;
    if old_oid != ZERO_OID && existing_tree_oid == Some(new_tree_oid) {
        return Ok(hex::encode(old_oid));
    }

    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let parent = (base_oid != ZERO_OID).then_some(base_oid);
    let commit_body = build_commit_body(new_tree_oid, parent, author_name, author_email, now, commit_message);
    let new_commit_oid = hash_object(ObjectKind::Commit, &commit_body);
    new_objects.push((ObjectKind::Commit, commit_body));

    let pack = encode_packfile(&new_objects)?;
    receive_pack(client, remote, &ref_name, old_oid, new_commit_oid, &pack).await?;

    Ok(hex::encode(new_commit_oid))
}

/// Creates branch `new_branch` pointing at `old_branch`'s tip over Git Smart HTTP (zero objects
/// transferred, only the ref update). Returns the 40-char commit SHA.
pub async fn create_branch(
    client: &Client,
    remote: &SmartHttpRemote,
    new_branch: &str,
    old_branch: &str,
) -> Result<String, GitError> {
    let refs = discover_refs(client, remote, "git-receive-pack").await?;
    let source_ref = format!("refs/heads/{old_branch}");
    let target_oid = refs
        .refs
        .get(&source_ref)
        .copied()
        .ok_or_else(|| GitError::Remote(format!("Branch '{old_branch}' was not found on remote")))?;

    let new_ref = format!("refs/heads/{new_branch}");
    let empty_pack = encode_packfile(&[])?;
    receive_pack(client, remote, &new_ref, ZERO_OID, target_oid, &empty_pack).await?;
    Ok(hex::encode(target_oid))
}

/// Creates a lightweight (when `message` is empty) or annotated tag `tag_name` pointing at
/// `target` (40-char SHA or branch name) over Git Smart HTTP. Returns the tagged commit SHA.
pub async fn create_tag(
    client: &Client,
    remote: &SmartHttpRemote,
    tag_name: &str,
    target: &str,
    message: &str,
    tagger_name: &str,
    tagger_email: &str,
) -> Result<String, GitError> {
    let target_oid = if let Ok(oid) = decode_oid(target) {
        oid
    } else {
        let refs = discover_refs(client, remote, "git-receive-pack").await?;
        refs.refs
            .get(&format!("refs/heads/{target}"))
            .or_else(|| refs.refs.get(target))
            .copied()
            .ok_or_else(|| GitError::Remote(format!("Tag target '{target}' not found on remote")))?
    };

    let tag_ref = format!("refs/tags/{tag_name}");
    if message.is_empty() {
        let empty_pack = encode_packfile(&[])?;
        receive_pack(client, remote, &tag_ref, ZERO_OID, target_oid, &empty_pack).await?;
    } else {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let body = build_tag_body(target_oid, tag_name, tagger_name, tagger_email, now, message);
        let tag_oid = hash_object(ObjectKind::Tag, &body);
        let pack = encode_packfile(&[(ObjectKind::Tag, body)])?;
        receive_pack(client, remote, &tag_ref, ZERO_OID, tag_oid, &pack).await?;
    }
    Ok(hex::encode(target_oid))
}

/// Sends a request, giving up on a response over [`MAX_PACK_SIZE`]. `action` starts the message of
/// a failure to get one.
async fn send(remote: &SmartHttpRemote, request: RequestBuilder<'_>, action: &str) -> Result<(u16, Vec<u8>), GitError> {
    let mut request = request.header("user-agent", "git/2.47.0");
    for (name, value) in &remote.headers {
        request = request.header(name.as_str(), value.as_str());
    }
    let mut body = Vec::new();
    let response = request
        .stream(|chunk| {
            if body.len() + chunk.len() > MAX_PACK_SIZE {
                return Err(format!("the response is over {MAX_PACK_SIZE} bytes").into());
            }
            body.extend_from_slice(&chunk);
            Ok(())
        })
        .await
        .map_err(|e| GitError::Remote(remote.scrub(format!("{action}: {e}"))))?;
    Ok((response.status().as_u16(), body))
}

/// The reason a remote gives in an `ERR` packet.
fn remote_error(line: &[u8]) -> Option<String> {
    line.strip_prefix(b"ERR ").map(|message| String::from_utf8_lossy(message).trim().to_owned())
}

pub(crate) async fn discover_refs(
    client: &Client,
    remote: &SmartHttpRemote,
    service: &str,
) -> Result<DiscoveredRefs, GitError> {
    let base = remote.url.trim_end_matches('/');
    let url = format!("{base}/info/refs?service={service}");
    let (status, body) = send(remote, client.request(Method::GET, &url), "Unable to contact git remote").await?;
    if status == 401 || status == 403 || status == 404 {
        return Err(GitError::Remote(remote.scrub(format!("Git remote returned HTTP {status}"))));
    }
    if !(200..300).contains(&status) {
        return Err(GitError::Remote(remote.scrub(format!("Git info/refs ({service}) failed with HTTP {status}"))));
    }

    let lines = parse_pkt_lines(&body)?;
    let mut refs = HashMap::new();
    let mut capabilities = Vec::new();
    let mut first_ref = true;

    for line in lines.into_iter().flatten() {
        if line.starts_with(b"# service=") {
            continue;
        }
        if let Some(message) = remote_error(line) {
            return Err(GitError::Remote(remote.scrub(format!("Unable to read git refs: {message}"))));
        }
        let line = line.strip_suffix(b"\n").unwrap_or(line);
        let (ref_part, caps_part) = match line.iter().position(|&b| b == 0) {
            Some(nul) => (&line[..nul], Some(&line[nul + 1..])),
            None => (line, None),
        };
        if first_ref {
            first_ref = false;
            if let Some(caps) = caps_part {
                capabilities = String::from_utf8_lossy(caps).split_whitespace().map(str::to_owned).collect();
            }
        }
        let ref_str = String::from_utf8_lossy(ref_part);
        let Some((hex_oid, name)) = ref_str.split_once(' ') else { continue };
        if name == "capabilities^{}" {
            continue;
        }
        if let Ok(oid) = decode_oid(hex_oid) {
            refs.insert(name.to_owned(), oid);
        }
    }

    Ok(DiscoveredRefs { refs, capabilities })
}

async fn fetch_shallow_pack(
    client: &Client,
    remote: &SmartHttpRemote,
    want_oid: [u8; 20],
    supports_filter: bool,
) -> Result<Vec<u8>, GitError> {
    let base = remote.url.trim_end_matches('/');
    let url = format!("{base}/git-upload-pack");
    let mut caps = "side-band-64k ofs-delta".to_owned();
    if supports_filter {
        caps.push_str(" filter");
    }
    let mut body = Vec::new();
    body.extend_from_slice(&pkt_line(format!("want {} {caps}\n", hex::encode(want_oid)).as_bytes()));
    if supports_filter {
        body.extend_from_slice(&pkt_line(b"filter blob:none\n"));
    }
    body.extend_from_slice(&pkt_line(b"deepen 1\n"));
    body.extend_from_slice(b"0000");
    body.extend_from_slice(&pkt_line(b"done\n"));

    let request = client
        .request(Method::POST, &url)
        .header("content-type", "application/x-git-upload-pack-request")
        .header("accept", "application/x-git-upload-pack-result")
        .body(body);
    let (status, body) = send(remote, request, "Unable to fetch repository tree").await?;
    if !(200..300).contains(&status) {
        return Err(GitError::Remote(format!("git-upload-pack failed with HTTP {status}")));
    }

    let mut pack = Vec::new();
    for line in parse_pkt_lines(&body)?.into_iter().flatten() {
        if let Some(message) = remote_error(line) {
            return Err(GitError::Remote(remote.scrub(format!("git-upload-pack error: {message}"))));
        }
        if line.starts_with(b"NAK") || line.starts_with(b"shallow ") || line.starts_with(b"unshallow ") {
            continue;
        }
        match line.first().copied() {
            Some(1) => pack.extend_from_slice(&line[1..]),
            Some(2) => {}
            Some(3) => {
                let msg = String::from_utf8_lossy(&line[1..]).trim().to_owned();
                return Err(GitError::Remote(remote.scrub(format!("git-upload-pack error: {msg}"))));
            }
            _ => {}
        }
    }
    if pack.is_empty() {
        return Err(GitError::Remote("git-upload-pack returned an empty packfile".to_owned()));
    }
    Ok(pack)
}

async fn receive_pack(
    client: &Client,
    remote: &SmartHttpRemote,
    ref_name: &str,
    old_oid: [u8; 20],
    new_oid: [u8; 20],
    pack: &[u8],
) -> Result<(), GitError> {
    // A space, a line break or a NUL byte would end the name early in the command below.
    if ref_name.bytes().any(|b| b <= b' ' || b == 0x7f) {
        return Err(GitError::InvalidPath(format!("Invalid ref name: {ref_name:?}")));
    }
    let base = remote.url.trim_end_matches('/');
    let url = format!("{base}/git-receive-pack");

    let cmd = format!("{} {} {ref_name}\0report-status side-band-64k\n", hex::encode(old_oid), hex::encode(new_oid),);
    let mut body = Vec::with_capacity(cmd.len() + 8 + pack.len());
    body.extend_from_slice(&pkt_line(cmd.as_bytes()));
    body.extend_from_slice(b"0000");
    body.extend_from_slice(pack);

    let request = client
        .request(Method::POST, &url)
        .header("content-type", "application/x-git-receive-pack-request")
        .header("accept", "application/x-git-receive-pack-result")
        .body(body);
    let (status, body) = send(remote, request, "Unable to push code repository").await?;
    if !(200..300).contains(&status) {
        return Err(GitError::Remote(format!("Unable to push code repository: HTTP {status}")));
    }

    let mut report_stream = Vec::new();
    let outer = parse_pkt_lines(&body)?;
    let mut saw_sideband = false;
    for line in outer.into_iter().flatten() {
        match line.first().copied() {
            Some(1) => {
                saw_sideband = true;
                report_stream.extend_from_slice(&line[1..]);
            }
            Some(2) => saw_sideband = true,
            Some(3) => {
                let msg = String::from_utf8_lossy(&line[1..]).trim().to_owned();
                return Err(GitError::Remote(remote.scrub(format!("Unable to push code repository: {msg}"))));
            }
            _ => {}
        }
    }

    let status_lines = if saw_sideband {
        parse_pkt_lines(&report_stream)?
            .into_iter()
            .flatten()
            .map(|b| String::from_utf8_lossy(b).trim().to_owned())
            .collect::<Vec<_>>()
    } else {
        parse_pkt_lines(&body)?
            .into_iter()
            .flatten()
            .map(|b| String::from_utf8_lossy(b).trim().to_owned())
            .collect::<Vec<_>>()
    };

    let mut unpack_ok = false;
    let mut ref_ok = false;
    for line in &status_lines {
        if line == "unpack ok" {
            unpack_ok = true;
        } else if let Some(err) = line.strip_prefix("unpack ") {
            return Err(GitError::Remote(remote.scrub(format!("Git unpack failed: {err}"))));
        } else if line == &format!("ok {ref_name}") {
            ref_ok = true;
        } else if let Some(err) = line.strip_prefix("ng ") {
            return Err(GitError::Remote(remote.scrub(format!("Git push rejected: {err}"))));
        }
    }

    if !unpack_ok || !ref_ok {
        return Err(GitError::Remote(remote.scrub(format!("Git push did not confirm ref update: {status_lines:?}"))));
    }
    Ok(())
}

fn decode_oid(hex_str: &str) -> Result<[u8; 20], GitError> {
    let bytes = hex::decode(hex_str).map_err(|_| GitError::Corrupt(format!("Invalid SHA-1 OID: {hex_str}")))?;
    bytes.try_into().map_err(|_| GitError::Corrupt(format!("SHA-1 OID wrong length: {hex_str}")))
}

fn split_url_userinfo(url: &str) -> (String, Option<(String, String)>) {
    let Some(scheme_end) = url.find("://") else {
        return (url.to_owned(), None);
    };
    let scheme = &url[..scheme_end + 3];
    let rest = &url[scheme_end + 3..];
    let authority_end = rest.find('/').unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let path = &rest[authority_end..];
    let Some(at) = authority.rfind('@') else {
        return (url.to_owned(), None);
    };
    let userinfo = &authority[..at];
    let host = &authority[at + 1..];
    let decode = |part: &str| String::from_utf8_lossy(&php_std::encoding::rawurldecode(part.as_bytes())).into_owned();
    let (user, pass) = userinfo.split_once(':').unwrap_or((userinfo, ""));
    let (user, pass) = (decode(user), decode(pass));
    (format!("{scheme}{host}{path}"), Some((user, pass)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_from_url_normalizes_entire_and_scrubs_secrets() {
        let remote = SmartHttpRemote::from_url(
            "entire://git.entire.example/org/repo",
            vec![("Authorization".into(), "Bearer super-secret-tok".into())],
        );
        assert_eq!(remote.url, "https://git.entire.example/org/repo");
        assert!(!remote.scrub("failed with super-secret-tok".into()).contains("super-secret-tok"));

        let basic = SmartHttpRemote::from_url("https://alice:pw123@gitea.example/alice/app.git", vec![]);
        assert_eq!(basic.url, "https://gitea.example/alice/app.git");
        assert_eq!(basic.headers.len(), 1);
        assert!(basic.headers[0].1.starts_with("Basic "));
        assert!(!basic.scrub("err pw123".into()).contains("pw123"));
    }

    #[test]
    fn pkt_line_and_packfile_roundtrip() {
        let mut wire = pkt_line(b"hello\n");
        wire.extend_from_slice(b"0000");
        let parsed = parse_pkt_lines(&wire).unwrap();
        assert_eq!(parsed, vec![Some(b"hello\n".as_slice()), None]);

        let blob = b"file contents\n".to_vec();
        let blob_oid = hash_object(ObjectKind::Blob, &blob);
        let tree = serialize_tree(vec![TreeEntry { mode: 0o100644, name: "a.txt".into(), oid: blob_oid }]);
        let tree_oid = hash_object(ObjectKind::Tree, &tree);
        let commit = build_commit_body(tree_oid, None, "Appwrite", "bot@appwrite.io", 1_700_000_000, "Init");
        let commit_oid = hash_object(ObjectKind::Commit, &commit);
        let tag = build_tag_body(commit_oid, "v1.0.0", "Appwrite", "bot@appwrite.io", 1_700_000_000, "Release");
        let tag_oid = hash_object(ObjectKind::Tag, &tag);

        let pack = encode_packfile(&[
            (ObjectKind::Blob, blob.clone()),
            (ObjectKind::Tree, tree.clone()),
            (ObjectKind::Commit, commit.clone()),
            (ObjectKind::Tag, tag.clone()),
        ])
        .unwrap();
        let decoded = decode_packfile(&pack).unwrap();
        assert_eq!(decoded.get(&blob_oid), Some(&(ObjectKind::Blob, blob)));
        assert_eq!(decoded.get(&tree_oid), Some(&(ObjectKind::Tree, tree)));
        assert_eq!(decoded.get(&commit_oid), Some(&(ObjectKind::Commit, commit)));
        assert_eq!(decoded.get(&tag_oid), Some(&(ObjectKind::Tag, tag)));
    }
}
