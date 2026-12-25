use appwrite_core::platform::params::SdkParameter::{Optional, Required};
use appwrite_core::platform::params::{SdkMethod, SdkOptions, Uid};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{DocumentData, ProductDocumentPermissions};
use crate::http::databases::collections::documents::create::{BulkInput, Creation, ProductCreateId, create};
use crate::http::databases::collections::documents::get::ProductTransactionId;
use crate::write::{ProductWriteDatabaseId, WRITE_LIMITS};
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", ProductWriteDatabaseId, "Database ID."),
    document_id: param!("documentId", ProductCreateId, "Document ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    collection_id: param!("collectionId", Uid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection). Make sure to define attributes before creating documents."),
    data: param!("data", DocumentData(r#"{"username":"walter.obrien","email":"walter.obrien@example.com","fullName":"Walter O'Brien","age":30,"isAdmin":false}"#), "Document data as JSON object."),
    permissions: param!("permissions", ProductDocumentPermissions, "An array of permissions strings. By default, only the current user is granted all permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    documents: param!("documents", BulkInput(super::DOCUMENTS_EXAMPLE), "Array of documents data as JSON objects."),
    transaction_id: param!("transactionId", ProductTransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/documentsdb/:databaseId/collections/:collectionId/documents",
    namespace: "documentsDB",
    name: "createDocumentsDBDocument",
    sdk: "createDocument",
    scopes: &["documentsdb.documents.write"],
    audit: Some(Audit { event: "document.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", before_auth: Some(crate::write::before_auth), ..PRODUCT_LABELS },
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
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        document_id,
        collection_id,
        data,
        permissions,
        // Bulk input has already been declined.
        documents: (),
        transaction_id,
    } = params;

    let creation = Creation { database_id, collection_id, document_id, data, permissions, transaction_id };

    create(context, Api::Documents, creation).await
}
