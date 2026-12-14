//! `GET /v1/storage/buckets/:bucketId/files/:fileId/download`:
//! `Modules/Storage/Http/Buckets/Files/Download/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};

use super::contents::{self, Kind};
use crate::FILES_READ;

pub const ROUTE: Route = route!(
    GET "/v1/storage/buckets/:bucketId/files/:fileId/download",
    name: "getFileDownload",
    scopes: FILES_READ,
    usage: "bucket/{request.bucketId}/file/{request.fileId}",
    action: action
);

/// The file's contents as an attachment, of its stored type.
pub async fn action(context: &mut Context) -> Result<Response> {
    contents::serve(context, Kind::Download).await
}
