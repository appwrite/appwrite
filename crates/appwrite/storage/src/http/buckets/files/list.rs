//! `GET /v1/storage/buckets/:bucketId/files`:
//! `Modules/Storage/Http/Buckets/Files/XList.php`.

use utopia_database::{Kind, PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use super::Bucket;
use crate::{FILES_READ, model};

pub const ROUTE: Route = route!(
    GET "/v1/storage/buckets/:bucketId/files",
    name: "listFiles",
    scopes: FILES_READ,
    usage: "bucket/{request.bucketId}",
    action: action
);

/// `GET /v1/storage/buckets/:bucketId/files`: the bucket's files, all of
/// them when the caller may read the bucket, else those whose own
/// permissions let the caller read them.
pub async fn action(context: &mut Context) -> Result<Response> {
    let bucket_id = context.required_str("bucketId", &uid())?;
    let mut queries = context.queries(&collections::FILES)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;

    let db = context.db()?;
    let bucket = Bucket::find(context, &db, &bucket_id).await?;
    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }

    if let Some(id) = cursor_id(&queries)? {
        let document = bucket.read(&db, db.get_document(&bucket.collection, &id, Vec::new(), false)).await?;
        if document.is_empty() {
            return Err(Error::with_message(
                ErrorType::GeneralCursorNotFound,
                format!("File '{id}' for the 'cursor' value not found."),
            ));
        }
        set_cursor(&mut queries, document);
    }

    let filters = Query::group_by_type(&queries)?.filters;
    let files = bucket.read(&db, db.find(&bucket.collection, queries, PermissionType::Read)).await.map_err(failed)?;
    let total = if include_total {
        bucket.read(&db, db.count(&bucket.collection, filters, Some(LIMIT_COUNT))).await.map_err(failed)?
    } else {
        0
    };
    let items = files.iter().map(model::file).collect();
    Ok(model::respond(model::list(total, "files", items)))
}

/// `XList.php`'s `catch` blocks: a bucket whose collection is gone is not
/// found; an order on a null value and an invalid query as every list
/// answers them.
fn failed(error: utopia_database::Error) -> Error {
    match error.kind() {
        Kind::NotFound => Error::new(ErrorType::StorageBucketNotFound),
        _ => Error::from(error),
    }
}
