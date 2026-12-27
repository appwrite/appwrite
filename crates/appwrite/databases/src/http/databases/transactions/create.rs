//! `POST /v1/databases/transactions`: `Modules/Databases/Http/Databases/Transactions/Create.php`,
//! which TablesDB's `createTransaction` extends ([`create`]).

use serde_json::json;
use utopia_database::datetime::Timestamp;
use utopia_database::value::list;
use utopia_database::{Document, Permission, Role, Value};
use utopia_http::{Method, Response};
use utopia_validators::object::Range;

use crate::http::database_fields::Field;
use crate::transaction::model::Transaction;
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter, SdkOptions};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, params};

use super::GROUPS;
use crate::write::WRITE_LIMITS;
use crate::{Api, DOCUMENTS_WRITE, LABELS};

/// `APP_DATABASE_TXN_TTL_MIN`, `APP_DATABASE_TXN_TTL_MAX` and `APP_DATABASE_TXN_TTL_DEFAULT`, in
/// seconds.
pub(crate) const TTL_MIN: i64 = 60;
pub(crate) const TTL_MAX: i64 = 3600;
pub(crate) const TTL_DEFAULT: i64 = 300;

pub(crate) struct Ttl;

impl Parameter for Ttl {
    fn metadata(&self) -> serde_json::Value {
        Field::TransactionTtl.metadata()
    }
}

impl Input for Ttl {
    type Output = i64;

    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let ttl = context.optional(name, json!(TTL_DEFAULT), &Range::new(TTL_MIN, TTL_MAX))?;
        Ok(Range::value(&ttl).unwrap_or(TTL_DEFAULT))
    }
}

params! { Params {
    ttl: param!("ttl", Ttl, "Seconds before the transaction expires."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases/transactions",
    namespace: "databases",
    name: "createDatabasesTransaction",
    sdk: "createTransaction",
    scopes: DOCUMENTS_WRITE,
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, dry_run: true, ..LABELS },
    summary: "Create transaction",
    description: "/docs/references/databases/create-transaction.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "transaction")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.createTransaction" },
    serve: Rust(action),
);

/// `POST /v1/databases/transactions`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { ttl } = params;

    create(context, Api::Collections, ttl).await
}

/// `Transactions\Create::action()`: a pending transaction that expires in `ttl` seconds, which the
/// user creating it may read, update and delete. A key's has no permissions.
pub(crate) async fn create(context: &mut ActionContext<'_>, api: Api, ttl: i64) -> Result<Response> {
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

    Ok(context.created(&Transaction::from(&transaction)))
}
