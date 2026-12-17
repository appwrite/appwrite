//! Single-write verification. Compare the insert image or the PATCH response
//! and locked pre-update values with the committed writer row.
//! Neither cache contents nor a second schema lookup participate in the check.

use std::cell::RefCell;

use super::Database;
use super::filters::values_equal;
use crate::collection::Collection;
use crate::datetime::format_tz;
use crate::document::Document;
use crate::error::Result;
use crate::relationship::RelationshipSide;
use crate::value::{Ext, Value, to_text};

utopia_async::task_local! {
    static CAPTURE: RefCell<Option<Created>>;
    static UPDATE: RefCell<Option<(Database, Collection, Value, Patch)>>;
    pub(crate) static WRITER_READBACK: bool;
}

/// The original name for an insert snapshot.
pub type Created = Snapshot;

/// A single in-memory write, opaque so no document or identifier is logged.
pub struct Snapshot {
    db: Database,
    collection: Collection,
    document: Document,
    tenant: Value,
    patch: Option<Patch>,
}

struct Patch {
    old: Document,
    requested: Document,
}

/// Capture the last single insert of a create operation. The outer insert
/// follows nested inserts. Discard the snapshot unless the operation commits.
pub async fn capture<F: Future>(write: F) -> (F::Output, Option<Created>) {
    CAPTURE
        .scope(RefCell::default(), async {
            let result = write.await;
            (result, CAPTURE.with(RefCell::take))
        })
        .await
}

pub(super) fn observe(db: &Database, collection: &Collection, batch: &[Document]) {
    if let [document] = batch {
        let _ = CAPTURE.try_with(|slot| {
            slot.replace(Some(Created {
                db: db.clone(),
                collection: collection.clone(),
                document: document.clone(),
                tenant: db.tenant(),
                patch: None,
            }));
        });
    }
}

/// Capture the locked pre-image and the exact document returned by PATCH.
/// A nested update during a create must not replace the insert snapshot.
pub async fn capture_update<F: Future<Output = Result<Document>>>(write: F) -> (Result<Document>, Option<Snapshot>) {
    UPDATE
        .scope(RefCell::default(), async {
            let result = write.await;
            let snapshot = result.as_ref().ok().and_then(|response| {
                let (db, collection, tenant, patch) = UPDATE.with(RefCell::take)?;
                if patch.old.id() != response.id() {
                    return None;
                }
                Some(Snapshot { db, collection, tenant, document: response.clone(), patch: Some(patch) })
            });
            (result, snapshot)
        })
        .await
}

pub(super) fn observe_update(db: &Database, collection: &Collection, old: &Document, requested: &Document) {
    let _ = UPDATE.try_with(|slot| {
        let patch = Patch { old: old.clone(), requested: requested.clone() };
        slot.replace(Some((db.clone(), collection.clone(), db.tenant(), patch)));
    });
}

/// A comparison with the writer. An error yields no verdict.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// Same document and permissions.
    Match,
    /// Same version with different contents.
    Mismatch,
    /// Replaced or updated since the write.
    Changed,
    /// The writer found no row.
    Missing,
}

impl Snapshot {
    /// Only verify the intended parent, never a nested insert.
    pub fn is_target(&self, table: &str, id: &str) -> bool {
        self.collection.id() == table && self.document.id() == id
    }

    /// One primary-key lookup on the original writer, outside the request's
    /// transaction. The readback scope bypasses replicas
    /// without locking the row or extending the sticky window. No cache, query hooks or events.
    pub async fn verify(self) -> Result<Verdict> {
        let adapter = self.db.adapter();
        let read = adapter.get_document(&self.collection, self.document.id(), Vec::new(), false);
        let stored =
            WRITER_READBACK.scope(self.patch.is_some(), adapter.state().tenant().with(self.tenant, read)).await?;
        if stored.is_empty() {
            return Ok(Verdict::Missing);
        }

        // Inserts retain their encoded storage image. PATCH returns a decoded
        // document, so decode the writer row only after checking its version.
        let cast = |row| self.db.casting(&self.collection, self.db.cast_after_document(&self.collection, row)?);
        let expected = if self.patch.is_some() { self.document } else { cast(self.document)? };
        let mut actual = cast(stored)?;
        if expected.id() != actual.id() || expected.tenant() != actual.tenant() {
            return Ok(Verdict::Mismatch);
        }
        let before = format_tz(expected.updated_at());
        let after = format_tz(actual.updated_at());
        if expected.sequence().map(to_text) != actual.sequence().map(to_text) || after > before {
            return Ok(Verdict::Changed);
        }
        let mut grants = expected.permissions()?;
        let mut stored_grants = actual.permissions()?;
        grants.sort_unstable();
        stored_grants.sort_unstable();
        if before != after
            || format_tz(expected.created_at()) != format_tz(actual.created_at())
            || grants != stored_grants
        {
            return Ok(Verdict::Mismatch);
        }
        if let Some(patch) = self.patch {
            if let Some(rows) = actual.remove("$readbackGrants") {
                let pairs: Vec<(String, String)> = match rows {
                    Value::Null => Vec::new(),
                    _ => serde_json::from_str(&to_text(&rows))
                        .map_err(|_| crate::Error::database("Invalid grant rows"))?,
                };
                let mut physical: Vec<_> =
                    pairs.into_iter().map(|(kind, role)| format!(r#"{kind}("{role}")"#)).collect();
                physical.sort_unstable();
                if physical != grants {
                    return Ok(Verdict::Mismatch);
                }
            }
            let mut intended = if patch.requested.has("$permissions") {
                patch.requested.permissions()?
            } else {
                patch.old.permissions()?
            };
            intended.sort_unstable();
            if grants != intended {
                return Ok(Verdict::Mismatch);
            }
            actual = self.db.decode(&self.collection, actual, &[]).await?;
            // Only persisted columns participate. API decoration adds parent IDs
            // and expands links, but live PATCH cannot change a relationship.
            for attribute in self.collection.attributes()? {
                let key = &attribute.key;
                let stored = actual.get_or(key, &Value::Null);
                let old = patch.old.get_or(key, &Value::Null);
                if let Some(link) = &attribute.relationship {
                    if link.has_column(attribute.side.unwrap_or(RelationshipSide::Parent)) {
                        let same = match old {
                            Value::Ext(Ext::Document(row)) => values_equal(stored, &Value::from(row.id())),
                            _ => values_equal(stored, old),
                        };
                        if !same {
                            return Ok(Verdict::Mismatch);
                        }
                    }
                    continue;
                }
                if !values_equal(stored, expected.get_or(key, &Value::Null)) {
                    return Ok(Verdict::Mismatch);
                }
                if attribute.filters.iter().any(|f| f == "encrypt") {
                    // A decoding failure is false, never authenticated plaintext.
                    let invalid = match stored {
                        Value::Bool(false) => true,
                        Value::Array(items) => items.values().any(|v| matches!(v, Value::Bool(false))),
                        _ => false,
                    };
                    if invalid || (!patch.requested.has(key) && !values_equal(stored, old)) {
                        return Ok(Verdict::Mismatch);
                    }
                }
            }
            return Ok(Verdict::Match);
        }
        // SQL returns NULL for omitted nullable columns. Key order differs
        // between the input and SELECT *, so compare both directions by key.
        let left = expected.attributes();
        let right = actual.attributes();
        let same =
            left.iter().all(|(key, value)| values_equal(value, right.get(&key.to_owned()).unwrap_or(&Value::Null)))
                && right.iter().all(|(key, value)| matches!(value, Value::Null) || left.contains_key(&key.to_owned()));
        Ok(if same { Verdict::Match } else { Verdict::Mismatch })
    }
}
