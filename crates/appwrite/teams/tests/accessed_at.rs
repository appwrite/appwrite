//! The teams' `accessedAt`, which the `api` group's auth hook stamps with the
//! member's (`app/controllers/shared/api.php`, after the user's `accessedAt`):
//! once a day, for the teams the member has confirmed, and only those not
//! stamped within the day.

mod support;

use std::sync::Arc;

use serde_json::Value as Json;
use support::{ADA, Commands, document, fake_redis, get, platform, pools, readers, remove_databases, seed, strings};
use utopia_cache::Memory;
use utopia_database::{Attribute, Database, Document, PermissionType, Query, Value};

/// An hour ago, in the API format: within the day.
fn recent() -> String {
    utopia_database::datetime::Timestamp::now().add_seconds(-3_600).format_tz()
}

/// `collection`'s document `id` as stored: a find, which no cache serves
/// (this database's cache is not the platform's).
async fn row(db: &Database, collection: &str, id: &str) -> Document {
    let found = db.find(collection, vec![Query::equal("$id", [id])], PermissionType::Read).await.unwrap();
    found.into_iter().next().unwrap()
}

/// `(accessedAt, $updatedAt)` of `team` as stored.
async fn stored(db: &Database, team: &str) -> (Option<String>, String) {
    let team = row(db, "teams", team).await;
    let text = |key: &str| team.get(key).filter(|v| !matches!(v, Value::Null)).map(utopia_database::value::to_text);
    (text("accessedAt"), text("$updatedAt").unwrap())
}

/// A membership of Ada (`u1`) in `team`, confirmed or not.
async fn ada_joins(db: &Database, id: &str, team: &str, confirm: bool) {
    let ada = row(db, "users", "u1").await;
    let ada = ada.sequence().map(utopia_database::value::to_text).unwrap();
    let joined = row(db, "teams", team).await;
    let joined = joined.sequence().map(utopia_database::value::to_text).unwrap();
    let fields = [
        ("userId", Value::from("u1")),
        ("userInternalId", Value::from(ada.as_str())),
        ("teamId", Value::from(team)),
        ("teamInternalId", Value::from(joined.as_str())),
        ("roles", strings(&["member"])),
        ("invited", Value::from("2026-01-01T00:00:00.000+00:00")),
        ("confirm", Value::Bool(confirm)),
    ];
    db.create_document("memberships", document(id, &readers(&["any"]), &fields)).await.unwrap();
}

/// A member's first request of the day stamps the teams it confirmed that
/// were not stamped within the day, or never, and no other: `team1`
/// (confirmed, never stamped) is; `team3` (confirmed, stamped an hour ago) and
/// `team2` (invited, not confirmed) are not. It happens before the action, so
/// the team the request reads answers with the `$updatedAt` the stamp moved,
/// as PHP's does. Within the day the member is not stale, and nothing is
/// stamped again.
#[utopia_async::test]
async fn a_member_stamps_the_stale_teams_it_confirmed() {
    let pools = pools("accessed-at").await;
    let (_, db) = seed(&pools, "{}").await;
    db.create_attribute("teams", Attribute::datetime("accessedAt")).await.unwrap();
    let recent = recent();
    let fields =
        [("name", Value::from("Third")), ("total", Value::from(1)), ("accessedAt", Value::from(recent.as_str()))];
    db.create_document("teams", document("team3", &readers(&["team:team3"]), &fields)).await.unwrap();
    ada_joins(&db, "m6", "team3", true).await;
    ada_joins(&db, "m7", "team2", false).await;

    let (never, crew_updated) = stored(&db, "team1").await;
    assert_eq!(never, None);
    let other = stored(&db, "team2").await;
    let third = stored(&db, "team3").await;

    let platform = platform(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None).await;
    let answer = get(&platform, "/v1/teams/team1", &[ADA]).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let keys: Vec<&str> = answer.body.as_object().unwrap().keys().map(String::as_str).collect();
    // PHP's `team` model shows no `accessedAt`.
    assert_eq!(keys, ["$id", "$createdAt", "$updatedAt", "name", "total", "prefs"]);

    let (stamped, updated) = stored(&db, "team1").await;
    let stamped = stamped.expect("team1 was not stamped");
    let ada = row(&db, "users", "u1").await;
    assert_eq!(Some(stamped.clone()), ada.get("accessedAt").map(utopia_database::value::to_text), "the user's time");
    assert!(updated > crew_updated, "{updated} {crew_updated}");
    assert_eq!(answer.body["$updatedAt"], Json::from(updated.as_str()), "read after the stamp");
    assert_eq!(stored(&db, "team2").await, other, "not confirmed");
    assert_eq!(stored(&db, "team3").await, third, "stamped within the day");

    // Ada is not stale any more: a team made stale again stays as it is.
    let mut crew = row(&db, "teams", "team1").await;
    crew.put("accessedAt", Value::from("2026-01-01T00:00:00.000+00:00"));
    db.update_document("teams", "team1", crew).await.unwrap();
    let before = stored(&db, "team1").await;
    let again = get(&platform, "/v1/teams", &[ADA]).await;
    assert_eq!(again.status, 200, "{}", again.body);
    assert_eq!(stored(&db, "team1").await, before);
    remove_databases("accessed-at");
}

/// Unlike PHP, which answers a 500: a `teams` collection without the
/// `accessedAt` attribute (a project the migration has not reached) fails
/// the stamp alone. The request is served and the user still stamped.
#[utopia_async::test]
async fn a_team_without_the_attribute_does_not_fail_the_request() {
    let pools = pools("accessed-at-missing").await;
    let (_, db) = seed(&pools, "{}").await;
    let (_, crew_updated) = stored(&db, "team1").await;

    let platform = platform(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None).await;
    for target in ["/v1/teams/team1", "/v1/teams", "/v1/teams/team1/memberships"] {
        let answer = get(&platform, target, &[ADA]).await;
        assert_eq!(answer.status, 200, "{target}: {}", answer.body);
    }
    let ada = row(&db, "users", "u1").await;
    let accessed = ada.get("accessedAt").map(utopia_database::value::to_text).unwrap();
    assert!(accessed.as_str() > "2026-06-01", "{accessed}");
    assert_eq!(stored(&db, "team1").await.1, crew_updated);
    remove_databases("accessed-at-missing");
}

#[utopia_async::test]
async fn a_read_can_leave_both_access_dates_due() {
    use appwrite_core::database::Project;
    use appwrite_core::platform::{BoxFuture, Hooks, State};
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Defer(AtomicUsize);
    impl Hooks for Defer {
        fn project_maintenance<'a>(&'a self, _: &'a State, _: &'a Project, _: &'a str) -> BoxFuture<'a, bool> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Box::pin(async { false })
        }
    }

    let pools = pools("access-deferred").await;
    let (_, db) = seed(&pools, "{}").await;
    db.create_attribute("teams", Attribute::datetime("accessedAt")).await.unwrap();
    let before = row(&db, "users", "u1").await;
    let team = stored(&db, "team1").await;
    let hooks = Arc::new(Defer(AtomicUsize::new(0)));
    let platform =
        support::platform_with(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None, hooks.clone())
            .await;
    let answer = get(&platform, "/v1/teams/team1", &[ADA]).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(row(&db, "users", "u1").await.get("accessedAt"), before.get("accessedAt"));
    assert_eq!(stored(&db, "team1").await, team);
    assert_eq!(answer.body["$updatedAt"], Json::from(team.1));
    assert_eq!(hooks.0.load(Ordering::Relaxed), 1);

    // A recent user needs no decision, even if a team is still due.
    let mut stamp = Document::default();
    stamp.put("accessedAt", Value::from(recent().as_str()));
    db.update_document("users", "u1", stamp).await.unwrap();
    let fresh =
        support::platform_with(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None, hooks.clone())
            .await;
    assert_eq!(get(&fresh, "/v1/teams/team1", &[ADA]).await.status, 200);
    assert_eq!(hooks.0.load(Ordering::Relaxed), 1);
    remove_databases("access-deferred");
}
