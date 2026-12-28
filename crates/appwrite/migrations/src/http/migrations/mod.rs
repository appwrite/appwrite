//! Migration routes in service order.
use appwrite_core::platform::params::{Parameter, ProjectUid, RequiredText, Text, Uid};
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{ok, param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

use crate::model::Migration;

enum Field {
    Resources(&'static str, &'static [&'static str], bool),
    OnDuplicate,
    Endpoint,
    Label(&'static str),
    Database,
    Password,
    Port,
    Toggle(bool),
    TextList(usize),
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::Resources(name, values, strict) => json!({
                "validator":"WhiteList","values":values,"strict":strict,"arrayMax":0,"default":[],
                "enum":{"name":name},"example":r#"["user"]"#
            }),
            Self::OnDuplicate => json!({
                "validator":"WhiteList","strict":false,"values":["fail","skip","overwrite"],"enum":{"name":"OnDuplicate"},"default":"fail","optional":true
            }),
            Self::Endpoint => json!({"validator":"URL","default":""}),
            Self::Label(example) => json!({"validator":"Label","example":example,"default":""}),
            Self::Database => json!({"validator":"IdentifierOrLabel","max":63,"example":"<DATABASE>","default":""}),
            Self::Password => json!({"validator":"PasswordFormat","max":512,"min":1,"default":""}),
            Self::Port => json!({"validator":"Integer","loose":true,"default":5432,"example":"5432","optional":true}),
            Self::Toggle(default) => json!({"validator":"Boolean","loose":false,"default":default,"optional":true}),
            Self::TextList(max) => json!({"validator":"Text","max":max,"arrayMax":0,"default":[],"optional":true}),
        }
    }
}

const APPWRITE_RESOURCES: &[&str] = &[
    "user",
    "team",
    "membership",
    "auth-methods",
    "policies",
    "oauth2-provider",
    "database",
    "table",
    "column",
    "index",
    "row",
    "document",
    "attribute",
    "collection",
    "documentsdb",
    "vectorsdb",
    "bucket",
    "file",
    "function",
    "deployment",
    "environment-variable",
    "provider",
    "topic",
    "subscriber",
    "message",
    "site",
    "site-deployment",
    "site-variable",
    "platform",
    "api-key",
    "webhook",
    "smtp",
    "backup-policy",
    "project-variable",
    "project-protocols",
    "project-labels",
    "project-preferences",
    "project-services",
    "project-email-template",
    "project-environment",
    "rule",
];
const FIREBASE_RESOURCES: &[&str] =
    &["user", "database", "table", "column", "row", "document", "attribute", "collection", "bucket", "file"];
const SUPABASE_RESOURCES: &[&str] =
    &["user", "database", "table", "column", "index", "row", "document", "attribute", "collection", "bucket", "file"];
const NHOST_RESOURCES: &[&str] =
    &["user", "database", "table", "column", "index", "row", "document", "attribute", "collection", "bucket", "file"];

mod export;
mod grants;
mod report;
mod source;
use export::{TextList, Toggle};
use source::{Database, Endpoint, Label, OnDuplicate, Password, Port, Resources};

params! { ById {
    migration_id: param!("migrationId", ProjectUid, "Migration unique ID."),
} }

params! { Appwrite {
    resources: param!("resources", Resources("AppwriteMigrationResource", APPWRITE_RESOURCES, false), "List of resources to migrate"),
    endpoint: param!("endpoint", Endpoint, "Source Appwrite endpoint"),
    project_id: param!("projectId", ProjectUid, "Source Project ID"),
    api_key: param!("apiKey", RequiredText(512), "Source API Key"),
    on_duplicate: param!("onDuplicate", OnDuplicate, "Behavior when a row with an existing $id is encountered. \"fail\" (default): abort on first conflict. \"skip\": silently ignore. \"overwrite\": replace existing row."),
} }

params! { spec AppwriteReport {
    param!("resources", Field::Resources("AppwriteMigrationResource", APPWRITE_RESOURCES, false), "List of resources to migrate"),
    param!("endpoint", Field::Endpoint, "Source's Appwrite Endpoint"),
    param!("projectID", RequiredText(512), "Source's Project ID"),
    param!("key", RequiredText(512), "Source's API Key"),
} }

params! { Firebase {
    resources: param!("resources", Resources("FirebaseMigrationResource", FIREBASE_RESOURCES, false), "List of resources to migrate"),
    service_account: param!("serviceAccount", RequiredText(65536), "JSON of the Firebase service account credentials"),
} }

params! { Supabase {
    resources: param!("resources", Resources("SupabaseMigrationResource", SUPABASE_RESOURCES, true), "List of resources to migrate"),
    endpoint: param!("endpoint", Endpoint, "Source's Supabase Endpoint"),
    api_key: param!("apiKey", RequiredText(512), "Source's API Key"),
    database_host: param!("databaseHost", RequiredText(512), "Source's Database Host"),
    username: param!("username", RequiredText(512), "Source's Database Username"),
    password: param!("password", Password, "Source's Database Password"),
    port: param!("port", Port, "Source's Database Port"),
} }

params! { SupabaseReport {
    resources: param!("resources", Resources("SupabaseMigrationResource", SUPABASE_RESOURCES, true), "List of resources to migrate"),
    endpoint: param!("endpoint", Endpoint, "Source's Supabase Endpoint."),
    api_key: param!("apiKey", RequiredText(512), "Source's API Key."),
    database_host: param!("databaseHost", RequiredText(512), "Source's Database Host."),
    username: param!("username", RequiredText(512), "Source's Database Username."),
    password: param!("password", Password, "Source's Database Password."),
    port: param!("port", Port, "Source's Database Port."),
} }

params! { NHost {
    resources: param!("resources", Resources("NHostMigrationResource", NHOST_RESOURCES, false), "List of resources to migrate"),
    subdomain: param!("subdomain", Label("<SUBDOMAIN>"), "Source's Subdomain"),
    region: param!("region", Label("<REGION>"), "Source's Region"),
    admin_secret: param!("adminSecret", RequiredText(512), "Source's Admin Secret"),
    database: param!("database", Database, "Source's Database Name"),
    username: param!("username", RequiredText(512), "Source's Database Username"),
    password: param!("password", Password, "Source's Database Password"),
    port: param!("port", Port, "Source's Database Port"),
} }

params! { NHostReport {
    resources: param!("resources", Resources("NHostMigrationResource", NHOST_RESOURCES, false), "List of resources to migrate."),
    subdomain: param!("subdomain", Label("<SUBDOMAIN>"), "Source's Subdomain."),
    region: param!("region", Label("<REGION>"), "Source's Region."),
    admin_secret: param!("adminSecret", RequiredText(512), "Source's Admin Secret."),
    database: param!("database", Database, "Source's Database Name."),
    username: param!("username", RequiredText(512), "Source's Database Username."),
    password: param!("password", Password, "Source's Database Password."),
    port: param!("port", Port, "Source's Database Port."),
} }

params! { spec CsvImport {
    param!("bucketId", ProjectUid, "Storage bucket unique ID. You can create a new storage bucket using the Storage service [server integration](https://appwrite.io/docs/server/storage#createBucket)."),
    param!("fileId", ProjectUid, "File ID."),
    param!("databaseId", Uid, "Database ID containing the target collection."),
    param!("collectionId", Uid, "Collection ID to import documents into."),
    param!("internalFile", Field::Toggle(false), "Is the file stored in an internal bucket?"),
    param!("onDuplicate", Field::OnDuplicate, "Behavior when a row with an existing $id is encountered. \"fail\" (default): abort on first conflict. \"skip\": silently ignore. \"overwrite\": replace existing row."),
} }

params! { CsvExport {
    database_id: param!("databaseId", Uid, "Database ID containing the source collection."),
    collection_id: param!("collectionId", Uid, "Collection ID to export documents from."),
    filename: param!("filename", RequiredText(255), "The name of the file to be created for the export, excluding the .csv extension."),
    columns: param!("columns", TextList(255), "List of attributes to export. If empty, all attributes will be exported. You can use the `*` wildcard to export all attributes from the collection."),
    queries: param!("queries", TextList(0), "Array of query strings generated using the Query class provided by the SDK to filter documents to export. [Learn more about queries](https://appwrite.io/docs/databases#querying-documents). Maximum of 100 queries are allowed, each 4096 characters long."),
    delimiter: param!("delimiter", Text(1, ","), "The character that separates each column value. Default is comma."),
    enclosure: param!("enclosure", Text(1, "\""), "The character that encloses each column value. Default is double quotes."),
    escape: param!("escape", Text(1, "\""), "The escape character for the enclosure character. Default is double quotes."),
    header: param!("header", Toggle(true), "Whether to include the header row with column names. Default is true."),
    notify: param!("notify", Toggle(true), "Set to true to receive an email when the export is complete. Default is true."),
} }

params! { spec JsonImport {
    param!("bucketId", Uid, "Storage bucket unique ID. You can create a new storage bucket using the Storage service [server integration](https://appwrite.io/docs/server/storage#createBucket)."),
    param!("fileId", Uid, "File ID."),
    param!("databaseId", Uid, "Database ID containing the target collection."),
    param!("collectionId", Uid, "Collection ID to import documents into."),
    param!("internalFile", Field::Toggle(false), "Is the file stored in an internal bucket?"),
    param!("onDuplicate", Field::OnDuplicate, "Behavior when a row with an existing $id is encountered. \"fail\" (default): abort on first conflict. \"skip\": silently ignore. \"overwrite\": replace existing row."),
} }

params! { JsonExport {
    database_id: param!("databaseId", Uid, "Database ID containing the source collection."),
    collection_id: param!("collectionId", Uid, "Collection ID to export documents from."),
    filename: param!("filename", RequiredText(255), "The name of the file to be created for the export, excluding the .json extension."),
    columns: param!("columns", TextList(255), "List of attributes to export. If empty, all attributes will be exported. You can use the `*` wildcard to export all attributes from the collection."),
    queries: param!("queries", TextList(0), "Array of query strings generated using the Query class provided by the SDK to filter documents to export. [Learn more about queries](https://appwrite.io/docs/databases#querying-documents). Maximum of 100 queries are allowed, each 4096 characters long."),
    notify: param!("notify", Toggle(true), "Set to true to receive an email when the export is complete. Default is true."),
} }

const GROUPS: &[Group] = &[Group::Api, Group::Migrations];

/// `Action::redactExportLink()`: an export's download link streams the whole collection, so a
/// key that cannot read the data of that database family does not get it. A request without
/// a key keeps the link.
fn redact_export_link(ctx: &ActionContext<'_>, migration: &mut Migration) {
    if !ctx.has_api_key() || migration.data_read_scopes().iter().any(|scope| ctx.has_scope(scope)) {
        return;
    }
    migration.remove_export_link();
}

pub mod appwrite;
pub mod csv;
pub mod delete;
pub mod firebase;
pub mod get;
pub mod json;
pub mod list;
pub mod nhost;
pub mod retry;
pub mod supabase;

pub(crate) const ROUTES: &[Route] = &[
    list::ROUTE,
    get::ROUTE,
    retry::ROUTE,
    delete::ROUTE,
    appwrite::create::ROUTE,
    appwrite::report::get::ROUTE,
    firebase::create::ROUTE,
    firebase::report::get::ROUTE,
    supabase::create::ROUTE,
    supabase::report::get::ROUTE,
    nhost::create::ROUTE,
    nhost::report::get::ROUTE,
    csv::imports::create::ROUTE,
    csv::exports::create::ROUTE,
    json::imports::create::ROUTE,
    json::exports::create::ROUTE,
];
