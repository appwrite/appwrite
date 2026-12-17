//! Single-write verification. Compare the insert image or the PATCH response
//! and locked pre-update values with the committed writer row.
//! Neither cache contents nor a second schema lookup participate in the check.

use std::cell::RefCell;

use utopia_query::schema::ColumnType;

use super::Database;
use super::filters::{key_text, values_equal};
use crate::attribute::Attribute;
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

/// Only branch names and top-level field keys are exposed to diagnostics.
/// Neither writer image nor the expected document implements Debug here.
pub struct Mismatch {
    snapshot: Snapshot,
    first: Document,
    fields: Vec<(&'static str, String)>,
}

impl Mismatch {
    /// Comparison branches and differing keys, never values.
    pub fn fields(&self) -> &[(&'static str, String)] {
        &self.fields
    }

    /// Compare the two writer images directly, including same-version edits.
    /// SQL permission aggregates have no guaranteed ordering.
    pub async fn changed(&self) -> Result<bool> {
        let mut next = self.snapshot.read().await?;
        if next.is_empty() {
            return Ok(true);
        }
        let mut first = self.first.clone();
        let same_grants = physical_grants(&mut first)? == physical_grants(&mut next)?;
        Ok(!same_grants || !values_equal(&Value::Array(first.into_array()), &Value::Array(next.into_array())))
    }
}

/// PATCH can echo an integer where the writer returns a double. Compare
/// exactly in a wider integer type so rounding beyond 2^53 or saturating
/// at i64::MAX cannot hide a different stored value.
fn patch_value_matches(attribute: &Attribute, stored: &Value, expected: &Value) -> bool {
    if !matches!(attribute.kind, ColumnType::Float | ColumnType::Double) {
        return values_equal(stored, expected);
    }
    let same = |actual: &Value, input: &Value| match (actual, input) {
        (Value::Float(f), Value::Int(i)) => f.fract() == 0.0 && *f as i128 == i128::from(*i),
        _ => values_equal(actual, input),
    };
    if attribute.array
        && let (Value::Array(a), Value::Array(b)) = (stored, expected)
    {
        return a.len() == b.len() && a.iter().zip(b.iter()).all(|((ka, va), (kb, vb))| ka == kb && same(va, vb));
    }
    same(stored, expected)
}

fn physical_grants(row: &mut Document) -> Result<Option<Vec<String>>> {
    let Some(rows) = row.remove("$readbackGrants") else { return Ok(None) };
    let pairs: Vec<(String, String)> = match rows {
        Value::Null => Vec::new(),
        _ => serde_json::from_str(&to_text(&rows)).map_err(|_| crate::Error::database("Invalid grant rows"))?,
    };
    let mut grants: Vec<_> = pairs.into_iter().map(|(kind, role)| format!(r#"{kind}("{role}")"#)).collect();
    grants.sort_unstable();
    Ok(Some(grants))
}

impl Snapshot {
    /// Only verify the intended parent, never a nested insert.
    pub fn is_target(&self, table: &str, id: &str) -> bool {
        self.collection.id() == table && self.document.id() == id
    }

    /// One uncached lookup on the original writer, outside the transaction.
    async fn read(&self) -> Result<Document> {
        let adapter = self.db.adapter();
        let read = adapter.get_document(&self.collection, self.document.id(), Vec::new(), false);
        WRITER_READBACK.scope(self.patch.is_some(), adapter.state().tenant().with(self.tenant.clone(), read)).await
    }

    /// Compare once without a follow-up read.
    pub async fn verify(self) -> Result<Verdict> {
        Ok(self.diagnose().await?.0)
    }

    /// Retain the first writer image only for a mismatch.
    pub async fn diagnose(self) -> Result<(Verdict, Option<Mismatch>)> {
        let first = self.read().await?;
        if first.is_empty() {
            return Ok((Verdict::Missing, None));
        }
        let mut fields = Vec::new();
        let verdict = self.compare(first.clone(), &mut fields).await?;
        let detail = (verdict == Verdict::Mismatch).then_some(Mismatch { snapshot: self, first, fields });
        Ok((verdict, detail))
    }

    async fn compare(&self, stored: Document, fields: &mut Vec<(&'static str, String)>) -> Result<Verdict> {
        // Inserts retain their encoded storage image. PATCH returns a decoded
        // document, so decode the writer row only after checking its version.
        let cast = |row| self.db.casting(&self.collection, self.db.cast_after_document(&self.collection, row)?);
        let expected = if self.patch.is_some() { self.document.clone() } else { cast(self.document.clone())? };
        let mut actual = cast(stored)?;
        if expected.id() != actual.id() {
            fields.push(("identity", "$id".into()));
        }
        if expected.tenant() != actual.tenant() {
            fields.push(("tenant", "$tenant".into()));
        }
        if !fields.is_empty() {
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
        if before != after {
            fields.push(("timestamp", "$updatedAt".into()));
        }
        if format_tz(expected.created_at()) != format_tz(actual.created_at()) {
            fields.push(("timestamp", "$createdAt".into()));
        }
        if grants != stored_grants {
            fields.push(("permissions", "$permissions".into()));
        }
        if let Some(patch) = &self.patch {
            if physical_grants(&mut actual)?.is_some_and(|physical| physical != grants) {
                fields.push(("grant_rows", "$permissions".into()));
            }
            let mut intended = if patch.requested.has("$permissions") {
                patch.requested.permissions()?
            } else {
                patch.old.permissions()?
            };
            intended.sort_unstable();
            if grants != intended {
                fields.push(("intended_grants", "$permissions".into()));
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
                            fields.push(("relationship", key.clone()));
                        }
                    }
                    continue;
                }
                if !patch_value_matches(attribute, stored, expected.get_or(key, &Value::Null)) {
                    fields.push(("attribute", key.clone()));
                }
                if attribute.filters.iter().any(|f| f == "encrypt") {
                    // A decoding failure is false, never authenticated plaintext.
                    let invalid = match stored {
                        Value::Bool(false) => true,
                        Value::Array(items) => items.values().any(|v| matches!(v, Value::Bool(false))),
                        _ => false,
                    };
                    if invalid || (!patch.requested.has(key) && !values_equal(stored, old)) {
                        fields.push(("encryption", key.clone()));
                    }
                }
            }
        } else {
            // SQL returns NULL for omitted nullable columns. Check both directions.
            let left = expected.attributes();
            let right = actual.attributes();
            for (key, value) in left.iter() {
                if !values_equal(value, right.get(&key.to_owned()).unwrap_or(&Value::Null)) {
                    fields.push(("attribute", key_text(&key)));
                }
            }
            for (key, value) in right.iter() {
                if !matches!(value, Value::Null) && !left.contains_key(&key.to_owned()) {
                    fields.push(("unexpected_attribute", key_text(&key)));
                }
            }
        }
        Ok(if fields.is_empty() { Verdict::Match } else { Verdict::Mismatch })
    }
}
