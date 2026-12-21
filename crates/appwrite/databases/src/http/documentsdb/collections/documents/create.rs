use appwrite_core::platform::params::SdkParameter::{Optional, Required};
use appwrite_core::platform::params::{SdkMethod, SdkOptions, Uid};
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::http::database_fields::Field;
use crate::write::WRITE_LIMITS;
use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", Uid, "Database ID."),
    param!("documentId", Field::CreateDocumentId, "Document ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("collectionId", Uid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection). Make sure to define attributes before creating documents."),
    param!("data", Field::CreateDocumentData(r#"{"username":"walter.obrien","email":"walter.obrien@example.com","fullName":"Walter O'Brien","age":30,"isAdmin":false}"#), "Document data as JSON object."),
    param!("permissions", Field::DocumentPermissions, "An array of permissions strings. By default, only the current user is granted all permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    param!("documents", Field::CreateDocuments(super::DOCUMENTS_EXAMPLE), "Array of documents data as JSON objects."),
    param!("transactionId", Field::TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/documentsdb/:databaseId/collections/:collectionId/documents",
    namespace: "documentsDB",
    name: "createDocumentsDBDocument",
    sdk: "createDocument",
    scopes: &["documentsdb.documents.write"],
    audit: Some(Audit { event: "document.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Create document",
    description: "/docs/references/documentsdb/create-document.md",
    group: "documents",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "document")],
    sdk_options: SdkOptions::Overloads {
        deprecated: None,
        summary: None,
        parameters: &[
            Required("databaseId"), Required("collectionId"), Required("documentId"), Required("data"),
            Optional("permissions"), Optional("transactionId"),
        ],
        additional: &[SdkMethod {
            deprecated: None,
            name: "createDocuments",
            summary: "Create documents",
            description: "/docs/references/documentsdb/create-documents.md",
            auth: &["Admin", "Session", "Key", "JWT"],
            parameters: &[Required("databaseId"), Required("collectionId"), Required("documents"), Optional("transactionId")],
            responses: &[(201, "documentList")],
        }],
    },
    serve: Php,
);
