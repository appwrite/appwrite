//! Pre-images: the rows a transaction's writes started from.
//!
//! PHP: `Utopia\Database\Preimage`.

use crate::document::Document;
use crate::value::Value;

/// A document as it was stored when a write locked it, given to a
/// [`Preimages`](crate::hook::Preimages) hook once the write's transaction has
/// committed.
///
/// A pre-image says that the row was locked for a write in a transaction that
/// committed. It does not say the row was changed: an update that changes
/// nothing, or an update or delete of a row whose time to live has passed,
/// which writes nothing and does not fail, has one too. Each hook is given its
/// own copy.
///
/// PHP: `Utopia\Database\Preimage`.
#[derive(Debug, Clone, PartialEq)]
pub struct Preimage {
    /// The collection's id.
    pub collection: String,
    /// The id the document was stored under before the write, or the id it was
    /// created with.
    pub id: String,
    /// The whole row as the adapter returned it, before casting and decode
    /// filters, so an encrypted attribute is still encrypted and the shape is
    /// the adapter's. `None` for a create: no row was stored under the id.
    pub before: Option<Document>,
    /// The tenant the row belongs to: the document's under tenant per
    /// document, otherwise the adapter's.
    pub tenant: Option<Value>,
    /// The sequence the document was created with, for a create; `None`
    /// otherwise.
    pub sequence: Option<Value>,
    /// `false` when the commit could not be confirmed (`Kind::Unconfirmed`), or
    /// when the write ran in a transaction its caller opened on the adapter,
    /// whose commit the database does not see: the write may or may not be
    /// stored.
    pub confirmed: bool,
}

impl Preimage {
    /// Creates a new [`Preimage`].
    pub fn new(
        collection: impl Into<String>,
        id: impl Into<String>,
        before: Option<Document>,
        tenant: Option<Value>,
        sequence: Option<Value>,
        confirmed: bool,
    ) -> Self {
        Self { collection: collection.into(), id: id.into(), before, tenant, sequence, confirmed }
    }

    /// Whether a document was stored under the id before the write.
    pub fn existed(&self) -> bool {
        self.before.is_some()
    }
}
