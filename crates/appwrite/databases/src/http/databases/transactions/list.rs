//! Transaction lists for Databases and TablesDB (Transactions/XList.php).

use appwrite_core::database::{collections::Schema, documents};
use appwrite_core::platform::params::{Bool, QueryList, SdkOptions};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};
use utopia_query::schema::ColumnType;

use super::GROUPS;
use super::get::SCOPES;
use crate::transaction::model::{Transaction, TransactionList};
use crate::{Api, LABELS};

const TRANSACTIONS: Schema =
    Schema { attributes: &[("status", ColumnType::String, false), ("expiresAt", ColumnType::Datetime, false)] };

params! { Params {
    queries: param!("queries", QueryList(&TRANSACTIONS, "Transactions"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries)."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/databases/transactions",
    namespace: "databases",
    name: "listDatabasesTransactions",
    sdk: "listTransactions",
    scopes: SCOPES,
    groups: GROUPS,
    labels: LABELS,
    summary: "List transactions",
    description: "/docs/references/databases/list-transactions.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[ok!("transactionList")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.listTransactions" },
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    list(context, Api::Collections, params).await
}

/// `Transactions\XList::action()`.
pub(crate) async fn list(context: &mut ActionContext<'_>, api: Api, params: Params) -> Result<Response> {
    let Params {
        mut queries,
        // A requested total includes matches above APP_LIMIT_COUNT.
        total,
    } = params;

    let db = context.db()?;

    queries
        .resolve_cursor::<Transaction>(&db, "transactions", "Transaction", |transaction| transaction.is_visible(api))
        .await?;
    queries.push(Transaction::of(api));
    let queries = queries.into_inner();

    let transactions = documents::find::<Transaction>(&db, "transactions", queries.clone()).await?;
    let total = if total { db.count("transactions", queries, None).await? } else { 0 };

    Ok(context.ok(&TransactionList { total, transactions }))
}
