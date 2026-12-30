//! Maps an event's JavaScript frames through the source maps uploaded to its release
//! (`errorArtifacts`), before the event is fingerprinted.

use std::cell::RefCell;
use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::rc::Rc;
use std::time::{Duration, Instant};

use appwrite_errors::event::{Frame, Message};
use appwrite_errors::sourcemaps;
use lru::LruCache;
use sourcemap::SourceMap;
use utopia_database::value::to_text;
use utopia_database::{Database, Document, PermissionType, Query};

use crate::config::Storage;
use crate::storage::build_device;

const ARTIFACTS: &str = "errorArtifacts";
const RELEASES: &str = "errorReleases";
/// Parsed maps kept: a map can take megabytes, so a few releases' worth.
const MAPS: usize = 64;
const RELEASES_CACHED: usize = 1_000;
/// The most artifacts a release is read with.
const MOST_ARTIFACTS: i64 = 5_000;
/// How long a release's list of artifacts, or a Debug ID no map has yet, is trusted: a map uploaded
/// after its first events maps the ones that come this long after.
const FRESH: Duration = Duration::from_secs(60);

/// What locates an artifact's file.
#[derive(Debug, Clone)]
struct Artifact {
    id: String,
    release: String,
    file: String,
    checksum: String,
}

impl From<&Document> for Artifact {
    fn from(document: &Document) -> Self {
        let text = |key: &str| document.get(key).map(to_text).unwrap_or_default();
        Self {
            id: document.id().to_owned(),
            release: text("releaseId"),
            file: text("fileId"),
            checksum: text("checksum"),
        }
    }
}

/// What was read by project and name, and when.
type Read<T> = RefCell<LruCache<(String, String), (Instant, T)>>;

/// The source maps this worker has read, by project.
pub struct Maps {
    storage: Storage,
    root: String,
    /// By project, artifact and checksum, so a replaced map is read again.
    parsed: RefCell<LruCache<(String, String, String), Rc<SourceMap>>>,
    /// A release version's artifacts by name, by project.
    releases: Read<Rc<HashMap<String, Artifact>>>,
    /// The artifact of a Debug ID, by project.
    debug_ids: Read<Option<Artifact>>,
}

impl Maps {
    /// Maps whose files are under `root` (`APP_STORAGE_ERRORS`) on the device `storage` configures.
    pub fn new(storage: Storage, root: &str) -> Self {
        let cached = |count| NonZeroUsize::new(count).expect("a cache holds something");
        Self {
            storage,
            root: root.to_owned(),
            parsed: RefCell::new(LruCache::new(cached(MAPS))),
            releases: RefCell::new(LruCache::new(cached(RELEASES_CACHED))),
            debug_ids: RefCell::new(LruCache::new(cached(RELEASES_CACHED))),
        }
    }

    /// Maps the event's frames that a map covers. Returns whether any changed. An error is one a
    /// retry may not meet: the database or the device could not be read.
    pub async fn symbolicate(&self, db: &Database, message: &mut Message) -> Result<bool, String> {
        let event = &message.event;
        if !sourcemaps::wants(event) {
            return Ok(false);
        }
        let project = message.project.id.as_str();
        let ids = sourcemaps::debug_ids(event);
        let release =
            if event.release.is_empty() { None } else { Some(self.release(db, project, &event.release).await?) };

        let mut maps: HashMap<(String, String), Rc<SourceMap>> = HashMap::new();
        for frame in sourcemaps::frames(event).filter(|frame| sourcemaps::mappable(frame)) {
            let key = (frame.abs_path.clone(), frame.filename.clone());
            if maps.contains_key(&key) {
                continue;
            }
            let artifact = match sourcemaps::frame_debug_id(frame, &ids) {
                Some(id) => self.debug_id(db, project, id).await?,
                None => None,
            };
            let artifact = artifact.or_else(|| {
                let release = release.as_ref()?;
                sourcemaps::names(frame).iter().find_map(|name| release.get(name)).cloned()
            });
            if let Some(artifact) = artifact
                && let Some(map) = self.map(project, &artifact).await?
            {
                maps.insert(key, map);
            }
        }
        let map_of = |frame: &Frame| maps.get(&(frame.abs_path.clone(), frame.filename.clone())).map(Rc::as_ref);
        Ok(sourcemaps::symbolicate(&mut message.event, map_of))
    }

    /// The artifacts of every release named `version`, by name.
    async fn release(
        &self,
        db: &Database,
        project: &str,
        version: &str,
    ) -> Result<Rc<HashMap<String, Artifact>>, String> {
        let key = (project.to_owned(), version.to_owned());
        if let Some((read, artifacts)) = self.releases.borrow_mut().get(&key)
            && read.elapsed() < FRESH
        {
            return Ok(artifacts.clone());
        }
        let releases = db
            .find(RELEASES, vec![Query::equal("version", [version]), Query::limit(100)], PermissionType::Read)
            .await
            .map_err(|e| e.to_string())?;
        let mut artifacts = HashMap::new();
        if !releases.is_empty() {
            let ids: Vec<&str> = releases.iter().map(Document::id).collect();
            let queries = vec![
                Query::equal("releaseId", ids),
                Query::equal("type", [sourcemaps::SOURCEMAP]),
                Query::limit(MOST_ARTIFACTS),
            ];
            for document in db.find(ARTIFACTS, queries, PermissionType::Read).await.map_err(|e| e.to_string())? {
                let name = document.get("name").map(to_text).unwrap_or_default();
                artifacts.entry(name).or_insert_with(|| Artifact::from(&document));
            }
        }
        let artifacts = Rc::new(artifacts);
        self.releases.borrow_mut().put(key, (Instant::now(), artifacts.clone()));
        Ok(artifacts)
    }

    async fn debug_id(&self, db: &Database, project: &str, id: &str) -> Result<Option<Artifact>, String> {
        let key = (project.to_owned(), id.to_owned());
        if let Some((read, artifact)) = self.debug_ids.borrow_mut().get(&key)
            && (artifact.is_some() || read.elapsed() < FRESH)
        {
            return Ok(artifact.clone());
        }
        let found = db.find_one(ARTIFACTS, vec![Query::equal("debugId", [id])]).await.map_err(|e| e.to_string())?;
        let artifact = (!found.is_empty()).then(|| Artifact::from(&found));
        self.debug_ids.borrow_mut().put(key, (Instant::now(), artifact.clone()));
        Ok(artifact)
    }

    /// The artifact's map, `None` when its file is gone or holds no valid map.
    async fn map(&self, project: &str, artifact: &Artifact) -> Result<Option<Rc<SourceMap>>, String> {
        let key = (project.to_owned(), artifact.id.clone(), artifact.checksum.clone());
        if let Some(map) = self.parsed.borrow_mut().get(&key) {
            return Ok(Some(map.clone()));
        }
        let storage = match &self.storage.errors {
            Some(dsn) if !dsn.expose().trim().is_empty() => {
                Storage { device: String::new(), connection: Some(dsn.clone()), ..self.storage.clone() }
            }
            _ => self.storage.clone(),
        };
        let device = build_device(&storage, &format!("{}/app-{project}", self.root))?;
        let path = device.path(&format!("{}/{}", artifact.release, artifact.file));
        if !device.exists(&path).await.map_err(|e| e.to_string())? {
            return Ok(None);
        }
        let body = device.read(&path, 0, None, None, None).await.map_err(|e| e.to_string())?;
        let bytes = body.bytes().await.map_err(|e| e.to_string())?;
        let Ok(map) = sourcemaps::parse(&bytes) else { return Ok(None) };
        let map = Rc::new(map);
        self.parsed.borrow_mut().put(key, map.clone());
        Ok(Some(map))
    }
}
