//! `POST /v1/databases/:databaseId/collections/:collectionId/documents/query` (Queries/Create.php).

use appwrite_core::platform::{Labels, Route};
use utopia_http::Method;

use crate::write::WRITE_LIMITS;
use crate::{DOCUMENTS_READ, LABELS};

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases/:databaseId/collections/:collectionId/documents/query",
    namespace: "databases",
    name: "createDocumentsQuery",
    sdk: "createQuery",
    scopes: DOCUMENTS_READ,
    groups: crate::GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}/documents", abuse: WRITE_LIMITS, ..LABELS },
    action: super::list::action,
);
