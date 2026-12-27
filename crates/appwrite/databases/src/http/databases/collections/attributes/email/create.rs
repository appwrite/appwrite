use appwrite_core::platform::params::SdkOptions;
use appwrite_core::platform::{Audit, Group, Labels, Route};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Format;

super::super::create_formatted_params!(
    Format::Email,
    "Default value for attribute when not provided. Cannot be set when attribute is required."
);

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases/:databaseId/collections/:collectionId/attributes/email",
    namespace: "databases",
    name: "createEmailAttribute",
    sdk: "createEmailAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].create"),
    audit: Some(Audit { event: "attribute.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Create email attribute",
    description: "/docs/references/databases/create-email-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "attributeEmail")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.createEmailColumn" },
    serve: Ready(action),
);
