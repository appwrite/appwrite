//! Team memberships as the list endpoints present them.

use std::collections::{HashMap, HashSet};

use utopia_database::{Database, PermissionType, Query};

use crate::Result;
use crate::database::QUERY_MAX_VALUES;
use crate::database::documents::Attributes;

/// The member fields a project's membership privacy policy governs: the
/// field, the `auths` setting that shows it, and that setting's default for
/// the projects that predate it (`Teams/Http/Memberships/Get.php` and
/// `XList.php`, and realtime's `hiddenMembershipFields()`).
pub const PRIVACY: [(&str, &str, bool); 6] = [
    ("userName", "membershipsUserName", true),
    ("userEmail", "membershipsUserEmail", true),
    ("userPhone", "membershipsUserPhone", true),
    ("userId", "membershipsUserId", true),
    ("mfa", "membershipsMfa", true),
    ("userAccessedAt", "membershipsUserAccessedAt", false),
];

/// The name of each team in `team_ids`, in the same order: empty for a team
/// that is not found. PHP reads them with `getDocument('teams', $teamId)`, one
/// per membership; this finds them together instead, one `find` per
/// [`QUERY_MAX_VALUES`] distinct ids.
pub async fn team_names(db: &Database, team_ids: &[&str]) -> Result<Vec<String>> {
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
        db.set_authorization(crate::database::Databases::unchecked());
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
