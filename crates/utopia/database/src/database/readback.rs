//! Single-create verification. Capture the adapter's in-memory document with
//! its assigned sequence, before relationship expansion and API decoration.
//! Neither cache contents nor a second schema lookup participate in the check.

use std::cell::RefCell;

use super::Database;
use super::filters::values_equal;
use crate::collection::Collection;
use crate::datetime::format_tz;
use crate::document::Document;
use crate::error::Result;
use crate::value::{Value, to_text};

utopia_async::task_local! {
    static CAPTURE: RefCell<Option<Created>>;
    pub(crate) static WRITER_READBACK: ();
}

/// A single in-memory insert, opaque so no document or identifier is logged.
pub struct Created {
    db: Database,
    collection: Collection,
    document: Document,
    tenant: Value,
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
            }));
        });
    }
}

/// A comparison with the writer. An error yields no verdict.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// Same document and permissions.
    Match,
    /// Same version with different contents.
    Mismatch,
    /// Replaced or updated since the insert.
    Changed,
    /// The writer found no row.
    Missing,
}

impl Created {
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
        let stored = WRITER_READBACK.scope((), adapter.state().tenant().with(self.tenant, read)).await?;
        if stored.is_empty() {
            return Ok(Verdict::Missing);
        }

        // Apply the same type conversions to both storage images. Compare
        // encoded fields directly, without running arbitrary decode filters.
        let cast = |row| self.db.casting(&self.collection, self.db.cast_after_document(&self.collection, row)?);
        let expected = cast(self.document)?;
        let actual = cast(stored)?;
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
        // SQL returns NULL for omitted nullable columns. Key order differs
        // between the input and SELECT *, so compare both directions by key.
        let left = expected.attributes();
        let right = actual.attributes();
        let same = before == after
            && format_tz(expected.created_at()) == format_tz(actual.created_at())
            && grants == stored_grants
            && left.iter().all(|(key, value)| values_equal(value, right.get(&key.to_owned()).unwrap_or(&Value::Null)))
            && right.iter().all(|(key, value)| matches!(value, Value::Null) || left.contains_key(&key.to_owned()));
        Ok(if same { Verdict::Match } else { Verdict::Mismatch })
    }
}
