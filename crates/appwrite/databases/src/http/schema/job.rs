//! The jobs of the databases worker (`Appwrite\Event\Message\Database`), which carries out what
//! a schema write only records.

use appwrite_core::Result;
use appwrite_core::database::documents::sequence_text;
use appwrite_core::platform::ActionContext;
use serde_json::{Value as Json, json};
use utopia_database::{Document, Value};

use crate::Api;
use crate::unported::Unported;

/// `DATABASE_TYPE_*`: what the worker does.
#[derive(Clone, Copy)]
pub(super) enum Operation {
    DeleteDatabase,
    DeleteCollection,
    CreateIndex,
    DeleteIndex,
    CreateAttribute,
    DeleteAttribute,
}

impl Operation {
    fn name(self) -> &'static str {
        match self {
            Self::DeleteDatabase => "deleteDatabase",
            Self::DeleteCollection => "deleteCollection",
            Self::CreateIndex => "createIndex",
            Self::DeleteIndex => "deleteIndex",
            Self::CreateAttribute => "createAttribute",
            Self::DeleteAttribute => "deleteAttribute",
        }
    }
}

/// The pair of fields that names the collection and its attribute or index.
#[derive(Clone, Copy)]
pub(super) enum Fields {
    /// `collection` and `document`.
    Collection,
    /// `table` and `row`.
    Table,
}

impl Fields {
    pub(super) fn of(api: Api) -> Self {
        match api {
            Api::Collections | Api::Documents | Api::Vectors => Self::Collection,
            Api::Tables => Self::Table,
        }
    }
}

/// The project's queue of the databases worker, which the broker sends to.
pub(super) struct Queue(String);

impl Queue {
    /// Asked for before the first write: a request whose job cannot be sent is left to PHP whole.
    pub(super) fn of(context: &mut ActionContext<'_>) -> Result<Self> {
        let queue = context.databases_queue()?;
        if !context.publisher().accepts(&queue) {
            return Err(context.refuse(Unported::WorkerQueue));
        }
        Ok(Self(queue))
    }
}

pub(super) struct Job<'a> {
    pub operation: Operation,
    pub database: &'a Document,
    pub fields: Fields,
    pub collection: Option<&'a Document>,
    /// The attribute or index.
    pub item: Option<&'a Document>,
}

impl Job<'_> {
    /// `$publisherForDatabase->enqueue(...)`: a job the broker does not take fails the request,
    /// as in PHP. What the action stored before stays.
    pub(super) async fn publish(self, context: &ActionContext<'_>, queue: &Queue) -> Result<()> {
        let collection = self.collection.map(copy);
        let item = self.item.map(copy);
        let ([table, row], [collection, document]) = match self.fields {
            Fields::Collection => ([None, None], [collection, item]),
            Fields::Table => ([collection, item], [None, None]),
        };
        let message = json!({
            "project": context.project().message_payload(),
            "type": self.operation.name(),
            "table": table,
            "row": row,
            "collection": collection,
            "document": document,
            "database": copy(self.database),
            "events": context.event_names()?,
        });
        // Waits out a broker that is away, as PHP does, rather than failing a job it still holds.
        Ok(context.publisher().publish_required(&queue.0, &message).await?)
    }
}

/// `$document->getArrayCopy()`, its sequence as text.
fn copy(document: &Document) -> Json {
    let mut document = document.clone();
    let sequence = sequence_text(&document);
    document.put("$sequence", Value::from(sequence.as_str()));
    php_std::Value::Array(document.plain_copy()).to_json()
}
