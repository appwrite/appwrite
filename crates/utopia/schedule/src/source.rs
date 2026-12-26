//! Where schedules come from: a [`Source`] lists [`Row`]s and builds each
//! into an [`Entry`].

use std::future::Future;
use std::sync::Arc;

use time::OffsetDateTime;

use crate::BoxError;
use crate::trigger::Trigger;

/// One schedule as the source of truth describes it: a lightweight
/// descriptor the scheduler can diff cheaply. Building the actual schedule
/// (reading its context, parsing the spec) is deferred to [`Source::load`] and
/// [`Source::make`], and happens only when `version` changes.
#[derive(Debug, Clone)]
pub struct Row<D> {
    /// Stable identity of the schedule in the source.
    pub id: String,
    /// Opaque change marker (an updated-at stamp works); a new version
    /// re-makes the entry and re-arms a delivered one-shot.
    pub version: String,
    /// Raw source data, passed through to [`Source::load`] and [`Source::make`].
    pub data: D,
    /// `false` marks a soft-deleted row: the entry is removed in both full
    /// and incremental syncs.
    pub active: bool,
    /// The moment this definition takes effect; set it to the row's last
    /// change time. Occurrences before it are never delivered, and
    /// occurrences after it are delivered even when the watermark passed
    /// them before the row was discovered: late, never never. Without it,
    /// coverage falls back to the watermark.
    pub active_from: Option<OffsetDateTime>,
}

impl<D> Row<D> {
    /// An active row without an activation moment.
    pub fn new(id: impl Into<String>, version: impl Into<String>, data: D) -> Self {
        Self { id: id.into(), version: version.into(), data, active: true, active_from: None }
    }

    /// The row, marked active or soft-deleted.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// The row, taking effect at `moment`.
    pub fn active_from(mut self, moment: OffsetDateTime) -> Self {
        self.active_from = Some(moment);
        self
    }
}

/// What [`Source::make`] builds from a [`Row`]: the trigger that decides
/// when it runs, and the payload handed to the dispatch handler with every
/// occurrence.
#[derive(Clone)]
pub struct Entry<P> {
    /// When the schedule runs.
    pub trigger: Arc<dyn Trigger>,
    /// Handed over with every occurrence.
    pub payload: P,
}

impl<P> Entry<P> {
    /// An entry running on `trigger`, carrying `payload`.
    pub fn new(trigger: impl Trigger + 'static, payload: P) -> Self {
        Self { trigger: Arc::new(trigger), payload }
    }

    /// An entry on a trigger shared with other entries.
    pub fn shared(trigger: Arc<dyn Trigger>, payload: P) -> Self {
        Self { trigger, payload }
    }
}

impl<P: std::fmt::Debug> std::fmt::Debug for Entry<P> {
    /// Writes the payload and whether the trigger recurs.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Entry").field("recurring", &self.trigger.recurring()).field("payload", &self.payload).finish()
    }
}

/// What a [`Row`] turned out to be once what it needs was read.
#[derive(Debug, Clone)]
pub enum Made<P> {
    /// A schedule to run.
    Entry(Entry<P>),
    /// What the row refers to no longer exists, so it can never run: the
    /// scheduler drops it and passes it to [`Source::discard`]. Return it
    /// only when a read that succeeded found nothing. A read that failed is
    /// an error, which keeps the row.
    Gone,
}

impl<P> From<Entry<P>> for Made<P> {
    /// The entry, to run.
    fn from(entry: Entry<P>) -> Self {
        Self::Entry(entry)
    }
}

/// Where a scheduler's schedules come from, usually a database.
///
/// A sync lists rows ([`Source::snapshot`] or [`Source::since`]), reads what
/// the changed ones need a batch at a time ([`Source::load`]), and builds
/// each from what was read ([`Source::make`]).
///
/// The scheduler converges memory to whatever [`Source::snapshot`] reports,
/// so additions, updates and removals (including hard deletes no change
/// feed can see) all follow from stating the desired set. A change feed
/// ([`Source::since`]) is only ever an optimization on top of it.
pub trait Source: Send + Sync {
    /// What a row carries for [`Source::load`] and [`Source::make`].
    type Data: Send + Sync;
    /// What [`Source::load`] reads for a batch of rows; `()` when a row
    /// carries all it needs.
    type Loaded: Send + Sync;
    /// What every occurrence carries to the handler.
    type Payload: Clone + Send + Sync;

    /// Every schedule that should be running, at the moment of the call. An
    /// error discards the whole batch rather than reading as a mass
    /// removal, so a failing query is safe.
    fn snapshot(&self) -> impl Future<Output = Result<Vec<Row<Self::Data>>, BoxError>> + Send;

    /// Reads what a batch of rows needs before they can be built. Called
    /// only with rows that are new, whose version changed or that failed
    /// before, so this is where expensive reads belong: one query for the
    /// batch rather than one per row.
    ///
    /// Dispatch waits meanwhile, so a call still running after
    /// [`Options::load`](crate::Options::load) is dropped and counts as
    /// failed. An error fails the rows of this batch only; to fail one row,
    /// keep its error in `Loaded` and return it from [`Source::make`].
    fn load(&self, rows: &[&Row<Self::Data>]) -> impl Future<Output = Result<Self::Loaded, BoxError>> + Send;

    /// Builds the schedule a row describes from what [`Source::load`] read
    /// for its batch. An error fails that one row: it is reported, and the
    /// row does not run until a later sync builds it.
    fn make(&self, row: &Row<Self::Data>, loaded: &Self::Loaded) -> Result<Made<Self::Payload>, BoxError>;

    /// Cleans up rows [`Source::make`] found [`Made::Gone`], such as by
    /// deleting them; does nothing by default. It has the time limit of
    /// [`Source::load`]. After an error the rows are loaded again on a later
    /// sync, and discarded only if they are still gone.
    fn discard(&self, rows: &[&Row<Self::Data>]) -> impl Future<Output = Result<(), BoxError>> + Send {
        let _ = rows;
        std::future::ready(Ok(()))
    }

    /// Rows whose definition changed at or after `moment`, including ones
    /// that were disabled (report those inactive); `Ok(None)` (the default)
    /// when the source has no change feed, which makes every sync a full
    /// snapshot.
    ///
    /// It is strictly an optimization: a change feed cannot see a hard
    /// delete, so the scheduler still takes a full snapshot every
    /// [`Options::snapshot`](crate::Options::snapshot) to converge removals.
    fn since(
        &self,
        moment: OffsetDateTime,
    ) -> impl Future<Output = Result<Option<Vec<Row<Self::Data>>>, BoxError>> + Send {
        let _ = moment;
        std::future::ready(Ok(None))
    }
}

impl<T: Source + ?Sized> Source for Arc<T> {
    type Data = T::Data;
    type Loaded = T::Loaded;
    type Payload = T::Payload;

    /// The shared source's snapshot.
    fn snapshot(&self) -> impl Future<Output = Result<Vec<Row<Self::Data>>, BoxError>> + Send {
        (**self).snapshot()
    }

    /// What the shared source reads for `rows`.
    fn load(&self, rows: &[&Row<Self::Data>]) -> impl Future<Output = Result<Self::Loaded, BoxError>> + Send {
        (**self).load(rows)
    }

    /// What the shared source makes of `row`.
    fn make(&self, row: &Row<Self::Data>, loaded: &Self::Loaded) -> Result<Made<Self::Payload>, BoxError> {
        (**self).make(row, loaded)
    }

    /// Discards `rows` from the shared source.
    fn discard(&self, rows: &[&Row<Self::Data>]) -> impl Future<Output = Result<(), BoxError>> + Send {
        (**self).discard(rows)
    }

    /// The shared source's changes.
    fn since(
        &self,
        moment: OffsetDateTime,
    ) -> impl Future<Output = Result<Option<Vec<Row<Self::Data>>>, BoxError>> + Send {
        (**self).since(moment)
    }
}
