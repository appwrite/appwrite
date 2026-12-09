//! `GET /v1/users`: `Modules/Users/Http/Users/XList.php`.

use std::collections::HashMap;

use utopia_database::PermissionType;
use utopia_database::Query;
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::database::documents::{self, Target, User};
use appwrite_core::database::{LIMIT_COUNT, collections, filters};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::UserListModel;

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
    // The cursor only orders the list, and targets are loaded below for every user at once.
    let skipped = filters::names(filters::USERS_SUBQUERIES);
    db.skip_filters(Some(skipped.as_slice()), base::resolve_cursor(&db, "users", &mut queries, "User")).await?;
    let (users, total) = db
        .skip_filters(Some(skipped.as_slice()), async {
            // The page and its total read at once, on two connections; the page's error comes first, as in PHP.
            let (users, total) = utopia_async::join!(db.find("users", queries.clone(), PermissionType::Read), async {
                if include_total { db.count("users", queries.clone(), Some(LIMIT_COUNT)).await } else { Ok(0) }
            });
            Ok::<_, utopia_database::Error>((users?, total?))
        })
        .await?;
    let mut users: Vec<User> = documents::all(&users);

    if !users.is_empty() {
        let sequences: Vec<String> = users.iter().map(|u| u.sequence.to_string()).collect();
        let authorization = db.authorization();
        let targets = authorization
            .skip(db.find(
                "targets",
                vec![Query::equal("userInternalId", sequences.as_slice()), Query::limit(i64::MAX)],
                PermissionType::Read,
            ))
            .await?;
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
