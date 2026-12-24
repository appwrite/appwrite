//! A user has one presence, so two requests that write it at once end in one row.
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::list_cache::ListCache;
use appwrite_core::{Error, ErrorType};
use utopia_database::capability::Capability;
use utopia_database::{Database, Document, Kind, Query, Result};

pub const PRESENCES: &str = "presenceLogs";

const HASH: &str = "permissionsHash";

pub struct Stored {
    pub presence: Document,
    pub is_new: bool,
    /// Its permissions differ from those of the presence it replaced.
    pub is_regranted: bool,
}

impl Stored {
    fn created(presence: Document) -> Self {
        Self { presence, is_new: true, is_regranted: false }
    }

    fn unchanged(presence: Document) -> Self {
        Self { presence, is_new: false, is_regranted: false }
    }

    fn replaced(previous: &Document, presence: Document) -> Self {
        let hash = previous.string(HASH);
        let is_regranted = hash.is_some() && hash != presence.string(HASH);
        Self { presence, is_new: false, is_regranted }
    }
}

/// Creates the user's presence, or replaces the one they have, which keeps its ID. `None` when that
/// one was deleted meanwhile.
pub async fn upsert(db: &Database, presence: Document) -> Result<Option<Stored>> {
    if !db.adapter().supports(Capability::UpsertOnUniqueIndex) {
        return match transact(db, &presence).await {
            // Another request may have created the user's presence first: replace that one. The
            // failed create ended the transaction, so this takes a new one.
            Err(error) if error.is_a(Kind::Duplicate) => transact(db, &presence).await,
            stored => stored,
        };
    }

    let mut existing = current(db, &presence).await?;
    if existing.is_empty() {
        // A create, so a row another request adds meanwhile is a duplicate and not overwritten.
        match db.create_document(PRESENCES, presence.clone()).await {
            Ok(presence) => return Ok(Some(Stored::created(presence))),
            Err(error) if error.is_a(Kind::Duplicate) => {
                existing = current(db, &presence).await?;
                // The ID is another user's presence.
                if existing.is_empty() {
                    return Err(error);
                }
            }
            Err(error) => return Err(error),
        }
    }
    let mut presence = presence;
    presence.put("$id", existing.id().into());

    replace(db, presence).await.map(Some)
}

/// Upserts the presence and reports what the upsert returns.
async fn replace(db: &Database, presence: Document) -> Result<Stored> {
    let id = presence.id().to_owned();
    let mut stored = None;
    let mut record = |(presence, previous): (Document, Option<Document>)| {
        stored = Some(match previous {
            Some(previous) => Stored::replaced(&previous, presence),
            // Deleted since it was read.
            None => Stored::created(presence),
        });
        Ok(())
    };
    db.upsert_documents(PRESENCES, vec![presence], 1, Some(&mut record), None).await?;

    match stored {
        Some(stored) => Ok(stored),
        // Nothing changed, so nothing was written.
        None => Ok(Stored::unchanged(db.get_document(PRESENCES, &id, Vec::new(), false).await?)),
    }
}

async fn transact(db: &Database, presence: &Document) -> Result<Option<Stored>> {
    db.with_transaction(|| locked(db.clone(), presence.clone())).await
}

async fn locked(db: Database, mut presence: Document) -> Result<Option<Stored>> {
    let existing = current(&db, &presence).await?;
    if existing.is_empty() {
        return Ok(Some(Stored::created(db.create_document(PRESENCES, presence).await?)));
    }
    let existing = db.get_document(PRESENCES, existing.id(), Vec::new(), true).await?;
    if existing.is_empty() {
        return Ok(None);
    }
    presence.put("$id", existing.id().into());

    let presence = db.update_document(PRESENCES, existing.id(), presence).await?;
    Ok(Some(Stored::replaced(&existing, presence)))
}

/// The user's presence, whoever may read it.
async fn current(db: &Database, presence: &Document) -> Result<Document> {
    let user = presence.string_or_empty("userId");
    db.authorization().skip(db.find_one(PRESENCES, vec![Query::equal("userId", [user])])).await
}

/// Drops the cached lists: they hold rows as their readers could see them before the write.
pub async fn purge(db: &Database) {
    ListCache::purge_after_write(db, PRESENCES).await;
}

/// What a refused write of the presence `id` answers.
pub fn refusal(error: utopia_database::Error, id: &str) -> Error {
    if error.is_a(Kind::Duplicate) {
        return Error::with_params(ErrorType::PresenceAlreadyExists, &[id]);
    }
    if error.is_a(Kind::NotFound) {
        return Error::new(ErrorType::PresenceNotFound);
    }
    if error.is_a(Kind::Structure) {
        return Error::with_message(ErrorType::DocumentInvalidStructure, error.message().to_owned());
    }
    if error.is_a(Kind::Conflict) {
        return Error::with_message(ErrorType::DocumentUpdateConflict, error.message().to_owned());
    }
    error.into()
}
