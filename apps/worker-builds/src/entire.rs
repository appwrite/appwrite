//! Pure-Rust Entire source packaging: fetches repository files over Entire's HTTP data-plane API
//! (`getRepositoryTree` + bounded-parallel `getRepositoryContent`) and packs a flat `.tar.gz`
//! directly in memory, requiring neither `git` nor `git-remote-entire`.

use std::io::Write;
use std::sync::Arc;

use flate2::Compression;
use flate2::write::GzEncoder;
use futures_util::stream::{self, StreamExt};
use php_std::Value;
use utopia_vcs::Adapter;

use crate::smart_http::{GitError, is_valid_directory, normalize_root_directory};

/// Maximum concurrent raw blob fetches from Entire's cell API per build.
const MAX_CONCURRENT_FETCHES: usize = 16;

/// Downloads all files under `root_directory` at `reference` from an Entire repository via its
/// HTTP tree/raw API and packs them as a flat `.tar.gz` archive (excluding `.git`), matching the
/// output of `Deployments::createFromDirectory()`.
pub async fn pack_repository_tar_gz<A: Adapter + Sync>(
    adapter: &A,
    owner: &str,
    repository: &str,
    reference: &str,
    root_directory: &str,
) -> Result<Vec<u8>, GitError> {
    let root = normalize_root_directory(root_directory)?;
    let prefix = if root.is_empty() { String::new() } else { format!("{root}/") };

    let all_paths = adapter
        .repository_tree(owner, repository, reference, true)
        .await
        .map_err(|e| GitError::Remote(format!("Unable to list Entire repository tree: {e}")))?;

    let mut targets: Vec<(String, String)> = Vec::new();
    for raw_val in all_paths {
        let Value::Str(s) = raw_val else { continue };
        let raw_path = String::from_utf8_lossy(s.as_bytes());
        let trimmed = raw_path.trim_start_matches('/');
        if trimmed.is_empty() || !is_valid_directory(trimmed) {
            continue;
        }
        let rel = if prefix.is_empty() {
            trimmed.to_owned()
        } else if let Some(stripped) = trimmed.strip_prefix(&prefix) {
            stripped.to_owned()
        } else {
            continue;
        };
        if rel.is_empty() {
            continue;
        }
        targets.push((trimmed.to_owned(), rel));
    }

    if !prefix.is_empty() && targets.is_empty() {
        return Err(GitError::InvalidPath(format!("Root directory \"{root}\" not found in the repository.")));
    }

    // Fetch blobs with bounded concurrency so we stay fast without overwhelming the cell.
    let owner = Arc::new(owner.to_owned());
    let repository = Arc::new(repository.to_owned());
    let reference = Arc::new(reference.to_owned());

    let fetched: Vec<Result<(String, Vec<u8>), GitError>> = stream::iter(targets)
        .map(|(full_path, rel_path)| {
            let owner = owner.clone();
            let repository = repository.clone();
            let reference = reference.clone();
            async move {
                let file = adapter
                    .repository_content(&owner, &repository, &full_path, &reference)
                    .await
                    .map_err(|e| GitError::Remote(format!("Unable to fetch {full_path} from Entire: {e}")))?;
                let bytes = extract_content_bytes(&file);
                Ok((rel_path, bytes))
            }
        })
        .buffer_unordered(MAX_CONCURRENT_FETCHES)
        .collect()
        .await;

    let mut files: Vec<(String, Vec<u8>)> = Vec::with_capacity(fetched.len());
    for item in fetched {
        files.push(item?);
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    build_flat_tar_gz(&files)
}

/// Packs `(relative_path, bytes)` entries into a deterministic flat `.tar.gz` archive.
pub fn build_flat_tar_gz(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, GitError> {
    let mut tar_bytes = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut tar_bytes);
        for (rel_path, data) in files {
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(tar::EntryType::Regular);
            header.set_mode(0o644);
            header.set_size(data.len() as u64);
            header.set_cksum();
            builder
                .append_data(&mut header, rel_path, data.as_slice())
                .map_err(|e| GitError::Corrupt(format!("Failed packing {rel_path}: {e}")))?;
        }
        builder.finish().map_err(|e| GitError::Corrupt(format!("Failed finishing tar archive: {e}")))?;
    }

    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&tar_bytes).map_err(|e| GitError::Corrupt(format!("Failed gzipping source archive: {e}")))?;
    encoder.finish().map_err(|e| GitError::Corrupt(format!("Failed finishing gzip stream: {e}")))
}

fn extract_content_bytes(file: &Value) -> Vec<u8> {
    if let Value::Array(arr) = file
        && let Some(Value::Str(s)) = arr.get(&php_std::ArrayKey::from("content"))
    {
        return s.as_bytes().to_vec();
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::build_flat_tar_gz;
    use crate::smart_http::unpack_template_tar_gz;

    #[test]
    fn flat_tar_gz_round_trips_cleanly() {
        let files = vec![
            ("index.js".to_owned(), b"export default () => 'ok';".to_vec()),
            ("src/util.js".to_owned(), b"export const x = 1;".to_vec()),
        ];
        let gz = build_flat_tar_gz(&files).unwrap();
        let unpacked = unpack_template_tar_gz(&gz, "", false).unwrap();
        assert_eq!(unpacked.len(), 2);
        assert_eq!(unpacked[0].path, vec!["index.js"]);
        assert_eq!(unpacked[0].content, b"export default () => 'ok';");
        assert_eq!(unpacked[1].path, vec!["src", "util.js"]);
    }
}
