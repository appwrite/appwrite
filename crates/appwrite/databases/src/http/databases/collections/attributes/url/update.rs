use appwrite_core::platform::params::SdkOptions;
use appwrite_core::platform::{Audit, Group, Labels, Route};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Format;

super::super::update_formatted_params!(
    Format::Url,
    "Default value for attribute when not provided. Cannot be set when attribute is required."
);

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/databases/:databaseId/collections/:collectionId/attributes/url/:key",
    namespace: "databases",
    name: "updateUrlAttribute",
    sdk: "updateUrlAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].update"),
    audit: Some(Audit { event: "attribute.update", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Update URL attribute",
    description: "/docs/references/databases/update-url-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "attributeUrl")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.updateUrlColumn" },
    serve: Ready(action),
);
