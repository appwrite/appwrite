//! Single-write verification. Compare the insert image or the PATCH response
//! and locked pre-update values with the committed writer row.
//! Neither cache contents nor a second schema lookup participate in the check.

use std::cell::{Cell, RefCell};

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
    static LINK: Link;
    static CAPTURE: RefCell<Capture>;
    static INSERTED: Cell<Option<u64>>;
    static ROW: RowCapture;
    static UPDATE: RefCell<Option<(Database, Collection, Value, Patch, &'static str)>>;
    pub(crate) static WRITER_READBACK: bool;
}

#[derive(Default)]
struct Capture {
    /// The table and ID [`capture_create`] waits for.
    target: Option<(String, String)>,
    snapshot: Option<Created>,
    inserted: Option<u64>,
}

/// The original name for an insert snapshot.
pub type Created = Snapshot;

/// A single in-memory write, opaque so no document or identifier is logged.
pub struct Snapshot {
    db: Database,
    collection: Collection,
    document: Document,
    tenant: Value,
    inserted: Option<u64>,
    patch: Option<Patch>,
    related: Option<Box<Snapshot>>,
    /// The engine the write ran on, read inside its transaction.
    engine: &'static str,
}

// Scoped to the sampled updateRow target. Never project grants into a
// response, relationship, cache entry or write hook.
struct RowCapture {
    table: String,
    id: String,
    pre: RefCell<Option<GrantPreimage>>,
}

// Only a SQL engine reads grants before a write.
#[cfg_attr(not(any(feature = "postgres", feature = "mariadb", feature = "sqlite")), allow(dead_code))]
pub(super) enum GrantPreimage {
    Coherent,
    Drift(Vec<String>),
    Unavailable,
}

struct Patch {
    pre: Option<GrantPreimage>,
    old: Document,
    requested: Document,
    // Arithmetic returns the previous timestamp even though the adapter writes a new one.
    counter_time: Option<String>,
    /// The row stayed locked from the pre-image read through commit.
    locked: bool,
    /// The caller sent the update's date.
    date_sent: bool,
}

// A sampled one-way write can mutate at most one other row. Its image
// belongs to this task and this transaction attempt, never to the response.
struct Link {
    owner: String,
    table: String,
    image: RefCell<Option<Box<Snapshot>>>,
}

/// Capture the child alongside the outer insert or update. Do not report a
/// parent-only match if the child was not observed or the link differs.
pub async fn capture_link<T>(
    owner: &str,
    key: &str,
    table: &str,
    write: impl Future<Output = (Result<T>, Option<Snapshot>)>,
) -> (Result<T>, Option<Snapshot>) {
    let link = Link { owner: owner.to_owned(), table: table.to_owned(), image: RefCell::default() };
    LINK.scope(link, async {
        let (result, parent) = write.await;
        if result.is_err() {
            return (result, None);
        }
        let snapshot = parent.and_then(|mut parent| {
            let child = LINK.with(|link| link.image.take())?;
            let intended = parent.patch.as_ref().map_or(&parent.document, |p| &p.requested);
            let id = match intended.get(key)? {
                Value::Ext(Ext::Document(row)) => row.id(),
                value => crate::value::as_str(value)?,
            };
            if parent.collection.id() != owner || !child.is_target(table, id) {
                return None;
            }
            parent.related = Some(child);
            Some(parent)
        });
        (result, snapshot)
    })
    .await
}

/// A retried parent may take a different path through the relationship hook.
pub(super) fn begin_links(collection: &Collection) {
    let _ = LINK.try_with(|link| {
        if link.owner == collection.id() {
            link.image.take();
        }
    });
}

pub(super) fn observe_link_insert(db: &Database, collection: &Collection, document: &Document) {
    let _ = LINK.try_with(|link| {
        if link.table == collection.id() {
            link.image.replace(Some(Box::new(insert(db, collection, document))));
        }
    });
}

/// Keep the linked row's locked pre-image separate from its owner's.
/// Leave the normal update future unchanged outside a sampled nested write.
pub(crate) fn track_link_update<'a>(
    table: &str,
    write: super::BoxFuture<'a, Result<Document>>,
) -> super::BoxFuture<'a, Result<Document>> {
    if !LINK.try_with(|link| link.table == table).unwrap_or(false) {
        return write;
    }
    Box::pin(async move {
        let (result, snapshot) = capture_update(write).await;
        let _ = LINK.try_with(|link| link.image.replace(snapshot.map(Box::new)));
        result
    })
}

/// Capture the last single insert of a create operation. The outer insert
/// follows nested inserts. Discard the snapshot unless the operation commits.
pub fn capture<F: Future>(write: F) -> impl Future<Output = (F::Output, Option<Created>)> {
    capture_for(None, write)
}

/// [`capture`] for a write that calls [`Database::create_document`]: only the insert of this row
/// is kept, so a related row the write creates never stands in for it.
pub fn capture_create<F: Future>(
    table: &str,
    id: &str,
    write: F,
) -> impl Future<Output = (F::Output, Option<Created>)> {
    capture_for(Some((table.to_owned(), id.to_owned())), write)
}

// Not an `async fn`: another layer around the write would grow the stack of every captured one.
fn capture_for<F: Future>(
    target: Option<(String, String)>,
    write: F,
) -> impl Future<Output = (F::Output, Option<Created>)> {
    CAPTURE.scope(RefCell::new(Capture { target, ..Capture::default() }), async {
        let result = write.await;
        (result, CAPTURE.with(RefCell::take).snapshot)
    })
}

/// Whether a [`capture`] is waiting for this task's insert.
pub(crate) fn capturing() -> bool {
    CAPTURE.try_with(|_| ()).is_ok()
}

/// Runs an adapter's insert of one document; also returns the sequence the
/// insert drew, if the adapter reports it ([`inserted`]).
pub(super) async fn drawing<F: Future>(insert: F) -> (F::Output, Option<u64>) {
    INSERTED
        .scope(Cell::new(None), async {
            let result = insert.await;
            (result, INSERTED.with(Cell::take).filter(|sequence| *sequence > 0))
        })
        .await
}

/// Whether this task's insert is to report the sequence it draws.
#[cfg(any(feature = "postgres", feature = "mariadb", feature = "sqlite"))]
pub(crate) fn reports_inserted() -> bool {
    capturing() || INSERTED.try_with(|_| ()).is_ok()
}

// Written by the successful SQL INSERT itself. A subsequent get_sequences
// lookup by ID can already refer to a replacement, even before response flush.
#[cfg(any(feature = "postgres", feature = "mariadb", feature = "sqlite"))]
pub(crate) fn inserted(sequence: Option<u64>) {
    let _ = INSERTED.try_with(|slot| slot.set(sequence));
    let _ = CAPTURE.try_with(|slot| slot.borrow_mut().inserted = sequence);
}

pub(super) fn observe(db: &Database, collection: &Collection, batch: &[Document]) {
    if let [document] = batch {
        let _ = CAPTURE.try_with(|slot| {
            let mut capture = slot.borrow_mut();
            let mut snapshot = insert(db, collection, document);
            snapshot.inserted = capture.inserted.take();
            capture.snapshot = Some(snapshot);
        });
    }
}

/// The insert of [`Database::create_document`], when [`capture_create`] waits for this row.
pub(super) fn observe_create(db: &Database, collection: &Collection, document: &Document) {
    let _ = CAPTURE.try_with(|slot| {
        let mut capture = slot.borrow_mut();
        if capture.target.as_ref().is_some_and(|(table, id)| table == collection.id() && id == document.id()) {
            let mut snapshot = insert(db, collection, document);
            // The adapter put the sequence its own insert drew on the document.
            snapshot.inserted = document.sequence().and_then(|sequence| to_text(sequence).parse().ok());
            capture.snapshot = Some(snapshot);
        }
    });
}

fn insert(db: &Database, collection: &Collection, document: &Document) -> Snapshot {
    Snapshot {
        db: db.clone(),
        collection: collection.clone(),
        document: document.clone(),
        tenant: db.tenant(),
        inserted: None,
        patch: None,
        related: None,
        engine: db.adapter().engine_name(),
    }
}

/// Capture the locked pre-image and the exact document returned by PATCH.
/// A nested update during a create must not replace the insert snapshot.
pub async fn capture_update<F: Future<Output = Result<Document>>>(write: F) -> (Result<Document>, Option<Snapshot>) {
    UPDATE
        .scope(RefCell::default(), async {
            let result = write.await;
            let snapshot = result.as_ref().ok().and_then(|response| {
                let (db, collection, tenant, patch, engine) = UPDATE.with(RefCell::take)?;
                if patch.old.id() != response.id() {
                    return None;
                }
                let mut document = response.clone();
                if let Some(time) = &patch.counter_time {
                    document.put(crate::document::UPDATED_AT, Value::from(time.as_str()));
                }
                Some(Snapshot {
                    db,
                    collection,
                    tenant,
                    document,
                    inserted: None,
                    patch: Some(patch),
                    related: None,
                    engine,
                })
            });
            (result, snapshot)
        })
        .await
}

/// Capture the grant projection only for this sampled row PATCH. Ordinary
/// document updates, linked rows and arithmetic retain their existing checks.
pub async fn capture_update_row(
    table: &str,
    id: &str,
    write: impl Future<Output = Result<Document>>,
) -> (Result<Document>, Option<Snapshot>) {
    let row = RowCapture { table: table.to_owned(), id: id.to_owned(), pre: RefCell::default() };
    ROW.scope(row, capture_update(write)).await
}

#[cfg(any(feature = "postgres", feature = "mariadb", feature = "sqlite"))]
pub(crate) fn project_grants(table: &str, id: &str) -> bool {
    ROW.try_with(|row| row.table == table && row.id == id).unwrap_or(false)
}

#[cfg(any(feature = "postgres", feature = "mariadb", feature = "sqlite"))]
pub(crate) fn observe_locked_grants(document: &mut Document) {
    // Remove the private projection even if decoding fails. A diagnostic
    // parsing failure must not change the result of the write.
    let pre = match (physical_grants(document), document.permissions()) {
        (Ok(Some(mut physical)), Ok(mut inline)) => {
            physical.dedup();
            inline.sort_unstable();
            if inline == physical { GrantPreimage::Coherent } else { GrantPreimage::Drift(physical) }
        }
        _ => GrantPreimage::Unavailable,
    };
    ROW.with(|row| row.pre.replace(Some(pre)));
}

pub(super) fn take_grants(table: &str, id: &str) -> Option<GrantPreimage> {
    ROW.try_with(|row| if row.table == table && row.id == id { row.pre.take() } else { None }).ok().flatten()
}

pub(super) fn observe_update(
    db: &Database,
    collection: &Collection,
    old: &Document,
    requested: &Document,
    date_sent: bool,
    pre: Option<GrantPreimage>,
) {
    observe_patch(db, collection, old, Some(requested), date_sent, None, pre);
}

pub(super) fn observe_counter(db: &Database, collection: &Collection, old: &Document, time: &str) {
    observe_patch(db, collection, old, None, false, Some(time), None);
}

fn observe_patch(
    db: &Database,
    collection: &Collection,
    old: &Document,
    requested: Option<&Document>,
    date_sent: bool,
    time: Option<&str>,
    pre: Option<GrantPreimage>,
) {
    let _ = UPDATE.try_with(|slot| {
        let locked = db.adapter().locks_rows();
        let patch = Patch {
            pre: if locked { pre } else { None },
            old: old.clone(),
            requested: requested.cloned().unwrap_or_default(),
            counter_time: time.map(str::to_owned),
            locked,
            date_sent,
        };
        slot.replace(Some((db.clone(), collection.clone(), db.tenant(), patch, db.adapter().engine_name())));
    });
}

/// A comparison with the writer. An error yields no verdict.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// Same document and permissions.
    Match,
    /// Both grant sets still equal their respective locked pre-images.
    DriftPreserved,
    /// Same version with different contents.
    Mismatch,
    /// Same version, and the caller sent the date. Only attributes the request held differ, and
    /// none has its value from before the update. A later update with the same date looks like this.
    SameDate,
    /// Replaced or updated since the write.
    Changed,
    /// The writer found no row after an insert or an unlocked PATCH.
    Missing,
}

/// Only branch names, top-level field keys and [`Label`]s are exposed to diagnostics.
/// Neither writer image nor the expected document implements Debug here.
pub struct Mismatch {
    snapshot: Snapshot,
    first: Document,
    fields: Vec<(&'static str, String)>,
    labels: Vec<Label>,
    /// The row that differs is the one the written row links to.
    linked: bool,
}

/// What is known of an attribute that differs, never its values.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Label {
    /// The attribute's key.
    pub key: String,
    /// The attribute's type.
    pub kind: &'static str,
    /// Whether the attribute is a list.
    pub list: bool,
    /// Whether the update's request held the attribute; `None` for an insert or a counter.
    pub requested: Option<bool>,
    /// Whether the stored value equals the one before the update; `None` for an insert.
    pub stored_is_old: Option<bool>,
}

impl Mismatch {
    /// The engine the write ran on.
    pub fn engine(&self) -> &'static str {
        self.snapshot.engine()
    }

    /// Whether the update held its row lock until commit; `None` for an insert.
    pub fn row_locked(&self) -> Option<bool> {
        self.snapshot.row_locked()
    }

    /// Whether the caller sent the update's date; `None` for an insert.
    pub fn date_sent(&self) -> Option<bool> {
        self.snapshot.patch.as_ref().map(|patch| patch.date_sent)
    }

    /// Comparison branches and differing keys, never values.
    pub fn fields(&self) -> &[(&'static str, String)] {
        &self.fields
    }

    /// The sequence of the row read back, as the write receipts name it.
    pub fn sequence(&self) -> Option<u64> {
        to_text(self.first.sequence()?).parse().ok()
    }

    /// Whether the row read back is the one the written row links to.
    pub fn is_linked(&self) -> bool {
        self.linked
    }

    /// The type and origin of each attribute among [`Mismatch::fields`], never values.
    pub fn labels(&self) -> &[Label] {
        &self.labels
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

/// Keep the integer exact even beyond 2^53 and avoid saturation at i64::MAX.
/// Coordinates can nest inside lines and polygon rings. Preserve keys and order.
fn numeric_match(stored: &Value, expected: &Value) -> bool {
    match (stored, expected) {
        (Value::Float(f), Value::Int(i)) | (Value::Int(i), Value::Float(f)) => {
            f.fract() == 0.0 && *f as i128 == i128::from(*i)
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b.iter()).all(|((ka, va), (kb, vb))| ka == kb && numeric_match(va, vb))
        }
        _ => values_equal(stored, expected),
    }
}

/// Tables made before float attributes became doubles keep single-precision columns, which
/// round what they store. Accept only what such a column returns for the request's number:
/// the nearest single, as MariaDB and MySQL print it (six significant digits), as PostgreSQL
/// prints it (shortest form), or widened by a binary protocol.
fn single_precision_match(stored: &Value, expected: &Value) -> bool {
    let expected = match expected {
        Value::Float(f) => *f,
        // An integer a double cannot hold has already lost digits. Keep that a mismatch.
        Value::Int(i) if (*i as f64) as i128 == i128::from(*i) => *i as f64,
        _ => return false,
    };
    let Value::Float(stored) = stored else { return false };
    let single = expected as f32;
    if !single.is_finite() {
        return false;
    }
    let wide = f64::from(single);
    *stored == wide || format!("{wide:.5e}").parse() == Ok(*stored) || single.to_string().parse() == Ok(*stored)
}

/// A float attribute's stored value against the request's.
fn float_match(stored: &Value, expected: &Value) -> bool {
    numeric_match(stored, expected) || single_precision_match(stored, expected)
}

/// The most units in the last place MySQL may move a number of a JSON column by. It was seen to
/// move one by up to two.
const MYSQL_JSON_UNITS: u64 = 3;

/// A list of floats as MySQL returns it. The list is stored as JSON, whose numbers MySQL parses
/// itself and can return a few units in the last place off. MariaDB keeps the text it was sent.
fn mysql_list_match(stored: &Value, expected: &Value) -> bool {
    let (Value::Array(stored), Value::Array(expected)) = (stored, expected) else { return false };
    stored.len() == expected.len()
        && stored.iter().zip(expected.iter()).all(|((stored_key, stored), (key, expected))| {
            let near = match (stored, expected) {
                (Value::Float(a), Value::Float(b)) => {
                    a.is_finite()
                        && b.is_finite()
                        && a.is_sign_negative() == b.is_sign_negative()
                        && a.to_bits().abs_diff(b.to_bits()) <= MYSQL_JSON_UNITS
                }
                _ => false,
            };
            stored_key == key && (near || numeric_match(stored, expected))
        })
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
    /// Grant consistency at the locked read, without any permission values.
    pub fn grant_pre_state(&self) -> Option<&'static str> {
        match self.patch.as_ref()?.pre.as_ref()? {
            GrantPreimage::Coherent => Some("coherent"),
            GrantPreimage::Drift(_) => Some("drift"),
            GrantPreimage::Unavailable => Some("unknown"),
        }
    }

    /// The engine the write ran on (`mariadb`, `postgres`, ...), for the diagnostic line.
    pub fn engine(&self) -> &'static str {
        self.engine
    }

    /// Whether the update held its row from the pre-image read through commit. `None` for an
    /// insert, which reads no row first.
    pub fn row_locked(&self) -> Option<bool> {
        self.patch.as_ref().map(|patch| patch.locked)
    }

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

    /// Recheck absence only, without comparing fields or fetching access rows.
    pub async fn still_missing(&self) -> Result<bool> {
        Ok(self.read().await?.is_empty())
    }

    /// Compare once without a follow-up read.
    pub async fn verify(self) -> Result<Verdict> {
        Ok(self.diagnose().await?.0)
    }

    /// Retain the first writer image for mismatches and preserved grant drift.
    pub async fn diagnose(self) -> Result<(Verdict, Option<Mismatch>)> {
        let (verdict, mismatch, _) = self.diagnose_retaining_missing().await?;
        Ok((verdict, mismatch))
    }

    /// Only a single insert can be attributed to one delete receipt. A linked
    /// snapshot may report the absence of either row.
    pub fn single_insert_sequence(&self) -> Option<u64> {
        if self.related.is_some() || self.patch.is_some() {
            return None;
        }
        let sequence = self.inserted?;
        let captured = to_text(self.document.sequence()?).parse::<u64>().ok()?;
        (sequence > 0 && sequence == captured).then_some(sequence)
    }

    /// Retain the exact missing target so a caller can recheck it once on the same writer.
    pub async fn diagnose_retaining_missing(mut self) -> Result<(Verdict, Option<Mismatch>, Option<Self>)> {
        let related = self.related.take();
        let parent = self.diagnose_one().await?;
        let Some(child) = related else { return Ok(parent) };
        if matches!(parent.0, Verdict::Mismatch | Verdict::Missing) {
            return Ok(parent);
        }
        // A subsequent change to one row cannot excuse a mismatch on the other.
        let mut result = child.diagnose_one().await?;
        if let Some(detail) = &mut result.1 {
            detail.linked = true;
        }
        let keep = match result.0 {
            Verdict::Match => true,
            Verdict::Mismatch | Verdict::Missing => false,
            _ => parent.0 == Verdict::SameDate,
        };
        Ok(if keep { parent } else { result })
    }

    async fn diagnose_one(self) -> Result<(Verdict, Option<Mismatch>, Option<Self>)> {
        let first = self.read().await?;
        if first.is_empty() {
            // A PATCH that held its row lock until commit found the row, so only a
            // later delete removes it. Without the lock the write may have matched nothing.
            let verdict =
                if self.patch.as_ref().is_some_and(|p| p.locked) { Verdict::Changed } else { Verdict::Missing };
            return Ok((verdict, None, (verdict == Verdict::Missing).then_some(self)));
        }
        let (mut fields, mut labels) = (Vec::new(), Vec::new());
        let verdict = self.compare(first.clone(), &mut fields, &mut labels).await?;
        let detail = matches!(verdict, Verdict::Mismatch | Verdict::SameDate | Verdict::DriftPreserved)
            .then_some(Mismatch { snapshot: self, first, fields, labels, linked: false });
        Ok((verdict, detail, None))
    }

    /// A float attribute's stored value against the request's, as the engine stores it.
    fn float_match(&self, attribute: &Attribute, stored: &Value, expected: &Value) -> bool {
        float_match(stored, expected)
            || (attribute.array && self.engine == "mysql" && mysql_list_match(stored, expected))
    }

    /// The [`Label`] of `attribute`, whose decoded stored value is `stored`.
    fn label(&self, attribute: &Attribute, stored: &Value) -> Label {
        let patch = self.patch.as_ref();
        Label {
            key: attribute.key.clone(),
            kind: attribute.kind.as_str(),
            list: attribute.array,
            requested: patch.filter(|p| p.counter_time.is_none()).map(|p| p.requested.has(&attribute.key)),
            stored_is_old: patch.map(|p| match p.old.get_or(&attribute.key, &Value::Null) {
                Value::Ext(Ext::Document(row)) => values_equal(stored, &Value::from(row.id())),
                old => values_equal(stored, old),
            }),
        }
    }

    async fn compare(
        &self,
        stored: Document,
        fields: &mut Vec<(&'static str, String)>,
        labels: &mut Vec<Label>,
    ) -> Result<Verdict> {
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
        let mut preserved = None;
        if let Some(patch) = &self.patch {
            let mut physical = physical_grants(&mut actual)?;
            if let Some(pre) = &patch.pre {
                let rows = physical.as_mut().ok_or_else(|| crate::Error::database("Missing grant projection"))?;
                rows.dedup();
                if matches!(pre, GrantPreimage::Unavailable) {
                    return Err(crate::Error::database("Invalid grant pre-image"));
                }
                if let GrantPreimage::Drift(previous) = pre
                    && *rows != grants
                {
                    let mut old = patch.old.permissions()?;
                    old.sort_unstable();
                    preserved = Some(*rows == *previous && old == grants);
                }
            }
            if physical.as_ref().is_some_and(|rows| *rows != grants) {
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
            // A filter reads the collection from its document, which the adapter's row does not name.
            actual.put("$collection", Value::from(self.collection.id()));
            actual = self.db.decode(&self.collection, actual, &[]).await?;
            // Only persisted columns participate. API decoration adds parent IDs
            // and expands links. Compare a directly assigned ID against the
            // request and untouched links against the locked row.
            // Linking from the other side keeps this row's version under preserved
            // dates, so a moved link alone means a later write.
            for attribute in self.collection.attributes()? {
                let key = &attribute.key;
                let stored = actual.get_or(key, &Value::Null);
                let old = patch.old.get_or(key, &Value::Null);
                if let Some(link) = &attribute.relationship {
                    if link.has_column(attribute.side.unwrap_or(RelationshipSide::Parent)) {
                        let intended = patch
                            .requested
                            .get(key)
                            .filter(|v| matches!(v, Value::Str(_) | Value::Ext(Ext::Document(_))))
                            .unwrap_or(old);
                        let same = match intended {
                            Value::Ext(Ext::Document(row)) => values_equal(stored, &Value::from(row.id())),
                            _ => values_equal(stored, intended),
                        };
                        if !same {
                            fields.push(("relationship", key.clone()));
                        }
                    }
                    continue;
                }
                let input = expected.get_or(key, &Value::Null);
                let same = if attribute.is_numeric() && !attribute.is_integer() {
                    self.float_match(attribute, stored, input)
                } else if attribute.is_numeric() || attribute.is_spatial() {
                    numeric_match(stored, input)
                } else {
                    values_equal(stored, input)
                };
                if !same {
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
            let schema = self.collection.attributes()?;
            let attributes: std::collections::HashMap<_, _> =
                schema.iter().filter(|a| a.is_numeric() || a.is_spatial()).map(|a| (a.key.as_str(), a)).collect();
            // The other side can move a stored link without changing the
            // owner's timestamp after an insert as well as after a PATCH.
            let difference = |name: String, kind: &'static str| {
                let link = schema.iter().any(|a| {
                    a.key == name
                        && a.relationship
                            .as_ref()
                            .is_some_and(|r| r.has_column(a.side.unwrap_or(RelationshipSide::Parent)))
                });
                (if link { "relationship" } else { kind }, name)
            };
            for (key, value) in left.iter() {
                let stored = right.get(&key.to_owned()).unwrap_or(&Value::Null);
                let name = key_text(&key);
                let same = match attributes.get(name.as_str()) {
                    Some(a) if a.is_spatial() => {
                        // Inserts retain WKT while the writer can return binary geometry.
                        let decode = |v: &Value| match (v, self.db.adapter().spatial()) {
                            (Value::Str(bytes), Some(codec)) => codec.decode(bytes.as_bytes(), a.kind),
                            _ => Ok(v.clone()),
                        };
                        numeric_match(&decode(stored)?, &decode(value)?)
                    }
                    Some(a) => {
                        // Casting both sides to doubles could round the same integer twice.
                        let input = self.document.get(&name).unwrap_or(value);
                        let input = match input {
                            Value::Int(_) | Value::Float(_) | Value::Array(_) => input,
                            _ => value,
                        };
                        if a.is_integer() { numeric_match(stored, input) } else { self.float_match(a, stored, input) }
                    }
                    _ => values_equal(stored, value),
                };
                if !same {
                    fields.push(difference(name, "attribute"));
                }
            }
            for (key, value) in right.iter() {
                if !matches!(value, Value::Null) && !left.contains_key(&key.to_owned()) {
                    fields.push(difference(key_text(&key), "unexpected_attribute"));
                }
            }
        }
        if !fields.is_empty() {
            for attribute in self.collection.attributes()? {
                if fields.iter().any(|(_, key)| *key == attribute.key) {
                    labels.push(self.label(attribute, actual.get_or(&attribute.key, &Value::Null)));
                }
            }
        }
        Ok(if fields.is_empty() {
            Verdict::Match
        } else if let Some(preserved) = preserved
            && fields.len() == 1
        {
            if !preserved {
                return Err(crate::Error::database("Grant drift changed during update"));
            }
            Verdict::DriftPreserved
        } else if fields.iter().all(|(kind, _)| *kind == "relationship") {
            Verdict::Changed
        } else if self.patch.as_ref().is_some_and(|patch| patch.locked && patch.date_sent)
            && fields.iter().all(|(kind, _)| *kind == "attribute")
            && labels.iter().all(|label| label.requested == Some(true) && label.stored_is_old == Some(false))
        {
            Verdict::SameDate
        } else {
            Verdict::Mismatch
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SENT: f64 = 1234.567891234;

    /// A single-precision column returns the request's double rounded to a single.
    #[test]
    fn a_float_matches_what_a_single_precision_column_returns() {
        let single = SENT as f32;
        let sent = Value::Float(SENT);
        // MariaDB and MySQL print six significant digits. PostgreSQL prints the shortest form.
        for stored in [1234.57, 1234.5679, f64::from(single)] {
            // Test for FAILURE: the exact comparison reports the rounded value as a mismatch.
            assert!(!numeric_match(&Value::Float(stored), &sent), "{stored}");
            // Test for SUCCESS: each form a single-precision column can return matches.
            assert!(float_match(&Value::Float(stored), &sent), "{stored}");
        }
        assert!(float_match(&Value::Float(16_777_216.0), &Value::Int(16_777_217)));
        assert!(float_match(&Value::Float(1.67772e7), &Value::Int(16_777_217)));
        assert!(float_match(&sent, &sent));
        // Test for FAILURE: any other stored value is still a mismatch.
        for stored in [1234.5, 1234.56, 1234.58, 1234.568, f64::from(single) + 0.001] {
            assert!(!float_match(&Value::Float(stored), &sent), "{stored}");
        }
        assert!(!float_match(&Value::Float(f64::INFINITY), &Value::Float(1e300)));
        // Test for FAILURE: an integer beyond 2^53 that storage rounded stays a mismatch.
        assert!(!float_match(&Value::Float(9_007_199_254_740_992.0), &Value::Int(9_007_199_254_740_993)));
        assert!(!float_match(&Value::Str("1234.57".into()), &sent));
    }

    /// MySQL moves the numbers of a JSON list by a few units in the last place, and no more is accepted.
    #[test]
    fn a_mysql_list_matches_within_three_units_in_the_last_place() {
        let list = |values: &[Value]| Value::Array(values.iter().cloned().collect());
        for sent in [225.09164428710938_f64, -225.09164428710938, 3.0e-7, 6.02214076e23] {
            let off = |units: u64| Value::Float(f64::from_bits(sent.to_bits() + units));
            let expected = list(&[Value::Float(sent), Value::Int(2)]);
            for units in 1..=3 {
                assert!(mysql_list_match(&list(&[off(units), Value::Int(2)]), &expected), "{sent} {units}");
                assert!(mysql_list_match(&expected, &list(&[off(units), Value::Int(2)])), "{sent} {units}");
                // Test for FAILURE: a single value and the other engines' lists stay exact.
                assert!(!float_match(&off(units), &Value::Float(sent)), "{sent} {units}");
                assert!(!float_match(&list(&[off(units), Value::Int(2)]), &expected), "{sent} {units}");
            }
            // Test for FAILURE: a fourth unit, another length, an integer next to a float.
            assert!(!mysql_list_match(&list(&[off(4), Value::Int(2)]), &expected), "{sent}");
            assert!(!mysql_list_match(&list(&[off(1)]), &expected), "{sent}");
            assert!(!mysql_list_match(&list(&[off(1), Value::Int(3)]), &expected), "{sent}");
            assert!(!mysql_list_match(&off(1), &Value::Float(sent)), "{sent}");
        }
        let (smallest, zero) = (Value::Float(f64::from_bits(1)), Value::Float(0.0));
        assert!(!mysql_list_match(&list(&[Value::Float(-f64::from_bits(1))]), &list(&[smallest])));
        assert!(!mysql_list_match(&list(&[Value::Float(f64::INFINITY)]), &list(&[Value::Float(f64::MAX)])));
        assert!(mysql_list_match(&list(std::slice::from_ref(&zero)), &list(std::slice::from_ref(&zero))));
    }

    /// What a real MariaDB FLOAT column returns, read as the adapter reads it.
    /// Needs MariaDB on localhost:16306, as the other MariaDB tests do. Skips without it.
    #[cfg(feature = "mariadb")]
    #[utopia_async::test]
    async fn a_mariadb_float_column_reads_back_as_a_match() {
        use crate::adapter::sql::driver::Config;
        use crate::adapter::sql::{Engine, Sql};

        let config = Config::mysql("localhost", 16306).user("root").password("password");
        let Ok(sql) = Sql::connect(Engine::MariaDb, config).await else {
            eprintln!("skipping: no MariaDB on localhost:16306");
            return;
        };
        // Values a client can send: many digits, tiny, huge, negative, integral and exact.
        let sent = [SENT, 0.1, -98765.4321, 3.0e-7, 6.02214076e23, 16_777_217.0, 0.30000000000000004, 2.5, 0.0];
        sql.select("CREATE DATABASE IF NOT EXISTS readback_float").await.unwrap();
        sql.select("DROP TABLE IF EXISTS readback_float.t").await.unwrap();
        sql.select("CREATE TABLE readback_float.t (id INT PRIMARY KEY, single_value FLOAT, double_value DOUBLE)")
            .await
            .unwrap();
        for (id, value) in sent.iter().enumerate() {
            sql.select(&format!("INSERT INTO readback_float.t VALUES ({id}, {value:e}, {value:e})")).await.unwrap();
        }
        let rows = sql.select("SELECT single_value, double_value FROM readback_float.t ORDER BY id").await.unwrap();
        assert_eq!(rows.len(), sent.len());
        let number = |value: &Value| match value {
            Value::Float(f) => Value::Float(*f),
            other => Value::Float(to_text(other).parse().unwrap()),
        };
        let mut rounded = 0;
        for (row, value) in rows.iter().zip(sent) {
            let cells: Vec<_> = row.iter().map(|(_, cell)| number(cell)).collect();
            let sent = Value::Float(value);
            // Test for SUCCESS: the double column is exact and the single one still matches.
            assert!(numeric_match(&cells[1], &sent), "double {value}: {:?}", cells[1]);
            assert!(float_match(&cells[0], &sent), "single {value}: {:?}", cells[0]);
            rounded += usize::from(!numeric_match(&cells[0], &sent));
        }
        // Test for FAILURE: the exact comparison alone would have reported these rows.
        assert!(rounded >= 5, "{rounded}");
        sql.select("DROP DATABASE readback_float").await.unwrap();
    }
}
