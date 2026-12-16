//! `GET /v1/storage/buckets/:bucketId/files/:fileId/view`:
//! `Modules/Storage/Http/Buckets/Files/View/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};

use super::contents::{self, Kind};
use crate::FILES_READ;

pub const ROUTE: Route = route!(
    GET "/v1/storage/buckets/:bucketId/files/:fileId/view",
    name: "getFileView",
    scopes: FILES_READ,
    usage: "bucket/{request.bucketId}/file/{request.fileId}",
    action: action
);

/// The file's contents inline, as its stored type when browsers render that
/// type safely (`storage-mimes`), else as `text/plain`; SVG as an attachment.
pub async fn action(context: &mut Context) -> Result<Response> {
    contents::serve(context, Kind::View).await
}
