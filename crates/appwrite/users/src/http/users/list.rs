//! `GET /v1/users`: `Modules/Users/Http/Users/XList.php`.

use std::collections::HashMap;
use std::sync::Arc;

use utopia_database::{Database, Document, PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::database::documents::{self, Target, User};
use appwrite_core::database::{LIMIT_COUNT, collections, filters};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::UserListModel;
use appwrite_core::share::Share;

use crate::READ;
use crate::base;

pub const ROUTE: Route = route!(
    GET "/v1/users",
    name: "listUsers",
    sdk: "list",
    scopes: READ,
    action: action
);

/// `GET /v1/users`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let mut queries = context.queries(&collections::USERS)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;

    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }
    let db = context.db()?;
    // Before the first connection: a project whose lists are slow holds a quarter of its pool at
    // most. A shadow's pool already bounds its long reads.
    let share = if context.state.is_shadow() {
        None
    } else {
        context.state.shares.take(&db, &context.project.id, context.route.path).await?
    };
    // The cursor only orders the list, and targets are loaded below for every user at once.
    let skipped = filters::names(filters::USERS_SUBQUERIES);
    db.skip_filters(Some(skipped.as_slice()), base::resolve_cursor(&db, "users", &mut queries, "User")).await?;
    // The page and its total are read at once, on two connections, when the pool and the
    // project's share have both to spare. A search reads its matches for each, so it keeps to one.
    let second = share
        .as_ref()
        .filter(|_| include_total && search.is_empty() && has_room(&db))
        .and_then(|share| share.another())
        .map(Arc::new);
    let page = find(&db, "users", queries.clone(), Some(skipped.clone()));
    let total = async |share: Option<&Arc<Share>>| {
        if !include_total {
            return Ok(0);
        }
        let (db, skipped) = (db.clone(), skipped.clone());
        let count = async move {
            db.skip_filters(Some(skipped.as_slice()), db.count("users", queries, Some(LIMIT_COUNT))).await
        };
        run(share, count).await
    };
    // The page's error comes first either way, as in PHP.
    let (users, total) = match &second {
        Some(second) => {
            let (users, total) = utopia_async::join!(run(share.as_ref(), page), total(Some(second)));
            (users?, total?)
        }
        None => (run(share.as_ref(), page).await?, total(share.as_ref()).await?),
    };
    drop(second);
    let mut users: Vec<User> = documents::all(&users);

    if !users.is_empty() {
        let sequences: Vec<String> = users.iter().map(|u| u.sequence.to_string()).collect();
        let of_users = vec![Query::equal("userInternalId", sequences.as_slice()), Query::limit(i64::MAX)];
        let authorization = db.authorization();
        let targets = find(&db, "targets", of_users, None);
        let targets = run(share.as_ref(), async move { authorization.skip(targets).await }).await?;
        // Nothing is read past here: the next list need not wait for this one's answer.
        drop(share);
        let mut positions: HashMap<&str, usize> = HashMap::with_capacity(sequences.len());
        for (position, sequence) in sequences.iter().enumerate() {
            positions.entry(sequence.as_str()).or_insert(position);
        }
        for target in documents::all::<Target>(&targets) {
            if let Some(&position) = positions.get(target.user_internal_id.as_str()) {
                users[position].targets.push(target);
            }
        }
    }

    Ok(context.ok(&UserListModel { total, users: &users, render: context.render() }))
}

/// Whether `db`'s pool lends two connections without waiting and is less than half busy.
fn has_room(db: &Database) -> bool {
    db.adapter().spare_connections().is_some_and(|spare| spare.free >= 2 && spare.free * 2 > spare.size)
}

/// Reads `collection` without the filters `skipped`, owning what it needs ([`Share::run`]).
fn find(
    db: &Database,
    collection: &'static str,
    queries: Vec<Query>,
    skipped: Option<Vec<String>>,
) -> impl Future<Output = utopia_database::Result<Vec<Document>>> + Send + 'static {
    let db = db.clone();
    async move {
        let read = db.find(collection, queries, PermissionType::Read);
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
