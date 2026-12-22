use appwrite_core::platform::params::{Bool, Text, Uid};
use appwrite_core::platform::{Labels, Route};
use appwrite_core::{ok, param, params};
use utopia_http::Method;

use crate::http::database_fields::Field;
use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", Uid, "Database ID."),
    param!("queries", Field::CollectionQueries, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, enabled, documentSecurity"),
    param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/documentsdb/:databaseId/collections",
    namespace: "documentsDB",
    name: "listDocumentsDBCollections",
    sdk: "listCollections",
    scopes: &["documentsdb.collections.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}", ..LABELS },
    summary: "List collections",
    description: "/docs/references/documentsdb/list-collections.md",
    group: "collections",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("collectionList")],
    serve: Php,
);
