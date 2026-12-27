use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{Description, NewOnDelete, Relation, StrictFlag};
use crate::http::schema::NewKey;
use crate::http::schema::relationships::{New, create};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID."),
    related: param!("relatedCollectionId", ProjectUid, "Related Collection ID."),
    kind: param!("type", Relation, "Relationship type. Possible values are: oneToOne, oneToMany, manyToOne, manyToMany."),
    two_way: param!("twoWay", StrictFlag, "Is Two Way?"),
    key: param!("key", NewKey, "Attribute Key."),
    two_way_key: param!("twoWayKey", NewKey, "Two Way Attribute Key."),
    on_delete: param!("onDelete", NewOnDelete, "Delete constraint. Possible values are: cascade, restrict, setNull."),
    description: param!("description", Description, "Optional description for the attribute."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases/:databaseId/collections/:collectionId/attributes/relationship",
    namespace: "databases",
    name: "createRelationshipAttribute",
    sdk: "createRelationshipAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].create"),
    audit: Some(Audit { event: "attribute.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Create relationship attribute",
    description: "/docs/references/databases/create-relationship-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "attributeRelationship")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.createRelationshipColumn" },
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, related, kind, two_way, key, two_way_key, on_delete, description } =
        params;
    let new = New { related, kind, two_way, key, two_way_key, on_delete, description };
    create(context, Api::Collections, &database_id, &collection_id, new).await
}
