//! Uploads a rendition's segments while ffmpeg writes them, on a task of its own, and removes each
//! from the workspace once it is up.
//!
//! The hand-over never waits: the backlog holds references, not files, so the store never holds
//! ffmpeg back and its time never counts against the ffmpeg timeout. A failed write ends the
//! uploads, and the next hand-over returns it, which stops ffmpeg. Retries belong to the device's
//! client.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use utopia_async::JoinHandle;
use utopia_async::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use utopia_storage::{Body, Device, Local};
use utopia_video::Written;

use crate::failure::{Error, Result};

pub struct Uploader {
    /// Gone once nothing more is handed over.
    backlog: Option<UnboundedSender<Written>>,
    task: Option<JoinHandle<()>>,
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Shared {
    /// Set by whichever side gives up: a failed write, or a run that is over.
    stopped: AtomicBool,
    pending: AtomicUsize,
    shipped: Mutex<Shipped>,
}

#[derive(Default)]
struct Shipped {
    bytes: u64,
    chunks: u64,
    seconds: f64,
    failed: bool,
    failure: Option<Error>,
}

impl Shared {
    fn shipped(&self) -> MutexGuard<'_, Shipped> {
        self.shipped.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The write that failed.
    fn check(&self) -> Result<()> {
        let mut shipped = self.shipped();
        if !shipped.failed {
            return Ok(());
        }
        Err(shipped.failure.take().unwrap_or_else(|| Error::other("A segment upload failed")))
    }
}

impl Uploader {
    /// Uploads to the directory `path` of `device`, which ends in a slash.
    pub fn start(device: Arc<dyn Device>, path: String) -> Self {
        let (sender, receiver) = unbounded_channel();
        let shared = Arc::new(Shared::default());
        let task = utopia_async::spawn(ship(device, path, receiver, shared.clone()));
        Self { backlog: Some(sender), task: Some(task), shared }
    }

    /// Hands over a finished segment, or returns the write that failed earlier.
    pub fn take(&self, written: Written) -> Result<()> {
        self.shared.check()?;
        self.shared.pending.fetch_add(1, Ordering::Relaxed);
        if self.backlog.as_ref().is_none_or(|backlog| backlog.send(written).is_err()) {
            return Err(Error::other("A segment was handed over after the last one"));
        }
        Ok(())
    }

    /// Nothing more will be handed over. What is queued is still uploaded.
    pub fn close(&mut self) {
        self.backlog = None;
    }

    /// Segments the store has not taken yet.
    pub fn pending(&self) -> usize {
        self.shared.pending.load(Ordering::Relaxed)
    }

    /// Waits until every segment is up and returns their bytes, or the write that failed.
    pub async fn finish(&mut self) -> Result<u64> {
        self.close();
        self.join().await;
        self.shared.check()?;
        Ok(self.shared.shipped().bytes)
    }

    /// Drops what is queued and waits for the write in flight, so that nothing is written after what
    /// went up is deleted.
    pub async fn abandon(&mut self) {
        self.shared.stopped.store(true, Ordering::Relaxed);
        self.close();
        self.join().await;
    }

    /// Segments uploaded.
    pub fn chunks(&self) -> u64 {
        self.shared.shipped().chunks
    }

    /// Whether a write failed and ended the uploads.
    pub fn failed(&self) -> bool {
        self.shared.shipped().failed
    }

    /// Megabytes per second over the time spent writing.
    #[expect(clippy::cast_precision_loss, reason = "a throughput")]
    pub fn speed(&self) -> f64 {
        let shipped = self.shared.shipped();
        if shipped.seconds <= 0.0 { 0.0 } else { shipped.bytes as f64 / shipped.seconds / 1_000_000.0 }
    }

    async fn join(&mut self) {
        if let Some(task) = self.task.take()
            && let Err(error) = task.await
        {
            let mut shipped = self.shared.shipped();
            shipped.failed = true;
            shipped.failure = Some(Error::other(format!("The segment uploader stopped: {error}")));
        }
    }
}

/// A run that is dropped rather than finished uploads nothing more.
impl Drop for Uploader {
    fn drop(&mut self) {
        self.shared.stopped.store(true, Ordering::Relaxed);
    }
}

async fn ship(device: Arc<dyn Device>, path: String, mut backlog: UnboundedReceiver<Written>, shared: Arc<Shared>) {
    while let Some(written) = backlog.recv().await {
        if !shared.stopped.load(Ordering::Relaxed) {
            let started = Instant::now();
            let outcome = upload(device.as_ref(), &path, &written).await;
            let mut shipped = shared.shipped();
            match outcome {
                Ok(()) => {
                    shipped.seconds += started.elapsed().as_secs_f64();
                    shipped.bytes += written.size;
                    shipped.chunks += 1;
                }
                Err(error) => {
                    shipped.failed = true;
                    shipped.failure = Some(error);
                    shared.stopped.store(true, Ordering::Relaxed);
                }
            }
        }
        shared.pending.fetch_sub(1, Ordering::Relaxed);
    }
}

async fn upload(device: &dyn Device, path: &str, written: &Written) -> Result<()> {
    let mime = Local::new("/").file_mime_type(&written.path.to_string_lossy()).await;
    let mime = mime.ok().filter(|mime| !mime.is_empty()).unwrap_or_else(|| "application/octet-stream".to_owned());
    let body = Body::from_file(utopia_async::fs::File::open(&written.path).await?);
    device.write(&format!("{path}{}", written.file), body, &mime).await?;
    if let Err(error) = utopia_async::fs::remove_file(&written.path).await {
        eprintln!("Videos uploader: failed to remove shipped segment {}: {error}", written.path.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use super::*;

    fn segment(dir: &Path, file: &str) -> Written {
        let path = dir.join(file);
        std::fs::write(&path, file).unwrap();
        Written { file: file.to_owned(), path, size: file.len() as u64 }
    }

    /// A device nothing can be written to: its root is a file.
    fn broken(dir: &Path) -> Arc<dyn Device> {
        std::fs::write(dir.join("file"), "").unwrap();
        Arc::new(Local::new(dir.join("file").to_str().unwrap()))
    }

    #[utopia_async::test]
    async fn every_segment_is_uploaded_and_leaves_the_workspace() {
        let (work, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let root = store.path().to_str().unwrap();
        let mut uploader = Uploader::start(Arc::new(Local::new(root)), format!("{root}/v1/720p-r1/"));
        for file in ["a_0.ts", "a_1.ts", "a_2.ts"] {
            uploader.take(segment(work.path(), file)).unwrap();
        }
        assert_eq!(uploader.finish().await.unwrap(), 18);

        assert_eq!((uploader.chunks(), uploader.pending(), uploader.failed()), (3, 0, false));
        assert!(uploader.speed() > 0.0);
        assert_eq!(std::fs::read(store.path().join("v1/720p-r1/a_1.ts")).unwrap(), b"a_1.ts");
        assert_eq!(std::fs::read_dir(work.path()).unwrap().count(), 0);
    }

    #[utopia_async::test]
    async fn a_failed_upload_is_returned_at_the_next_hand_over() {
        let dir = tempfile::tempdir().unwrap();
        let mut uploader = Uploader::start(broken(dir.path()), format!("{}/v1/", dir.path().join("file").display()));
        uploader.take(segment(dir.path(), "a_0.ts")).unwrap();
        while uploader.pending() > 0 {
            utopia_async::sleep(Duration::from_millis(1)).await;
        }
        assert!(uploader.take(segment(dir.path(), "a_1.ts")).is_err());
        assert!(dir.path().join("a_0.ts").exists(), "a segment that is not up stays");

        uploader.abandon().await;
        assert!(uploader.failed());
        assert_eq!(uploader.chunks(), 0);
    }

    #[utopia_async::test]
    async fn a_failure_after_the_last_hand_over_is_returned_by_finish() {
        let dir = tempfile::tempdir().unwrap();
        let mut uploader = Uploader::start(broken(dir.path()), format!("{}/v1/", dir.path().join("file").display()));
        uploader.take(segment(dir.path(), "a_0.ts")).unwrap();
        assert!(uploader.finish().await.is_err());
    }

    #[utopia_async::test]
    async fn an_abandoned_backlog_is_dropped() {
        let (work, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let root = store.path().to_str().unwrap();
        // One thread: the task has not started when the run gives up.
        let mut uploader = Uploader::start(Arc::new(Local::new(root)), format!("{root}/v1/"));
        for file in ["a_0.ts", "a_1.ts"] {
            uploader.take(segment(work.path(), file)).unwrap();
        }
        uploader.abandon().await;
        assert_eq!((uploader.chunks(), uploader.pending(), uploader.failed()), (0, 0, false));
        assert!(!store.path().join("v1").exists());
    }
}
