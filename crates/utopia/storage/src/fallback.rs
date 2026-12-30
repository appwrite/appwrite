//! [`Fallback`]: files moving between two devices while both stay in use.

use std::any::Any;
use std::sync::Arc;

use async_trait::async_trait;
use time::OffsetDateTime;

use crate::device::{self, Device, DeviceType, FileInfo, FileList, Metadata, Sink};
use crate::{Body, Error, Result};

/// A device that moves files between two others while both stay in use:
/// files are written to the first one, and looked up on the second when the
/// first has none at the path.
///
/// Only a missing file is looked up again. Any other failure is returned, so
/// a device that cannot be reached is never mistaken for one without the
/// file. Deleting removes the file from both devices, or the second one's
/// copy would reappear. Listing covers the first device alone.
///
/// A file rewritten at the same path on the second device stays hidden behind
/// the first device's copy, so paths should be written once.
///
/// PHP: `Utopia\Storage\Device\Fallback`.
#[derive(Clone)]
pub struct Fallback {
    device: Arc<dyn Device>,
    fallback: Arc<dyn Device>,
}

impl std::fmt::Debug for Fallback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Fallback")
            .field("device", &self.device.kind())
            .field("fallback", &self.fallback.kind())
            .finish_non_exhaustive()
    }
}

/// `$operation` on the first device, and on the second when the first has no file there.
macro_rules! find {
    ($self:ident, $device:ident => $operation:expr) => {{
        let $device = &$self.device;
        match $operation.await {
            Err(error) if error.is_not_found() => {
                let $device = &$self.fallback;
                $operation.await
            }
            result => result,
        }
    }};
}

impl Fallback {
    /// Files on `device`, or else on `fallback`. Paths include the root, so
    /// devices with different roots are an [`Error::InvalidArgument`].
    ///
    /// PHP: `new Fallback($device, $fallback)`.
    pub fn new(device: Arc<dyn Device>, fallback: Arc<dyn Device>) -> Result<Self> {
        if device.root() != fallback.root() {
            return Err(Error::InvalidArgument(format!(
                "Both devices must have the same root: {} is not {}",
                device.root(),
                fallback.root()
            )));
        }
        Ok(Self { device, fallback })
    }

    /// The device files are written to.
    ///
    /// PHP: `getDevice()`.
    pub fn device(&self) -> &Arc<dyn Device> {
        &self.device
    }

    /// Whether a removal from both devices left nothing at the path. A device
    /// may report a file it never had as not removed, so when only one of
    /// them removed something the path is checked.
    async fn removed(&self, device: bool, fallback: bool, path: &str) -> Result<bool> {
        if device == fallback { Ok(device) } else { Ok(!self.exists(path).await?) }
    }
}

#[async_trait]
impl Device for Fallback {
    fn kind(&self) -> DeviceType {
        self.device.kind()
    }

    fn root(&self) -> &str {
        self.device.root()
    }

    fn path(&self, filename: &str) -> String {
        self.device.path(filename)
    }

    async fn prepare(&self, path: &str, content_type: &str, chunks: i64, metadata: &mut Metadata) -> Result<()> {
        self.device.prepare(path, content_type, chunks, metadata).await
    }

    /// An upload stays on the device it was started on, which may be the
    /// second one. The chunk is held in memory, to be sent there when the
    /// first device does not know the upload.
    async fn upload_chunk(
        &self,
        data: Body,
        path: &str,
        chunk: i64,
        chunks: i64,
        metadata: &mut Metadata,
    ) -> Result<i64> {
        let data = data.bytes().await.map_err(Error::Body)?;
        match self.device.upload_chunk(data.clone().into(), path, chunk, chunks, metadata).await {
            Err(error) if error.is_not_found() => {
                self.fallback.upload_chunk(data.into(), path, chunk, chunks, metadata).await
            }
            result => result,
        }
    }

    async fn finalize(&self, path: &str, chunks: i64, metadata: &mut Metadata) -> Result<bool> {
        match self.device.finalize(path, chunks, metadata).await {
            Ok(true) => Ok(true),
            // The upload was started on the second device.
            Ok(false) => self.fallback.finalize(path, chunks, metadata).await,
            Err(error) if error.is_not_found() => self.fallback.finalize(path, chunks, metadata).await,
            Err(error) => Err(error),
        }
    }

    async fn abort(&self, path: &str, upload_id: &str) -> Result<bool> {
        let aborted = match self.device.abort(path, upload_id).await {
            Err(error) if error.is_not_found() => return self.fallback.abort(path, upload_id).await,
            result => result?,
        };
        match self.fallback.abort(path, upload_id).await {
            Err(error) if error.is_not_found() => Ok(aborted),
            result => Ok(result? || aborted),
        }
    }

    async fn read(
        &self,
        path: &str,
        offset: u64,
        length: Option<u64>,
        etag: Option<&str>,
        modified_since: Option<OffsetDateTime>,
    ) -> Result<Body> {
        find!(self, device => device.read(path, offset, length, etag, modified_since))
    }

    async fn stream(
        &self,
        path: &str,
        sink: &mut dyn Sink,
        offset: u64,
        length: Option<u64>,
        etag: Option<&str>,
    ) -> Result<()> {
        find!(self, device => device.stream(path, sink, offset, length, etag))
    }

    async fn write(&self, path: &str, data: Body, content_type: &str) -> Result<String> {
        self.device.write(path, data, content_type).await
    }

    async fn create(&self, path: &str, data: Body, content_type: &str) -> Result<String> {
        if self.fallback.exists(path).await? {
            return Err(Error::precondition(format!("File already exists: {path}")));
        }
        self.device.create(path, data, content_type).await
    }

    /// A file only the second device has is replaced by creating it on the first.
    async fn replace(&self, path: &str, data: Body, etag: &str, content_type: &str) -> Result<String> {
        if !self.device.exists(path).await?
            && self.fallback.exists(path).await?
            && self.fallback.file_info(path).await?.etag.as_deref() == Some(etag)
        {
            return self.device.create(path, data, content_type).await;
        }
        self.device.replace(path, data, etag, content_type).await
    }

    /// A file only the second device has is copied from there, and still
    /// lands on the first.
    async fn copy(&self, source: &str, target: &str, to: Option<&dyn Device>, chunk_size: i64) -> Result<bool> {
        let to = to.filter(|to| !std::ptr::addr_eq(*to as *const dyn Device, self as *const Self));
        match self.device.copy(source, target, to, chunk_size).await {
            Err(error) if error.is_not_found() => {
                let to = to.unwrap_or(self.device.as_ref());
                self.fallback.copy(source, target, Some(to), chunk_size).await
            }
            result => result,
        }
    }

    async fn move_file(&self, source: &str, target: &str) -> Result<bool> {
        device::move_file(self, source, target).await
    }

    /// The second device goes first: if it fails, the file is still in place
    /// for a retry.
    async fn delete(&self, path: &str, recursive: bool) -> Result<bool> {
        let fallback = self.fallback.delete(path, recursive).await?;
        let device = self.device.delete(path, recursive).await?;
        self.removed(device, fallback, path).await
    }

    async fn delete_path(&self, path: &str) -> Result<bool> {
        let fallback = self.fallback.delete_path(path).await?;
        let device = self.device.delete_path(path).await?;
        self.removed(device, fallback, &self.path(path)).await
    }

    async fn exists(&self, path: &str) -> Result<bool> {
        Ok(self.device.exists(path).await? || self.fallback.exists(path).await?)
    }

    /// Files on the first device; what only the second one has is not listed.
    async fn list_files(&self, prefix: &str, max: i64, cursor: Option<&str>) -> Result<FileList> {
        self.device.list_files(prefix, max, cursor).await
    }

    async fn file_info(&self, path: &str) -> Result<FileInfo> {
        find!(self, device => device.file_info(path))
    }

    async fn file_size(&self, path: &str) -> Result<u64> {
        find!(self, device => device.file_size(path))
    }

    async fn file_mime_type(&self, path: &str) -> Result<String> {
        find!(self, device => device.file_mime_type(path))
    }

    async fn file_hash(&self, path: &str) -> Result<String> {
        find!(self, device => device.file_hash(path))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `packages/storage/tests/Device/FallbackTest.php`, over two buckets kept in memory.
#[cfg(all(test, feature = "s3"))]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use md5::{Digest, Md5};

    use super::*;
    use crate::S3;
    use crate::s3::{Client, Method, Request, Response, TransportError};

    const FILE: &str = "/root/file.txt";

    #[derive(Default)]
    struct State {
        objects: BTreeMap<String, String>,
        uploads: BTreeMap<String, BTreeMap<i64, String>>,
        requests: usize,
        down: bool,
    }

    /// Enough of S3 to hold objects and multipart uploads.
    #[derive(Default)]
    struct Bucket(Mutex<State>);

    impl Bucket {
        fn put(&self, path: &str, content: &str) {
            self.0.lock().unwrap().objects.insert(path.to_owned(), content.to_owned());
        }

        fn objects(&self) -> Vec<(String, String)> {
            self.0.lock().unwrap().objects.clone().into_iter().collect()
        }

        fn down(&self) {
            self.0.lock().unwrap().down = true;
        }
    }

    fn md5(content: &str) -> String {
        hex::encode(Md5::digest(content))
    }

    fn xml(status: u16, body: String) -> Response {
        Response::new(status).with_header("content-type", "application/xml").with_body(body)
    }

    #[async_trait]
    impl Client for Bucket {
        async fn send(&self, request: &Request) -> std::result::Result<Response, TransportError> {
            let body = String::from_utf8(request.body.bytes().await.unwrap().to_vec()).unwrap();
            let url = request.url.split_once("://").unwrap().1;
            let key = format!("/{}", url.split_once('/').unwrap().1.split('?').next().unwrap());
            let query: BTreeMap<&str, &str> =
                request.query().split('&').map(|pair| pair.split_once('=').unwrap_or((pair, ""))).collect();
            let mut state = self.0.lock().unwrap();
            state.requests += 1;
            if state.down {
                return Ok(Response::new(503));
            }
            if let Some(id) = query.get("uploadId") {
                let Some(upload) = state.uploads.get_mut(*id) else {
                    return Ok(xml(404, "<Error><Code>NoSuchUpload</Code></Error>".into()));
                };
                return Ok(match request.method {
                    Method::Put => {
                        let etag = md5(&body);
                        upload.insert(query["partNumber"].parse().unwrap(), body);
                        Response::new(200).with_header("etag", format!("\"{etag}\""))
                    }
                    Method::Post => {
                        let content = upload.values().map(String::as_str).collect();
                        state.objects.insert(key, content);
                        state.uploads.remove(*id);
                        let result = "<CompleteMultipartUploadResult><ETag>e</ETag></CompleteMultipartUploadResult>";
                        xml(200, format!("<?xml version=\"1.0\"?>{result}"))
                    }
                    _ => {
                        state.uploads.remove(*id);
                        Response::new(204)
                    }
                });
            }
            if query.contains_key("uploads") {
                // Known to no other bucket.
                let id = format!("{:p}-{}", self, state.uploads.len());
                state.uploads.insert(id.clone(), BTreeMap::new());
                return Ok(xml(200, format!("<?xml version=\"1.0\"?><Result><UploadId>{id}</UploadId></Result>")));
            }
            Ok(match request.method {
                Method::Delete => {
                    state.objects.remove(&key);
                    Response::new(204)
                }
                Method::Put if request.header("if-none-match") == Some("*") && state.objects.contains_key(&key) => {
                    Response::new(412)
                }
                Method::Put => match request.header("x-amz-copy-source") {
                    // The source names the bucket first.
                    Some(source) => {
                        let source = format!("/{}", source.trim_start_matches('/').split_once('/').unwrap().1);
                        let Some(content) = state.objects.get(&source).cloned() else { return Ok(Response::new(404)) };
                        state.objects.insert(key, content);
                        xml(200, "<?xml version=\"1.0\"?><CopyObjectResult><ETag>e</ETag></CopyObjectResult>".into())
                    }
                    None => {
                        let etag = md5(&body);
                        state.objects.insert(key, body);
                        Response::new(200).with_header("etag", format!("\"{etag}\""))
                    }
                },
                _ => match state.objects.get(&key) {
                    None => Response::new(404),
                    Some(content) => Response::new(200)
                        .with_header("content-type", "text/plain")
                        .with_header("content-length", content.len().to_string())
                        .with_header("etag", format!("\"{}\"", md5(content)))
                        .with_body(if request.method == Method::Head { String::new() } else { content.clone() }),
                },
            })
        }
    }

    fn device(bucket: &Arc<Bucket>, root: &str) -> Arc<dyn Device> {
        Arc::new(S3::do_spaces(root, "key", "secret", "bucket", "nyc3").unwrap().with_client(bucket.clone()))
    }

    fn devices() -> (Arc<Bucket>, Arc<Bucket>, Fallback) {
        let (new, old) = (Arc::<Bucket>::default(), Arc::<Bucket>::default());
        let device = Fallback::new(device(&new, "/root"), device(&old, "/root")).unwrap();
        (new, old, device)
    }

    async fn read(device: &dyn Device, path: &str) -> Result<String> {
        let body = device.read(path, 0, None, None, None).await?;
        Ok(String::from_utf8(body.bytes().await.unwrap().to_vec()).unwrap())
    }

    #[utopia_async::test]
    async fn a_file_only_the_second_device_has_is_found() {
        let (_, old, device) = devices();
        old.put(FILE, "old");

        let mut streamed = Vec::new();
        let mut sink = |chunk: bytes::Bytes| {
            streamed.extend_from_slice(&chunk);
            Ok(())
        };
        device.stream(FILE, &mut sink, 0, None, None).await.unwrap();
        assert_eq!(streamed, b"old");
        assert_eq!(read(&device, FILE).await.unwrap(), "old");
        assert!(device.exists(FILE).await.unwrap());
        assert_eq!(device.file_size(FILE).await.unwrap(), 3);
        assert_eq!(device.file_info(FILE).await.unwrap().size, 3);
        assert_eq!(device.file_hash(FILE).await.unwrap(), md5("old"));
        assert_eq!(device.file_mime_type(FILE).await.unwrap(), "text/plain");
    }

    #[utopia_async::test]
    async fn the_first_device_wins_without_asking_the_second() {
        let (new, old, device) = devices();
        new.put(FILE, "new");
        old.put(FILE, "old");

        assert_eq!(read(&device, FILE).await.unwrap(), "new");
        assert!(device.exists(FILE).await.unwrap());
        assert_eq!(old.0.lock().unwrap().requests, 0);
    }

    #[utopia_async::test]
    async fn an_unreachable_device_is_not_a_missing_file() {
        let (new, old, device) = devices();
        assert!(!device.exists(FILE).await.unwrap());
        assert!(read(&device, FILE).await.unwrap_err().is_not_found());

        old.put(FILE, "old");
        new.down();
        assert!(matches!(device.exists(FILE).await, Err(Error::Remote { .. })));
        assert!(matches!(read(&device, FILE).await, Err(Error::Remote { .. })));
    }

    #[utopia_async::test]
    async fn an_upload_finishes_on_the_device_it_was_started_on() {
        let (new, old, both) = devices();
        let mut metadata = Metadata::default();
        device(&old, "/root").upload("one,".into(), FILE, "text/plain", 1, 3, &mut metadata).await.unwrap();
        both.upload("two,".into(), FILE, "text/plain", 2, 3, &mut metadata).await.unwrap();
        both.upload("three".into(), FILE, "text/plain", 3, 3, &mut metadata).await.unwrap();
        assert_eq!(old.objects(), [(FILE.to_owned(), "one,two,three".to_owned())]);
        assert!(new.objects().is_empty());
        assert!(both.finalize(FILE, 3, &mut metadata).await.unwrap(), "finalizing twice is not an error");

        let mut metadata = Metadata::default();
        both.upload("one,".into(), "/root/b", "text/plain", 1, 2, &mut metadata).await.unwrap();
        both.upload("two".into(), "/root/b", "text/plain", 2, 2, &mut metadata).await.unwrap();
        assert_eq!(new.objects(), [("/root/b".to_owned(), "one,two".to_owned())]);
    }

    #[utopia_async::test]
    async fn an_abort_reaches_the_device_holding_the_upload() {
        let (new, old, both) = devices();
        for bucket in [&new, &old] {
            let mut metadata = Metadata::default();
            device(bucket, "/root").prepare(FILE, "text/plain", 2, &mut metadata).await.unwrap();
            assert!(both.abort(FILE, metadata.upload_id.as_deref().unwrap()).await.unwrap());
            assert!(bucket.0.lock().unwrap().uploads.is_empty());
        }
        assert!(both.abort(FILE, "unknown").await.unwrap_err().is_not_found());
    }

    #[utopia_async::test]
    async fn a_deleted_file_does_not_reappear() {
        let (new, old, device) = devices();
        for bucket in [&new, &old] {
            bucket.put(FILE, "x");
        }
        assert!(device.delete(FILE, false).await.unwrap());
        assert!(new.objects().is_empty() && old.objects().is_empty());

        // The second device failing leaves the file in place for a retry.
        new.put(FILE, "x");
        old.down();
        assert!(device.delete(FILE, false).await.is_err());
        assert_eq!(new.objects().len(), 1);
    }

    #[utopia_async::test]
    async fn writes_and_copies_land_on_the_first_device() {
        let (new, old, device) = devices();
        old.put("/root/old.txt", "old");
        device.write("/root/new.txt", "new".into(), "text/plain").await.unwrap();
        device.copy("/root/new.txt", "/root/new-copy.txt", None, device::COPY_CHUNK_SIZE).await.unwrap();
        device.copy("/root/old.txt", "/root/old-copy.txt", None, device::COPY_CHUNK_SIZE).await.unwrap();
        let expected = [("/root/new-copy.txt", "new"), ("/root/new.txt", "new"), ("/root/old-copy.txt", "old")];
        assert_eq!(new.objects(), expected.map(|(path, content)| (path.to_owned(), content.to_owned())));
        assert_eq!(old.objects().len(), 1);
    }

    #[utopia_async::test]
    async fn conditional_writes_see_both_devices() {
        let (new, old, device) = devices();
        old.put(FILE, "old");
        assert!(matches!(device.create(FILE, "new".into(), "").await, Err(Error::PreconditionFailed { .. })));
        assert!(new.objects().is_empty());
        device.replace(FILE, "new".into(), &md5("old"), "").await.unwrap();
        assert_eq!(read(&device, FILE).await.unwrap(), "new");
    }

    #[test]
    fn devices_with_different_roots_are_refused() {
        let (new, old, _) = devices();
        let refused = Fallback::new(device(&new, "/root"), device(&old, "/other"));
        assert!(matches!(refused, Err(Error::InvalidArgument(_))));
    }
}
