use crate::LABELS;
use appwrite_core::platform::Group;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::params::SdkOptions;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/databases/:databaseId",
    namespace: "databases",
    name: "deleteDatabase",
    sdk: "delete",
    scopes: &["databases.write"],
    event: Some("databases.[databaseId].delete"),
    audit: Some(Audit { event: "database.delete", resource: "database/{request.databaseId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}", ..LABELS },
    summary: "Delete database",
    description: "/docs/references/databases/delete.md",
    group: "databases",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.delete" },
    sdk_aliases: &[],
    serve: Php,
);
