//! `GET /v1/storage/buckets/:bucketId/files/:fileId/view`:
//! `Modules/Storage/Http/Buckets/Files/View/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::params;
use appwrite_core::platform::{Context, Route};

use super::contents::{self, Kind};
use crate::FILES_READ;

appwrite_core::params! { spec Params {
    appwrite_core::param!("bucketId", params::Uid, "Storage bucket unique ID. You can create a new storage bucket using the Storage service [server integration](https://appwrite.io/docs/server/storage#createBucket)."),
    appwrite_core::param!("fileId", params::Uid, "File ID."),
    appwrite_core::param!("token", params::Text(512, ""), "File token for accessing this file."),
} }

const SDK: params::Contract = params::Contract {
    method_type: Some("location"),
    content_type: Some("*/*"),
    options: crate::contract::LOCATION,
    ..crate::contract::files(
        "Get file for view",
        "Get a file content by its unique ID. This endpoint is similar to the download method but returns with no  'Content-Disposition: attachment' header.",
        Params::FIELDS,
        &[(200, "none")],
    )
};

pub const ROUTE: Route = route!(
    GET "/v1/storage/buckets/:bucketId/files/:fileId/view",
    name: "getFileView",
    scopes: FILES_READ,
    usage: "bucket/{request.bucketId}/file/{request.fileId}",
    contract: SDK,
    action: action
);

/// The file's contents inline, as its stored type when browsers render that
/// type safely (`storage-mimes`), else as `text/plain`; SVG as an attachment.
pub async fn action(context: &mut Context) -> Result<Response> {
    contents::serve(context, Kind::View).await
}
