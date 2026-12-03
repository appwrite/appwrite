//! Team memberships of a user.

use std::collections::{HashMap, HashSet};

use utopia_database::{Database, PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::database::documents::{self, Attributes, Membership};
use appwrite_core::database::{LIMIT_COUNT, QUERY_MAX_VALUES, collections};
use appwrite_core::platform::Context;
use appwrite_core::response::{MembershipListModel, MembershipModel};
use appwrite_core::validators::uid;

use crate::base;

/// `GET /v1/users/:userId/memberships`.
pub async fn list(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let mut queries = context.queries(&collections::MEMBERSHIPS)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;
    let user = base::user_or_404(context, &user_id, &[]).await?;
    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }
    queries.push(Query::equal("userInternalId", [user.sequence.to_string()]));
    let db = context.db()?;
    base::resolve_cursor(&db, "memberships", &mut queries, "Membership").await?;
    let filters = Query::group_by_type(&queries)?.filters;
    let memberships: Vec<Membership> = documents::all(&db.find("memberships", queries, PermissionType::Read).await?);
    let total = if include_total { db.count("memberships", filters, Some(LIMIT_COUNT)).await? } else { 0 };

    let team_ids: Vec<&str> = memberships.iter().map(|m| m.team_id.as_str()).collect();
    let team_names = team_names(&db, &team_ids).await?;
    let user_name = user.name.clone().unwrap_or_default();
    let user_email = user.email.clone().unwrap_or_default();
    let render = context.render();
    let models: Vec<MembershipModel<'_>> = memberships
        .iter()
        .zip(team_names.iter())
        .map(|(m, team_name)| MembershipModel::new(m, &user_name, &user_email, team_name, render))
        .collect();
    Ok(context.ok(&MembershipListModel { total, memberships: models }))
}

/// The name of each team in `team_ids`, in the same order: empty for a team
/// that is not found. PHP reads them with `getDocument('teams', $teamId)`, one
/// per membership; this finds them together instead, one `find` per
/// [`QUERY_MAX_VALUES`] distinct ids.
async fn team_names(db: &Database, team_ids: &[&str]) -> Result<Vec<String>> {
    let mut seen = HashSet::new();
    let distinct: Vec<&str> = team_ids.iter().copied().filter(|id| !id.is_empty() && seen.insert(*id)).collect();
    let mut names: HashMap<String, String> = HashMap::with_capacity(distinct.len());
    for chunk in distinct.chunks(QUERY_MAX_VALUES as usize) {
        let queries =
            vec![Query::equal("$id", chunk.to_vec()), Query::select(["$id", "name"]), Query::limit(chunk.len() as i64)];
        for team in db.find("teams", queries, PermissionType::Read).await? {
            names.insert(team.id().to_owned(), team.string_or_empty("name"));
        }
    }
    Ok(team_ids.iter().map(|id| names.get(*id).cloned().unwrap_or_default()).collect())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use utopia_database::{Attribute, Collection, Document, Value};

    use super::*;

    /// A project database with teams `t0` … `t<count - 1>`, named `Team <n>`.
    async fn teams(count: usize) -> Database {
        let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
        let db = Database::new(Arc::new(utopia_database::adapter::memory::Memory::new()), cache);
        db.set_authorization(appwrite_core::database::Databases::unchecked());
        db.set_database("appwrite").set_namespace("_1");
        db.create(None).await.unwrap();
        let attributes = vec![Attribute::string("name", 128)];
        db.create_collection(
            Collection::create("teams", "teams", attributes, vec![], None, false, Default::default()).unwrap(),
        )
        .await
        .unwrap();
        for n in 0..count {
            let mut team = Document::default();
            team.put("$id", Value::from(format!("t{n}").as_str()));
            team.put("name", Value::from(format!("Team {n}").as_str()));
            db.create_document("teams", team).await.unwrap();
        }
        db
    }

    /// The names follow the memberships' order, whatever order the teams are
    /// stored in, with a repeated team named each time and a missing or unset
    /// one empty, as one `getDocument` per membership gives them.
    #[utopia_async::test]
    async fn names_follow_the_memberships_order() {
        let db = teams(3).await;
        let names = team_names(&db, &["t2", "t0", "gone", "t2", "", "t1"]).await.unwrap();
        assert_eq!(names, ["Team 2", "Team 0", "", "Team 2", "", "Team 1"]);
        assert!(team_names(&db, &[]).await.unwrap().is_empty());
    }

    /// More teams than a query may name are found over several queries.
    #[utopia_async::test]
    async fn more_teams_than_a_query_may_name() {
        let count = QUERY_MAX_VALUES as usize + 3;
        let db = teams(count).await;
        let ids: Vec<String> = (0..count).rev().map(|n| format!("t{n}")).collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let names = team_names(&db, &ids).await.unwrap();
        let expected: Vec<String> = (0..count).rev().map(|n| format!("Team {n}")).collect();
        assert_eq!(names, expected);
    }
}
