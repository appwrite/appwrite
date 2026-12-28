//! The preview's write of the response cache, which the `api` group's shutdown makes in PHP
//! (`app/controllers/shared/api.php`). The entries' key and store are core's.

use bytes::Bytes;
use md5::{Digest, Md5};
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Kind};

use appwrite_core::database::documents::Attributes;
pub use appwrite_core::response_cache::{NEGOTIATED, Store, TTL, UPDATE, identifier, keyed};

/// The shutdown's write of a rendered preview (`$response->getPayload()`): the first request
/// records the entry and saves the payload; later ones refresh the access time once per
/// [`UPDATE`] and save the payload again when it is stale, missed or changed. `db` skips
/// authorization.
pub async fn write(
    db: &Database,
    store: &Store,
    key: &str,
    resource: &str,
    resource_type: &str,
    mime: &str,
    payload: &Bytes,
) {
    let signature = hex::encode(Md5::digest(payload));
    let now = Timestamp::now();
    let mut log = db.get_document("cache", key, Vec::new(), false).await.unwrap_or_default();
    if log.is_empty() {
        let mut document = Document::default();
        document.put("$id", utopia_database::Value::from(key));
        document.put("resource", utopia_database::Value::from(resource));
        document.put("resourceType", utopia_database::Value::from(resource_type));
        document.put("mimeType", utopia_database::Value::from(mime));
        document.put("accessedAt", now.into());
        document.put("signature", utopia_database::Value::from(signature.as_str()));
        match db.create_document("cache", document).await {
            Ok(_) => {
                store.save(key, payload).await;
                return;
            }
            // Another request created it first.
            Err(e) if e.is_a(Kind::Duplicate) => {
                log = db.get_document("cache", key, Vec::new(), false).await.unwrap_or_default();
            }
            Err(e) => {
                tracing::warn!(error = %e, "preview cache entry write failed");
                return;
            }
        }
    }
    let stale = log.datetime("accessedAt").is_none_or(|at| now.add_seconds(-UPDATE) > at);
    if stale {
        let mut update = Document::default();
        update.put("accessedAt", now.into());
        if let Err(e) = db.update_document("cache", log.id(), update).await {
            tracing::warn!(error = %e, "preview cache entry update failed");
        }
    }
    // The init hook missed the entry, so the payload is saved again: an emptied store refills.
    store.save(key, payload).await;
}
