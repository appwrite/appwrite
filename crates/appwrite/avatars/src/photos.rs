//! User and team photos: the sources one can come from, and the photo an upload or a deletion stores.

use bytes::Bytes;
use php_std::datetime::{DateTime, TzInfo};
use serde_json::{Map, Value as Json, json};
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Kind, Query, Value};
use utopia_image::{Canvas, Limits, OutputFormat, Transform};
use utopia_storage::validator::{FileExt, FileSize};
use utopia_storage::{Device, Metadata};
use utopia_validators::object::Validator;

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ActionContext;
use appwrite_core::response_cache::{self, Entry, Store};
use appwrite_core::upload::File;
use appwrite_core::{Error, ErrorType, Result, database, device, event};

use crate::remote::Remote;
use crate::render;

/// Whose photo it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Owner {
    User,
    Team,
}

impl Owner {
    /// `APP_STORAGE_USER_PHOTOS` and `APP_STORAGE_TEAM_PHOTOS`. Bucket IDs cannot start with an
    /// underscore, and a team and a user can share an ID.
    fn folder(self) -> &'static str {
        match self {
            Self::User => "_photos",
            Self::Team => "_photos_teams",
        }
    }

    fn collection(self) -> &'static str {
        match self {
            Self::User => "users",
            Self::Team => "teams",
        }
    }

    /// The `resource` of the cached photos of `id`, all of [`CACHED`] type.
    fn resource(self, id: &str) -> String {
        match self {
            Self::User => format!("user/{id}"),
            Self::Team => format!("team/{id}"),
        }
    }

    fn missing(self) -> Error {
        Error::new(match self {
            Self::User => ErrorType::UserNotFound,
            Self::Team => ErrorType::TeamNotFound,
        })
    }

    fn path(self, device: &dyn Device, id: &str, photo_id: &str) -> String {
        device.path(&format!("{}/{id}/{photo_id}", self.folder()))
    }
}

/// The `resourceType` of a cached photo.
const CACHED: &str = "photos";

/// How a photo is sent.
#[derive(Clone, Copy)]
pub(crate) struct Rendition {
    pub width: u32,
    pub height: u32,
    pub quality: u32,
    pub output: OutputFormat,
}

impl Rendition {
    /// The photo as asked for, or as it is when it cannot be decoded.
    pub(crate) async fn render(self, photo: Bytes, limits: Limits) -> Bytes {
        self.convert(photo.clone(), limits).await.unwrap_or(photo)
    }

    async fn convert(self, photo: Bytes, limits: Limits) -> Option<Bytes> {
        let rendered = utopia_async::spawn_blocking(move || self.encode(Canvas::decode(&photo, limits)?)).await;
        rendered.ok()?.ok().map(Bytes::from)
    }

    /// The response cache's key of the photo as asked for. An upload has a new `photo_id`, so an
    /// entry is never another photo's.
    fn key(self, project_id: &str, owner: Owner, id: &str, photo_id: &str) -> String {
        let params = Map::from_iter([
            ("width".to_owned(), json!(self.width)),
            ("height".to_owned(), json!(self.height)),
            ("quality".to_owned(), json!(self.quality)),
            ("output".to_owned(), json!(self.output.mime_type())),
        ]);
        response_cache::identifier(&format!("{}/{id}/{photo_id}", owner.folder()), &params, None, project_id)
    }

    /// `Initials`, then `Fallback`, which always has a photo.
    pub(crate) async fn draw(self, ctx: &ActionContext<'_>, owner: Owner, name: &str) -> Result<Bytes> {
        let font = ctx.avatar_font();
        let name = name.to_owned();
        let drawn = utopia_async::spawn_blocking(move || {
            if let Some(font) = font {
                let letters = render::letters(&name, &font)?;
                if !letters.is_empty() {
                    return self.encode(render::initials(letters, font, self.width, self.height, render::SURFACE)?);
                }
            }
            self.encode(render::placeholder(owner, side(self.width), side(self.height))?)
        });
        let drawn = drawn.await.map_err(|e| Error::internal(e.to_string()))?;
        drawn.map(Bytes::from).map_err(|e| Error::internal(e.to_string()))
    }

    fn encode(self, mut canvas: Canvas) -> utopia_image::Result<Vec<u8>> {
        if self.width > 0 || self.height > 0 {
            let (width, height) = (side(self.width), side(self.height));
            canvas = canvas.apply(Transform { width, height, ..Transform::default() })?;
        }
        canvas.encode(self.output, u8::try_from(self.quality).ok())
    }
}

/// A side of a photo in pixels, where 0 is the default.
fn side(side: u32) -> u32 {
    if side == 0 { 256 } else { side }
}

/// `Custom`: the photo the user or team uploaded, as asked for. An upload can take a hundred times
/// longer to decode than to send, so what is rendered from it is cached.
pub(crate) async fn uploaded(
    ctx: &mut ActionContext<'_>,
    owner: Owner,
    id: &str,
    photo_id: &str,
    rendition: Rendition,
) -> Result<Option<Bytes>> {
    if photo_id.is_empty() {
        return Ok(None);
    }
    let project_id = ctx.project().id.clone();
    let key = rendition.key(&project_id, owner, id, photo_id);
    let store = Store::of(&ctx.config().storage_cache, &project_id, &key)?;
    let db = ctx.db()?;
    let shadow = ctx.is_shadow();
    if !shadow && let Some(photo) = db.authorization().skip(cached(&db, &store, &key)).await? {
        return Ok(Some(photo));
    }

    let device = device::files(&project_id)?;
    let path = owner.path(device.as_ref(), id, photo_id);
    if !device.exists(&path).await? {
        return Ok(None);
    }
    let body = device.read(&path, 0, None, None, None).await?;
    let photo = body.bytes().await.map_err(|e| Error::internal(e.to_string()))?;
    let Some(rendered) = rendition.convert(photo.clone(), render::limits(ctx)).await else {
        return Ok(Some(photo));
    };
    if !shadow {
        let entry = Entry {
            key,
            resource: Some(owner.resource(id)),
            resource_type: Some(CACHED.to_owned()),
            mime_type: rendition.output.mime_type().to_owned(),
            payload: rendered.clone(),
            missed: true,
        };
        utopia_async::spawn(async move {
            db.authorization().skip(entry.write(&db, &store)).await;
        });
    }
    Ok(Some(rendered))
}

/// The cached photo, when it has both its record and its bytes. A read never records an entry
/// again: the deletes worker may have removed it since. `db` skips authorization.
async fn cached(db: &Database, store: &Store, key: &str) -> Result<Option<Bytes>> {
    let log = db.get_document("cache", key, Vec::new(), false).await?;
    if log.is_empty() {
        return Ok(None);
    }
    let Some(photo) = store.load(key).await else { return Ok(None) };
    let now = Timestamp::now();
    if log.datetime("accessedAt").is_none_or(|at| at < now.add_seconds(-response_cache::UPDATE)) {
        let mut updates = Document::default();
        updates.put("accessedAt", now.into());
        db.update_document("cache", key, updates).await?;
        // Refreshes the entry's time, which the TTL reads.
        store.save(key, &photo).await;
    }
    Ok(Some(photo))
}

/// `OAuth2`: the photo of one of the user's identities, the last updated first.
pub(crate) async fn identity(db: &Database, remote: &Remote, user_id: &str) -> Result<Option<Bytes>> {
    let queries = vec![
        Query::equal("userId", [user_id]),
        Query::is_not_null("photo"),
        Query::order_desc("$updatedAt", None),
        Query::limit(10),
    ];
    for identity in db.find("identities", queries, utopia_database::PermissionType::Read).await? {
        let url = identity.string_or_empty("photo");
        if url.is_empty() {
            continue;
        }
        if let Some(photo) = remote.photo(&url).await {
            return Ok(Some(photo));
        }
    }
    Ok(None)
}

/// `Gravatar` and `Libavatar`, by the SHA-256 of an email address.
pub(crate) async fn registered(
    remote: &Remote,
    email_hash: &str,
    width: u32,
    height: u32,
    rating: &str,
) -> Option<Bytes> {
    if email_hash.is_empty() {
        return None;
    }
    let size = side(width.max(height));
    let gravatar = format!("https://www.gravatar.com/avatar/{email_hash}?s={size}&d=404&r={rating}");
    if let Some(photo) = remote.photo(&gravatar).await {
        return Some(photo);
    }
    // Without `gravatarproxy=n` Libravatar redirects twice to look the hash up at Gravatar again.
    let libravatar =
        format!("https://seccdn.libravatar.org/avatar/{email_hash}?s={size}&d=404&r={rating}&gravatarproxy=n");
    remote.photo(&libravatar).await
}

/// A photo as a request sends it.
pub(crate) struct Upload {
    pub file: Option<Json>,
    /// The request carries one chunk of the file.
    pub chunked: bool,
}

impl Upload {
    /// The photo and its MIME type.
    pub(crate) async fn read(self) -> Result<(Bytes, &'static str)> {
        /// `APP_LIMIT_UPLOAD_CHUNK_SIZE`.
        const MAX_SIZE: i64 = 5 * 1024 * 1024;

        if self.chunked {
            let message = "Photo must be sent in a single request";
            return Err(Error::with_message(ErrorType::StorageInvalidContentRange, message));
        }
        let file = File::try_from(&self.file.ok_or_else(|| Error::new(ErrorType::StorageFileEmpty))?)?;
        let size = match utopia_async::fs::metadata(&file.path).await {
            Ok(metadata) if metadata.is_file() => metadata.len() as i64,
            _ => return Err(Error::new(ErrorType::StorageInvalidFile)),
        };
        if !FileExt::new(["png", "jpg", "jpeg", "webp"]).is_valid(&file.name.into()) {
            return Err(Error::with_message(ErrorType::StorageFileTypeUnsupported, "File extension not allowed"));
        }
        if !FileSize::new(MAX_SIZE).is_valid(&size.into()) {
            return Err(Error::with_message(ErrorType::StorageInvalidFileSize, "Photo must be at most 5MB"));
        }
        let photo = utopia_async::fs::read(&file.path).await.map_err(|e| Error::internal(e.to_string()))?;
        match utopia_storage::mime::detect(&photo) {
            mime_type @ ("image/png" | "image/jpeg" | "image/webp") => Ok((photo.into(), mime_type)),
            _ => {
                let message = "Photo must be a PNG, JPEG, or WebP image";
                Err(Error::with_message(ErrorType::StorageFileTypeUnsupported, message))
            }
        }
    }
}

/// The placeholder a deletion stores as a photo, large enough that the usual sizes only ever scale
/// it down. It takes the place of every other source, as an upload does.
pub(crate) async fn placeholder(owner: Owner) -> Result<Bytes> {
    const SIDE: u32 = 1024;
    let drawn =
        utopia_async::spawn_blocking(move || render::placeholder(owner, SIDE, SIDE)?.encode(OutputFormat::Png, None))
            .await;
    let drawn = drawn.map_err(|e| Error::internal(e.to_string()))?;
    drawn.map(Bytes::from).map_err(|e| Error::internal(e.to_string()))
}

/// Stores `photo` as the photo of `current`, a user or a team, in place of the one it had.
/// Returns the user or team as updated.
///
/// The file goes up before the attributes, so a failure at either step leaves the photo as it was.
pub(crate) async fn replace(
    ctx: &mut ActionContext<'_>,
    owner: Owner,
    id: &str,
    mut current: Current,
    photo: Bytes,
    mime_type: &str,
) -> Result<Document> {
    let db = ctx.db()?;
    let device = device::files(&ctx.project().id)?;
    let photo_id = database::unique_id();
    let path = owner.path(device.as_ref(), id, &photo_id);
    let mut changes = Document::default();
    changes.put("photoId", Value::from(photo_id.as_str()));
    changes.put("photoSize", Value::from(photo.len() as i64));

    ctx.commit();
    device.upload(photo.into(), &path, mime_type, 1, 1, &mut Metadata::default()).await?;

    let updated = match update(&db, owner, id, &mut current, changes).await {
        Ok(updated) => updated,
        Err(error) => {
            if let Err(e) = device.delete(&path, false).await {
                tracing::warn!(error = %e, "Failed to remove unused photo");
            }
            return Err(error);
        }
    };

    // The new photo is live, so a file left behind here only waits for the user's or team's
    // deletion to remove the whole folder.
    if !current.photo_id.is_empty() {
        let previous = owner.path(device.as_ref(), id, &current.photo_id);
        let removed = match device.exists(&previous).await {
            Ok(true) => device.delete(&previous, false).await,
            other => other.map(|_| true),
        };
        if !matches!(removed, Ok(true)) {
            tracing::warn!(photo = current.photo_id, "Failed to remove previous photo");
        }
        let project = ctx.project().message_payload();
        let message = event::delete_resource_message(&project, "cacheByResource", &owner.resource(id), CACHED);
        ctx.events().deletes.push(message);
    }
    Ok(updated)
}

/// The photo a user or team has, as last read.
pub(crate) struct Current {
    photo_id: String,
    updated_at: String,
}

impl Current {
    pub(crate) fn of(document: &Document) -> Self {
        Self {
            photo_id: document.string_or_empty("photoId"),
            updated_at: document.updated_at().unwrap_or("now").to_owned(),
        }
    }
}

/// Another upload may have replaced the photo since it was read, so `current`, the one whose file
/// is removed, is read again until the update wins.
async fn update(db: &Database, owner: Owner, id: &str, current: &mut Current, changes: Document) -> Result<Document> {
    const MAX_ATTEMPTS: usize = 5;
    for _ in 0..MAX_ATTEMPTS {
        let read_at = DateTime::new(current.updated_at.as_bytes(), None, &TzInfo::utc())
            .map_err(|e| Error::internal(e.to_string()))?;
        let write = db.update_document(owner.collection(), id, changes.clone());
        match db.with_request_timestamp(Some(read_at), write).await {
            Ok(updated) if updated.is_empty() => return Err(owner.missing()),
            Ok(updated) => return Ok(updated),
            Err(e) if e.is_a(Kind::Conflict) => {}
            Err(e) => return Err(e.into()),
        }
        let document = db.get_document(owner.collection(), id, Vec::new(), false).await?;
        if document.is_empty() {
            return Err(owner.missing());
        }
        *current = Current::of(&document);
    }
    Err(Error::with_message(
        ErrorType::DocumentUpdateConflict,
        "Photo was changed by another request, please try again",
    ))
}
