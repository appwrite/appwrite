//! User and team photos: the sources of `src/Appwrite/AvatarPhotos/Providers`, and the photo
//! `Photo/Base.php` and `Teams/Photo/Base.php` store.

use std::sync::Arc;

use bytes::Bytes;
use php_std::datetime::{DateTime, TzInfo};
use utopia_database::{Database, Document, Kind, Query, Value};
use utopia_image::{Canvas, Limits, OutputFormat, Transform};
use utopia_storage::validator::{FileExt, FileSize};
use utopia_storage::{Device, Metadata};
use utopia_validators::object::Validator;

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{ActionContext, Reply};
use appwrite_core::{Error, ErrorType, Result, database, device};

use crate::http::avatars::params::Upload;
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

/// How a photo is sent.
#[derive(Clone, Copy)]
pub(crate) struct Rendition {
    pub width: u32,
    pub height: u32,
    pub quality: u32,
    pub output: Output,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Output {
    Png,
    Jpg,
    Webp,
}

impl Rendition {
    /// The photo as asked for, or as it is when it cannot be decoded.
    pub(crate) async fn reply(self, ctx: &mut ActionContext<'_>, photo: Vec<u8>) -> Reply {
        let limits = render::limits(ctx);
        let photo = Arc::new(photo);
        let source = photo.clone();
        let rendered = utopia_async::spawn_blocking(move || self.render(&source, limits)).await;
        let photo = match rendered {
            Ok(Ok(rendered)) => rendered,
            _ => Arc::unwrap_or_clone(photo),
        };
        let mime_type = match self.output {
            Output::Png => "image/png",
            Output::Jpg => "image/jpeg",
            Output::Webp => "image/webp",
        };
        // The photo can change at any time.
        ctx.image(mime_type, photo, "private, no-store")
    }

    fn render(self, photo: &[u8], limits: Limits) -> utopia_image::Result<Vec<u8>> {
        let mut canvas = Canvas::decode(photo, limits)?;
        if self.width > 0 || self.height > 0 {
            let side = |side: u32| if side > 0 { side } else { 256 };
            canvas = canvas.apply(Transform {
                width: side(self.width),
                height: side(self.height),
                ..Transform::default()
            })?;
        }
        let format = match self.output {
            Output::Png => OutputFormat::Png,
            Output::Jpg => OutputFormat::Jpeg,
            Output::Webp => OutputFormat::Webp,
        };
        canvas.encode(format, u8::try_from(self.quality).ok())
    }
}

/// `Custom`: the photo the user or team uploaded.
pub(crate) async fn uploaded(project_id: &str, owner: Owner, id: &str, photo_id: &str) -> Result<Option<Vec<u8>>> {
    if photo_id.is_empty() {
        return Ok(None);
    }
    let device = device::files(project_id).map_err(storage_error)?;
    let path = owner.path(device.as_ref(), id, photo_id);
    if !device.exists(&path).await.map_err(storage_error)? {
        return Ok(None);
    }
    let body = device.read(&path, 0, None, None, None).await.map_err(storage_error)?;
    Ok(Some(body.bytes().await.map_err(storage_error)?.to_vec()))
}

/// `OAuth2`: the photo of one of the user's identities, the last updated first.
pub(crate) async fn identity(db: &Database, remote: &Remote, user_id: &str) -> Result<Option<Vec<u8>>> {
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
) -> Option<Vec<u8>> {
    if email_hash.is_empty() {
        return None;
    }
    let size = match width.max(height) {
        0 => 256,
        size => size,
    };
    for service in ["https://www.gravatar.com/avatar/", "https://seccdn.libravatar.org/avatar/"] {
        if let Some(photo) = remote.photo(&format!("{service}{email_hash}?s={size}&d=404&r={rating}")).await {
            return Some(photo);
        }
    }
    None
}

/// `Initials`, then `Fallback`, which always has a photo.
pub(crate) async fn drawn(
    ctx: &ActionContext<'_>,
    owner: Owner,
    name: &str,
    width: u32,
    height: u32,
) -> Result<Vec<u8>> {
    let font = ctx.avatar_font();
    let name = name.to_owned();
    let drawn = utopia_async::spawn_blocking(move || {
        if let Some(font) = font {
            let letters = render::letters(&name, &font)?;
            if !letters.is_empty() {
                return render::initials(letters, font, width, height, render::SURFACE);
            }
        }
        let side = |side: u32| if side > 0 { side } else { 256 };
        render::placeholder(owner, side(width), side(height))
    });
    drawn.await.map_err(|e| Error::internal(e.to_string()))?.map_err(|e| Error::internal(e.to_string()))
}

/// The image of an upload and its MIME type, sent in one request.
pub(crate) async fn sent(upload: Upload) -> Result<(Bytes, &'static str)> {
    /// `APP_LIMIT_UPLOAD_CHUNK_SIZE`.
    const MAX_SIZE: i64 = 5 * 1024 * 1024;

    if upload.chunked {
        return Err(Error::with_message(
            ErrorType::StorageInvalidContentRange,
            "Photo must be sent in a single request",
        ));
    }
    let file = upload.file.ok_or_else(|| Error::new(ErrorType::StorageFileEmpty))?;
    let field = |key: &str| {
        let value = file.get(key)?;
        value.as_str().or_else(|| value.get(0)?.as_str())
    };
    let path = field("tmp_name").unwrap_or_default();
    let size = match utopia_async::fs::metadata(path).await {
        Ok(metadata) if metadata.is_file() => metadata.len() as i64,
        _ => return Err(Error::new(ErrorType::StorageInvalidFile)),
    };
    let name = field("name").unwrap_or_default();
    if !FileExt::new(["png", "jpg", "jpeg", "webp"]).is_valid(&name.into()) {
        return Err(Error::with_message(ErrorType::StorageFileTypeUnsupported, "File extension not allowed"));
    }
    if !FileSize::new(MAX_SIZE).is_valid(&size.into()) {
        return Err(Error::with_message(ErrorType::StorageInvalidFileSize, "Photo must be at most 5MB"));
    }
    let photo = utopia_async::fs::read(path).await.map_err(storage_error)?;
    let mime_type = match utopia_storage::mime::detect(&photo) {
        "image/png" => "image/png",
        "image/jpeg" => "image/jpeg",
        "image/webp" => "image/webp",
        _ => {
            let message = "Photo must be a PNG, JPEG, or WebP image";
            return Err(Error::with_message(ErrorType::StorageFileTypeUnsupported, message));
        }
    };
    Ok((photo.into(), mime_type))
}

/// The placeholder a deletion stores as a photo, large enough that the usual sizes only ever scale
/// it down. It takes the place of every other source, as an upload does.
pub(crate) async fn placeholder(owner: Owner) -> Result<Bytes> {
    const SIDE: u32 = 1024;
    let drawn = utopia_async::spawn_blocking(move || render::placeholder(owner, SIDE, SIDE)).await;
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
    let device = device::files(&ctx.project().id).map_err(storage_error)?;
    let photo_id = database::unique_id();
    let path = owner.path(device.as_ref(), id, &photo_id);
    let mut changes = Document::default();
    changes.put("photoId", Value::from(photo_id.as_str()));
    changes.put("photoSize", Value::from(photo.len() as i64));

    ctx.commit();
    device.upload(photo.into(), &path, mime_type, 1, 1, &mut Metadata::default()).await.map_err(storage_error)?;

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

fn storage_error(error: impl std::fmt::Display) -> Error {
    Error::internal(error.to_string())
}
