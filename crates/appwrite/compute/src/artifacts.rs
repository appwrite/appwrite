//! The files of a deployment, its source and its build's output, and their downloads
//! (`Http/Deployments/Download/Get.php`).
//!
//! Builds write the local builds volume themselves, so what is at a path there is not to be
//! trusted: a local file is checked, opened once, and read only through that handle.

use std::fs::File;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::sync::Arc;

use appwrite_core::platform::ActionContext;
use appwrite_core::process::peak;
use appwrite_core::{Error, ErrorType, Result};
use async_trait::async_trait;
use bytes::Bytes;
use utopia_async::io::{AsyncReadExt, AsyncSeekExt};
use utopia_async::sync::mpsc;
use utopia_http::{Aborted, Response, StatusCode};
use utopia_storage::{Body, Device, DeviceType, Sink};

/// `APP_STORAGE_READ_BUFFER`: the most of a file sent in one piece.
const READ_BUFFER: u64 = 20 * 1000 * 1000;

/// `MAX_OUTPUT_CHUNK_SIZE`: how much an open range is answered with.
const MAX_OUTPUT_CHUNK_SIZE: i64 = 10 * 1024 * 1024;

/// How much of a local file is read at a time.
const CHUNK_SIZE: usize = 512 * 1024;

/// How many chunks a streamed file reads ahead of the client.
const READ_AHEAD: usize = 4;

/// A file of a deployment.
pub struct Artifact {
    source: Source,
    size: u64,
}

enum Source {
    Local(File),
    Remote(Arc<dyn Device>, String),
}

impl Artifact {
    /// The file at `path` of `device`, `None` when there is none that is safe to read
    /// (`Deployments::openArtifact()` and `isArtifact()`).
    pub async fn open(device: Arc<dyn Device>, path: &str) -> Result<Option<Self>> {
        if path.is_empty() {
            return Ok(None);
        }
        if device.kind() != DeviceType::Local {
            return match device.file_size(path).await {
                Ok(size) => Ok(Some(Self { source: Source::Remote(device, path.to_owned()), size })),
                Err(error) if error.is_not_found() => Ok(None),
                Err(error) => Err(Error::internal(error.to_string())),
            };
        }
        let (root, path) = (device.root().to_owned(), path.to_owned());
        let file = utopia_async::spawn_blocking(move || open(&root, &path))
            .await
            .map_err(|error| Error::internal(error.to_string()))?;
        Ok(file.map(|(file, size)| Self { source: Source::Local(file), size }))
    }

    /// The file's size as read from the opened file or its storage metadata.
    pub fn size(&self) -> u64 {
        self.size
    }

    /// The already validated local file as a stream for a storage write.
    pub fn local_body(self) -> Option<Body> {
        match self.source {
            Source::Local(file) => Some(Body::from_reader(utopia_async::fs::File::from_std(file))),
            Source::Remote(_, _) => None,
        }
    }

    /// Hands `length` bytes from `offset` to `sink`.
    async fn deliver(self, sink: &mut dyn Sink, offset: u64, length: u64) -> Result<()> {
        let internal = |error: io::Error| Error::internal(error.to_string());
        match self.source {
            Source::Remote(device, path) => device
                .stream(&path, sink, offset, Some(length), None)
                .await
                .map_err(|error| Error::internal(error.to_string())),
            Source::Local(file) => {
                let mut file = utopia_async::fs::File::from_std(file);
                file.seek(io::SeekFrom::Start(offset)).await.map_err(internal)?;
                let mut left = length;
                while left > 0 {
                    let mut chunk = vec![0; left.min(CHUNK_SIZE as u64) as usize];
                    let read = file.read(&mut chunk).await.map_err(internal)?;
                    if read == 0 {
                        return Err(Error::internal("Incomplete file read."));
                    }
                    chunk.truncate(read);
                    left -= read as u64;
                    sink.write(chunk.into()).await.map_err(internal)?;
                }
                Ok(())
            }
        }
    }
}

/// A regular file inside `root` that no symbolic link leads to, opened, and its size. The handle is
/// kept only when it is still the file at `path`, so a link swapped in after the check does not
/// redirect it.
fn open(root: &str, path: &str) -> Option<(File, u64)> {
    let safe = || {
        path.strip_prefix(root.trim_end_matches('/')).is_some_and(|rest| rest.starts_with('/'))
            && std::fs::symlink_metadata(path).is_ok_and(|file| file.is_file())
            && std::fs::canonicalize(path).is_ok_and(|real| real.as_os_str() == path)
    };
    if !safe() {
        return None;
    }
    let file = File::open(path).ok()?;
    let (opened, current) = (file.metadata().ok()?, std::fs::symlink_metadata(path).ok()?);
    let same = opened.ino() == current.ino() && opened.dev() == current.dev();
    (same && safe()).then_some((file, opened.len()))
}

/// Which file a download is of, as its answer names it.
pub struct Download<'a> {
    pub content_type: &'a str,
    pub filename: &'a str,
}

/// Answers with the artifact, or the range of it the request asks for.
pub async fn download(context: &ActionContext<'_>, artifact: Artifact, download: Download<'_>) -> Result<Response> {
    let size = artifact.size;
    let mut response = Response::new();
    response.set_content_type(download.content_type, "");
    response
        .add_header("Cache-Control", "private, max-age=3888000") // 45 days
        .add_header("X-Peak", peak().to_string())
        .add_header("Content-Disposition", format!("attachment; filename=\"{}\"", download.filename));

    let (offset, length) = match range(context, size as i64)? {
        Some((start, end)) => {
            response
                .add_header("Accept-Ranges", "bytes")
                .add_header("Content-Range", format!("bytes {start}-{end}/{size}"))
                .add_header("Content-Length", (end - start + 1).to_string())
                .set_status(StatusCode::PARTIAL_CONTENT);
            (start as u64, (end - start + 1) as u64)
        }
        None => (0, size),
    };

    let (sender, mut receiver) = mpsc::channel(READ_AHEAD);
    utopia_async::spawn(async move {
        let mut channel = Channel(sender);
        if let Err(error) = artifact.deliver(&mut channel, offset, length).await {
            let _ = channel.0.send(Err(error)).await;
        }
    });
    if length <= READ_BUFFER {
        let mut whole = Vec::with_capacity(length as usize);
        while let Some(chunk) = receiver.recv().await {
            whole.extend_from_slice(&chunk?);
        }
        response.stage(whole);
        return Ok(response);
    }
    // A failure before the first chunk is the request's; a later one cuts the body short.
    let first = receiver.recv().await.transpose()?;
    let chunks = futures_util::stream::unfold((first, receiver), |(first, mut receiver)| async move {
        if let Some(first) = first {
            return Some((Ok(first), (None, receiver)));
        }
        let chunk = receiver.recv().await?.map_err(|error| {
            tracing::warn!(%error, "a deployment's file could not be read after its first chunk");
            Aborted
        });
        Some((chunk, (None, receiver)))
    });
    response.stage_stream(chunks, length as usize);
    Ok(response)
}

/// The first and last byte the `Range` header asks for, `None` without one. The last is clamped to
/// the file's; a malformed header, or a start past the end, is `storage_invalid_range`.
fn range(context: &ActionContext<'_>, size: i64) -> Result<Option<(i64, i64)>> {
    let Some(range) = context.range() else { return Ok(None) };
    let invalid = || Error::new(ErrorType::StorageInvalidRange);
    let range = range.filter(|range| range.unit == "bytes").ok_or_else(invalid)?;
    let end = range.end.unwrap_or_else(|| range.start.saturating_add(MAX_OUTPUT_CHUNK_SIZE - 1)).min(size - 1);
    if range.start > end {
        return Err(invalid());
    }
    Ok(Some((range.start, end)))
}

/// What the response body reads from: the device reads no faster than the client takes.
struct Channel(mpsc::Sender<Result<Bytes>>);

#[async_trait]
impl Sink for Channel {
    async fn write(&mut self, chunk: Bytes) -> io::Result<()> {
        if chunk.is_empty() {
            return Ok(());
        }
        self.0.send(Ok(chunk)).await.map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "client went away"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Deployments::openArtifact()`: nothing a build planted leads out of the volume.
    #[test]
    fn only_a_regular_file_inside_the_root_opens() {
        let base = std::env::temp_dir().join(format!("appwrite-artifacts-{}", std::process::id()));
        let base = base.to_str().unwrap();
        let root = format!("{base}/app-p1");
        std::fs::create_dir_all(format!("{root}/d1")).unwrap();
        std::fs::create_dir_all(format!("{base}/app-p10")).unwrap();
        std::fs::write(format!("{root}/d1/code.tar.gz"), "build").unwrap();
        std::fs::write(format!("{base}/app-p10/code.tar.gz"), "other").unwrap();
        std::os::unix::fs::symlink(format!("{base}/app-p10"), format!("{root}/linked")).unwrap();
        std::os::unix::fs::symlink(format!("{root}/d1/code.tar.gz"), format!("{root}/link.tar.gz")).unwrap();

        let opened = |path: String| open(&root, &path).map(|(_, size)| size);
        assert_eq!(opened(format!("{root}/d1/code.tar.gz")), Some(5));
        for path in [
            format!("{root}/d1"),
            format!("{root}/d1/missing"),
            format!("{root}/link.tar.gz"),
            format!("{root}/linked/code.tar.gz"),
            format!("{root}/../app-p10/code.tar.gz"),
            format!("{base}/app-p10/code.tar.gz"),
        ] {
            assert_eq!(opened(path.clone()), None, "{path}");
        }
        std::fs::remove_dir_all(base).unwrap();
    }
}
