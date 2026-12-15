//! The cache loads a document read or list makes, started while the request is authenticated
//! ([`appwrite_core::platform::Labels::read_ahead`]): the database, its collection and the
//! document, with each collection's definition. The collection's and the document's keys carry
//! the sequences of the database and the collection, which the process remembers from the reads
//! that found them ([`appwrite_core::platform::remember`]): a database or collection made again
//! under the same ID has a new sequence, and the loads started under the old one are not served.

use appwrite_core::database::Databases;
use appwrite_core::platform::{BoxFuture, ReadAhead};

/// [`appwrite_core::platform::ReadAheadFn`] of every Databases route: the database, then the
/// collection and the document as far as their parents' sequences are remembered. The
/// collections are read in the project's database server's, as [`crate::api`]'s reads find
/// them for a database there.
pub(crate) fn read_ahead<'a>(ahead: &'a ReadAhead<'a>) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        let Some(database_id) = ahead.param("databaseId") else { return };
        let db = ahead.db;
        db.read_ahead_document("databases", database_id).await;
        let Some(database) = ahead.sequence("databases", database_id) else { return };
        let Some(collection_id) = ahead.param("collectionId").or_else(|| ahead.param("tableId")) else { return };
        let catalog = format!("database_{database}");
        db.read_ahead_document(&catalog, collection_id).await;
        let Some(collection) = ahead.sequence(&catalog, collection_id) else { return };
        let table = format!("{catalog}_collection_{collection}");
        let Ok(Some(databases_db)) = ahead.state.databases.tenant("", ahead.project, ahead.authorization.clone())
        else {
            return;
        };
        Databases::scope(&databases_db, ahead.scope);
        match ahead.param("documentId").or_else(|| ahead.param("rowId")) {
            // A read without queries skips relationships.
            Some(document_id) => {
                databases_db.skip_relationships(databases_db.read_ahead_document(&table, document_id)).await;
            }
            // A list reads the definition for its find, then for its count.
            None => {
                databases_db.read_ahead_collection(&table).await;
                databases_db.read_ahead_collection(&table).await;
            }
        }
    })
}
