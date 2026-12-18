//! `POST /v1/databases/transactions`: `Modules/Databases/Http/Databases/Transactions/Create.php`,
//! which TablesDB's `createTransaction` extends ([`create`]).

use http::StatusCode;
use serde_json::json;
use utopia_database::datetime::Timestamp;
use utopia_database::value::list;
use utopia_database::{Document, Permission, Role, Value};
use utopia_http::{Method, Response};
use utopia_validators::object::Range;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Labels, Route};

use super::GROUPS;
use crate::write::WRITE_LIMITS;
use crate::{Api, DOCUMENTS_WRITE, LABELS};

/// `APP_DATABASE_TXN_TTL_MIN`, `APP_DATABASE_TXN_TTL_MAX` and `APP_DATABASE_TXN_TTL_DEFAULT`, in
/// seconds.
pub(crate) const TTL_MIN: i64 = 60;
pub(crate) const TTL_MAX: i64 = 3600;
pub(crate) const TTL_DEFAULT: i64 = 300;

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases/transactions",
    namespace: "databases",
    name: "createDatabasesTransaction",
    sdk: "createTransaction",
    scopes: DOCUMENTS_WRITE,
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, dry_run: true, ..LABELS },
    action: action,
);

/// `POST /v1/databases/transactions`.
pub async fn action(context: &mut Context) -> Result<Response> {
    create(context, Api::Collections).await
}

/// `Transactions\Create::action()`: a pending transaction that expires in `ttl` seconds, which the
/// user creating it may read, update and delete. A key's has no permissions.
pub(crate) async fn create(context: &mut Context, api: Api) -> Result<Response> {
    let ttl = context.optional("ttl", json!(TTL_DEFAULT), &Range::new(TTL_MIN, TTL_MAX))?;
    let ttl = Range::value(&ttl).unwrap_or(TTL_DEFAULT);
    let permissions = match context.roles_user().filter(|user| !user.id.is_empty()) {
        Some(user) => {
            let role = Role::user(&user.id, "");
            vec![Permission::read(&role), Permission::update(&role), Permission::delete(&role)]
        }
        None => Vec::new(),
    };

    let mut transaction = Document::default();
    transaction.put("$id", Value::from(appwrite_core::database::unique_id().as_str()));
    transaction.put("$permissions", list(permissions.iter().map(|p| Value::from(p.as_str()))));
    transaction.put("status", Value::from("pending"));
    transaction.put("operations", Value::Int(0));
    transaction.put("expiresAt", Timestamp::now().add_seconds(ttl).into());
    transaction.put("type", Value::from(api.database_type()));
    let db = context.db()?;
    let transaction = db.authorization().skip(db.create_document("transactions", transaction)).await?;

    let mut response = super::render(&transaction)?;
    response.set_status(StatusCode::CREATED);
    Ok(response)
}
