//! `GET /v1/users`: `Modules/Users/Http/Users/XList.php`.

use std::sync::Arc;

use utopia_database::{Database, Document, Query};
use utopia_emails::EmailValidator;
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::documents::{self, Target, User};
use appwrite_core::database::{LIMIT_COUNT, collections, filters};
use appwrite_core::platform::params::{Bool, QueryList, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::UserListModel;
use appwrite_core::searches::searches;
use appwrite_core::share::Share;
use appwrite_core::{ok, params};

use crate::READ;

params! { Params {
    queries: param!("queries", QueryList(&collections::USERS, "Users"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, email, phone, status, passwordUpdate, registration, emailVerification, phoneVerification, passwordPwned, labels, impersonator, accessedAt"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/users",
    name: "listUsers",
    sdk: "list",
    scopes: READ,
    summary: "List users",
    description: "Get a list of all the project's users. You can use the query params to filter your results.",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("userList")],
    serve: Rust(action)
);

/// `GET /v1/users`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { mut queries, search, total: include_total } = params;
    // A complete address can use the tenant's unique email index, even on a miss.
    let email = search.trim();
    if EmailValidator::default().is_valid_address(email) {
        queries.push(Query::equal("email", [email.to_lowercase()]));
    } else {
        queries.search(&search);
    }
    let db = context.db()?;
    let share = context.list_share(&db).await?;
    // The cursor only orders the list. Targets are loaded once for the whole page.
    let skipped = filters::names(filters::USERS_SUBQUERIES);
    db.skip_filters(Some(skipped.as_slice()), queries.resolve_cursor::<User>(&db, "users", "User", |_| true)).await?;
    let queries = queries.into_inner();
    // The page and its total are read at once, on two connections, when the pool and the
    // project's share have both to spare. A search reads its matches for each, so it keeps to one.
    let second = share
        .as_ref()
        .filter(|_| include_total && search.is_empty() && !searches(&queries) && has_room(&db))
        .and_then(|share| share.another())
        .map(Arc::new);
    // The page's error comes first either way, as in PHP.
    let (mut users, total) = match &second {
        Some(second) => {
            let page = find::<User>(&db, "users", queries.clone(), Some(skipped.clone()));
            let db = db.clone();
            let count = async move {
                db.skip_filters(Some(skipped.as_slice()), db.count("users", queries, Some(LIMIT_COUNT))).await
            };
            let (users, total) = utopia_async::join!(run(share.as_ref(), page), run(Some(second), count));
            (users?, total?)
        }
        None => {
            let search = context.search(&db, "users", queries, include_total);
            let db = db.clone();
            let read = async move { db.skip_filters(Some(skipped.as_slice()), search).await };
            let (page, total) = run(share.as_ref(), read).await?;
            (documents::all(&page), total)
        }
    };
    drop(second);
    if !users.is_empty() {
        let authorization = db.authorization();
        let targets = find::<Target>(&db, "targets", User::page_targets(&users), None);
        let targets = run(share.as_ref(), async move { authorization.skip(targets).await }).await?;
        drop(share);
        User::attach_targets(&mut users, targets);
    }

    Ok(context.ok(&UserListModel { total, users: &users, render: context.render() }))
}

/// Whether `db`'s pool lends two connections without waiting and is less than half busy.
fn has_room(db: &Database) -> bool {
    db.adapter().spare_connections().is_some_and(|spare| spare.free >= 2 && spare.free * 2 > spare.size)
}

/// Reads `collection` without the filters `skipped`, owning what it needs ([`Share::run`]).
fn find<T: for<'a> From<&'a Document> + Send + 'static>(
    db: &Database,
    collection: &'static str,
    queries: Vec<Query>,
    skipped: Option<Vec<String>>,
) -> impl Future<Output = Result<Vec<T>>> + Send + 'static {
    let db = db.clone();
    async move {
        let read = documents::find::<T>(&db, collection, queries);
        match &skipped {
            Some(skipped) => db.skip_filters(Some(skipped.as_slice()), read).await,
            None => read.await,
        }
    }
}

/// Runs `statement` under `share`, or as it is without one.
async fn run<F>(share: Option<&Arc<Share>>, statement: F) -> F::Output
where
    F: Future + Send + 'static,
    F::Output: Send,
{
    match share {
        Some(share) => share.run(statement).await,
        None => statement.await,
    }
}
