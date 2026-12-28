//! `PUT /v1/s3` & `/v1/s3/*` (`Modules/S3/Http/S3/Create.php` PUT method).

use appwrite_core::platform::{BoxFuture, Context, Route};
use utopia_http::{Method, Response};

use super::create;

pub const ROUTE: Route = appwrite_core::route! {
    Method::PUT, "/v1/s3",
    namespace: "",
    aliases: crate::ALIASES,
    name: "updateS3",
    sdk: "",
    scopes: &["public"],
    groups: crate::GROUPS,
    labels: crate::LABELS,
    action: action,
};

pub fn action(context: &mut Context) -> BoxFuture<'_, appwrite_core::Result<Response>> {
    create::action(context)
}
