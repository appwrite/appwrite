//! The cache loads a bucket or file read makes, started while the request is authenticated
//! ([`appwrite_core::platform::Labels::read_ahead`]): the bucket, then the file in the bucket's
//! collection (`bucket_<sequence>`), whose sequence the process remembers from the reads that
//! found the bucket ([`appwrite_core::platform::remember`]).

use appwrite_core::platform::{BoxFuture, ReadAhead};

use crate::schema;

/// [`appwrite_core::platform::ReadAheadFn`] of every Storage route.
pub(crate) fn read_ahead<'a>(ahead: &'a ReadAhead<'a>) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        let Some(bucket_id) = ahead.param("bucketId") else { return };
        ahead.db.read_ahead_document(schema::BUCKETS, bucket_id).await;
        let Some(bucket) = ahead.sequence(schema::BUCKETS, bucket_id) else { return };
        let collection = schema::bucket_collection(&bucket);
        match ahead.param("fileId") {
            Some(file_id) => ahead.db.read_ahead_document(&collection, file_id).await,
            None => ahead.db.read_ahead_collection(&collection).await,
        }
    })
}
