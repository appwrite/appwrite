//! `GET /v1/teams`, `GET /v1/teams/:teamId` and `GET /v1/teams/:teamId/prefs`
//! as their callers see them. Each test names the PHP it mirrors, under
//! `src/Appwrite/Platform/Modules/Teams/Http/`.

mod support;

use std::sync::Arc;

use appwrite_core::database::documents::Team;
use appwrite_core::platform::{Context, DefaultHooks, Hooks};
use appwrite_core::response::{Extension, ModelAttribute};
use serde_json::json;
use support::{
    ADA, Arguments, Commands, DEE, bearer, fake_redis, get, key, messages, platform_with, pools, query,
    recording_redis, remove_databases, seed, serving,
};
use utopia_cache::Memory;
use utopia_database::{Attribute, Value};

/// `Teams/XList.php:38`, `Teams/Get.php:31`, `Preferences/Get.php:33`: each
/// route needs `teams.read`, which a guest does not hold.
#[utopia_async::test]
async fn a_guest_and_a_key_without_the_scope_are_refused() {
    let platform = serving("scope", "{}").await;
    let users_only = key(&["users.read"]);
    for target in ["/v1/teams", "/v1/teams/team1", "/v1/teams/team1/prefs"] {
        let guest = get(&platform, target, &[]).await;
        assert_eq!(guest.refusal(), (401, "general_unauthorized_scope"), "{target}");
        assert_eq!(guest.body["message"], "User (role: guests) missing scopes ([\"teams.read\"])");
        let answer = get(&platform, target, &[("x-appwrite-key", &users_only)]).await;
        assert_eq!(answer.refusal(), (401, "general_unauthorized_scope"), "{target}");
    }
    remove_databases("scope");
}

/// `Teams/XList.php:91-104`: a session lists the teams it may read, a key
/// all of them, both with the `total` the filters count.
#[utopia_async::test]
async fn the_list_holds_the_teams_the_caller_may_read() {
    let platform = serving("list", "{}").await;

    let ada = get(&platform, "/v1/teams", &[ADA]).await;
    assert_eq!(ada.status, 200, "{}", ada.body);
    assert_eq!(ada.keys(), ["total", "teams"]);
    assert_eq!(ada.body["total"], 1);
    let crew = &ada.body["teams"][0];
    let keys: Vec<&str> = crew.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["$id", "$createdAt", "$updatedAt", "name", "total", "prefs"]);
    assert_eq!((&crew["$id"], &crew["name"], &crew["total"]), (&json!("team1"), &json!("Crew"), &json!(4)));
    assert_eq!(crew["prefs"], json!({"theme": "dark"}));

    let dee = get(&platform, "/v1/teams", &[DEE]).await;
    assert_eq!(dee.body["total"], 1);
    assert_eq!(dee.body["teams"][0]["$id"], "team2");
    // `Team::filter()`: empty prefs are an object.
    assert_eq!(dee.body["teams"][0]["prefs"], json!({}));

    let read = key(&["teams.read"]);
    let all = get(&platform, "/v1/teams", &[("x-appwrite-key", &read)]).await;
    assert_eq!(all.status, 200, "{}", all.body);
    assert_eq!(all.body["total"], 2);
    let ids: Vec<&Json> = all.body["teams"].as_array().unwrap().iter().map(|team| &team["$id"]).collect();
    assert_eq!(ids, [&json!("team1"), &json!("team2")]);

    // A JWT is the session it was issued for (`auth: JWT`).
    let jwt = bearer("u1", "s1");
    let by_jwt = get(&platform, "/v1/teams", &[("x-appwrite-jwt", &jwt)]).await;
    assert_eq!((by_jwt.status, &by_jwt.body["total"]), (200, &json!(1)), "{}", by_jwt.body);
    remove_databases("list");
}

type Json = serde_json::Value;

/// `Teams/XList.php:52-54` and `:62-98`: the queries, the cursor, `total=false`
/// and their errors.
#[utopia_async::test]
async fn the_list_takes_queries_a_cursor_and_total() {
    let platform = serving("queries", "{}").await;
    let read = key(&["teams.read"]);
    let with_key = [("x-appwrite-key", read.as_str())];

    let limited =
        get(&platform, &format!("/v1/teams?{}", query(r#"{"method":"limit","values":[1]}"#)), &with_key).await;
    assert_eq!(limited.status, 200, "{}", limited.body);
    assert_eq!((&limited.body["total"], limited.body["teams"].as_array().unwrap().len()), (&json!(2), 1));

    let named = get(
        &platform,
        &format!("/v1/teams?{}", query(r#"{"method":"equal","attribute":"name","values":["Other"]}"#)),
        &with_key,
    )
    .await;
    assert_eq!((&named.body["total"], &named.body["teams"][0]["$id"]), (&json!(1), &json!("team2")));

    let ordered =
        get(&platform, &format!("/v1/teams?{}", query(r#"{"method":"orderDesc","attribute":"total"}"#)), &with_key)
            .await;
    assert_eq!(ordered.body["teams"][0]["$id"], "team1");

    let after =
        get(&platform, &format!("/v1/teams?{}", query(r#"{"method":"cursorAfter","values":["team1"]}"#)), &with_key)
            .await;
    assert_eq!(after.status, 200, "{}", after.body);
    // `total` counts the filters alone: the cursor does not narrow it.
    assert_eq!((&after.body["total"], after.body["teams"].as_array().unwrap().len()), (&json!(2), 1));
    assert_eq!(after.body["teams"][0]["$id"], "team2");

    // `Teams/XList.php:82-86`: a cursor the caller cannot read is not found.
    for (headers, id) in [(&with_key[..], "missing"), (&[ADA][..], "team2")] {
        let target = format!("/v1/teams?{}", query(&format!(r#"{{"method":"cursorAfter","values":["{id}"]}}"#)));
        let answer = get(&platform, &target, headers).await;
        assert_eq!(answer.refusal(), (400, "general_cursor_not_found"), "{id}");
        assert_eq!(answer.body["message"], format!("Team '{id}' for the 'cursor' value not found."));
    }

    // `Queries\Teams`: an attribute it does not allow, and a method no list takes.
    let unknown = get(
        &platform,
        &format!("/v1/teams?{}", query(r#"{"method":"equal","attribute":"prefs","values":["x"]}"#)),
        &with_key,
    )
    .await;
    assert_eq!(unknown.refusal(), (400, "general_argument_invalid"));
    assert_eq!(unknown.body["message"], "Invalid `queries` param: Invalid query: Attribute not found in schema: prefs");
    let select =
        get(&platform, &format!("/v1/teams?{}", query(r#"{"method":"select","values":["name"]}"#)), &with_key).await;
    assert_eq!(select.refusal(), (400, "general_argument_invalid"));

    let untotalled = get(&platform, "/v1/teams?total=false", &with_key).await;
    assert_eq!((&untotalled.body["total"], untotalled.body["teams"].as_array().unwrap().len()), (&json!(0), 2));
    let invalid = get(&platform, "/v1/teams?total=maybe", &with_key).await;
    assert_eq!(invalid.refusal(), (400, "general_argument_invalid"));
    assert_eq!(invalid.body["message"], "Invalid `total` param: Value must be a valid boolean");

    let long = "x".repeat(257);
    let search = get(&platform, &format!("/v1/teams?search={long}"), &with_key).await;
    assert_eq!(search.refusal(), (400, "general_argument_invalid"));
    assert_eq!(
        search.body["message"],
        "Invalid `search` param: Value must be a valid string and at least 1 chars and no longer than 256 chars"
    );
    remove_databases("queries");
}

/// `Teams/Get.php:45-59` and `Preferences/Get.php:47-69`: a team the caller
/// cannot read is not found, and its prefs are the team's.
#[utopia_async::test]
async fn a_team_and_its_prefs() {
    let platform = serving("get", "{}").await;

    let team = get(&platform, "/v1/teams/team1", &[ADA]).await;
    assert_eq!(team.status, 200, "{}", team.body);
    assert_eq!(team.keys(), ["$id", "$createdAt", "$updatedAt", "name", "total", "prefs"]);
    assert_eq!(
        (&team.body["$id"], &team.body["name"], &team.body["total"]),
        (&json!("team1"), &json!("Crew"), &json!(4))
    );
    let prefs = get(&platform, "/v1/teams/team1/prefs", &[ADA]).await;
    assert_eq!((prefs.status, &prefs.body), (200, &json!({"theme": "dark"})));

    for target in ["/v1/teams/team2", "/v1/teams/team2/prefs", "/v1/teams/missing", "/v1/teams/missing/prefs"] {
        let answer = get(&platform, target, &[ADA]).await;
        assert_eq!(answer.refusal(), (404, "team_not_found"), "{target}");
        assert_eq!(answer.body["message"], "Team with the requested ID could not be found.");
    }

    let read = key(&["teams.read"]);
    let other = get(&platform, "/v1/teams/team2/prefs", &[("x-appwrite-key", &read)]).await;
    assert_eq!((other.status, &other.body), (200, &json!({})));

    // `UID`: at most 36 characters, of a-z, A-Z, 0-9, period, hyphen and underscore.
    let long = "a".repeat(37);
    for target in [format!("/v1/teams/{long}"), format!("/v1/teams/{long}/prefs"), "/v1/teams/_x".to_owned()] {
        let answer = get(&platform, &target, &[ADA]).await;
        assert_eq!(answer.refusal(), (400, "general_argument_invalid"), "{target}");
        assert!(answer.body["message"].as_str().unwrap().starts_with("Invalid `teamId` param: "), "{}", answer.body);
    }
    remove_databases("get");
}

/// Cloud's `Team` model (`ssoRequired`, default `false`), as an edition adds it.
struct SingleSignOn;

static SSO_REQUIRED: [ModelAttribute; 1] = [ModelAttribute { key: "ssoRequired", default: Json::Bool(false) }];

impl Hooks for SingleSignOn {
    fn team_attributes(&self, _context: &Context) -> &'static [ModelAttribute] {
        &SSO_REQUIRED
    }
}

/// `Response::output()`: an attribute an edition's `team` model adds follows CE's, as the team
/// holds it, or its default when the team holds none. CE's model adds none.
#[utopia_async::test]
async fn an_edition_s_team_attributes_follow_ce_s() {
    let pools = pools("edition-attributes").await;
    let (_, db) = seed(&pools, "{}").await;
    db.create_attribute("teams", Attribute::boolean("ssoRequired")).await.unwrap();
    let mut crew = db.get_document("teams", "team1", Vec::new(), false).await.unwrap();
    crew.put("ssoRequired", Value::Bool(true));
    db.update_document("teams", "team1", crew).await.unwrap();

    let platform =
        platform_with(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None, Arc::new(SingleSignOn))
            .await;
    let read = key(&["teams.read"]);
    let with_key = [("x-appwrite-key", read.as_str())];

    let one = get(&platform, "/v1/teams/team1", &with_key).await;
    assert_eq!(one.status, 200, "{}", one.body);
    let keys: Vec<&str> = one.body.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["$id", "$createdAt", "$updatedAt", "name", "total", "prefs", "ssoRequired"]);
    assert_eq!(one.body["ssoRequired"], json!(true));
    // `team2` holds no `ssoRequired`: the model's default.
    let other = get(&platform, "/v1/teams/team2", &with_key).await;
    assert_eq!(other.body["ssoRequired"], json!(false));

    let all = get(&platform, "/v1/teams", &with_key).await;
    assert_eq!(all.status, 200, "{}", all.body);
    let listed: Vec<(&Json, &Json)> =
        all.body["teams"].as_array().unwrap().iter().map(|team| (&team["$id"], &team["ssoRequired"])).collect();
    assert_eq!(listed, [(&json!("team1"), &json!(true)), (&json!("team2"), &json!(false))]);

    let ce =
        platform_with(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None, Arc::new(DefaultHooks))
            .await;
    let one = get(&ce, "/v1/teams/team1", &with_key).await;
    assert_eq!(one.status, 200, "{}", one.body);
    assert!(one.body.get("ssoRequired").is_none(), "{}", one.body);
    remove_databases("edition-attributes");
}

/// A model computed from each team, as Cloud renders the console's teams as organizations, and
/// `ssoRequired` among Cloud's `Team` attributes, which it replaces.
struct Organizations;

impl Hooks for Organizations {
    fn team_attributes(&self, _context: &Context) -> &'static [ModelAttribute] {
        &SSO_REQUIRED
    }

    fn team_model(&self, context: &Context, team: &Team) -> Option<Extension> {
        (team.id != "team2")
            .then(|| vec![("named", json!(format!("{}:{}", context.project.id, team.id))), ("plan", Json::Null)])
    }
}

/// `Response::output()` of an edition's model whose values are computed: they follow CE's
/// attributes in place of [`Hooks::team_attributes`], on a team and on each team of a list. A
/// team the hook leaves alone renders [`Hooks::team_attributes`].
#[utopia_async::test]
async fn an_edition_s_team_model_follows_ce_s_attributes() {
    let pools = pools("edition-model").await;
    seed(&pools, "{}").await;
    let platform =
        platform_with(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None, Arc::new(Organizations))
            .await;
    let read = key(&["teams.read"]);
    let with_key = [("x-appwrite-key", read.as_str())];

    let one = get(&platform, "/v1/teams/team1", &with_key).await;
    assert_eq!(one.status, 200, "{}", one.body);
    let keys: Vec<&str> = one.body.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["$id", "$createdAt", "$updatedAt", "name", "total", "prefs", "named", "plan"]);
    assert_eq!((&one.body["named"], &one.body["plan"]), (&json!("p1:team1"), &Json::Null));
    let other = get(&platform, "/v1/teams/team2", &with_key).await;
    assert_eq!(other.body.get("named"), None, "{}", other.body);
    assert_eq!(other.body["ssoRequired"], json!(false));

    let all = get(&platform, "/v1/teams", &with_key).await;
    assert_eq!(all.status, 200, "{}", all.body);
    let teams = all.body["teams"].as_array().unwrap();
    assert_eq!(teams[0]["named"], json!("p1:team1"));
    assert_eq!((teams[1].get("named"), &teams[1]["ssoRequired"]), (None, &json!(false)));
    remove_databases("edition-model");
}

/// An edition that queues a job for every platform document purged, as Cloud queues its
/// cross-region cache purges.
struct PlatformPurges;

struct Queued(appwrite_core::queue::Publisher);

#[async_trait::async_trait]
impl utopia_database::hook::Lifecycle for Queued {
    async fn handle(&self, event: &utopia_database::event::Domain) -> utopia_database::Result<()> {
        if let utopia_database::event::Domain::DocumentPurged { collection, id } = event {
            self.0.publish("v1-purges", &json!({ "collection": collection, "id": id })).await.unwrap();
        }
        Ok(())
    }
}

impl Hooks for PlatformPurges {
    fn platform_hooks(
        &self,
        _config: &appwrite_core::config::Config,
        publisher: &appwrite_core::queue::Publisher,
    ) -> Vec<utopia_database::database::Hook> {
        vec![utopia_database::database::Hook::lifecycle(Arc::new(Queued(publisher.clone())))]
    }
}

/// The hooks an edition adds to the platform databases are made at boot, with the process's
/// publisher, and hear every platform database the state opens.
#[utopia_async::test]
async fn an_edition_s_platform_hooks_queue_through_the_state_s_publisher() {
    let pools = pools("platform-hooks").await;
    seed(&pools, "{}").await;
    let arguments = Arguments::default();
    let redis = recording_redis(Commands::default(), arguments.clone());
    let platform = platform_with(&pools, Arc::new(Memory::new()), redis, None, Arc::new(PlatformPurges)).await;

    let databases = &platform.state().databases;
    let unchecked = appwrite_core::database::Databases::unchecked;
    databases.platform(unchecked()).unwrap().purge_cached_document("projects", "p1").await.unwrap();
    databases.platform(unchecked()).unwrap().purge_cached_document("keys", "k1").await.unwrap();

    let queued: Vec<Json> = messages(&arguments, "LPUSH", "utopia-queue.queue.v1-purges")
        .into_iter()
        .map(|job| job["payload"].clone())
        .collect();
    assert_eq!(queued, [json!({ "collection": "projects", "id": "p1" }), json!({ "collection": "keys", "id": "k1" })]);
    remove_databases("platform-hooks");
}

/// Drive the typed adapter through the same HTTP service as the Teams reads.
#[utopia_async::test]
async fn typed_dispatch_validates_named_inputs_before_calling_the_action() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use appwrite_core::database::collections;
    use appwrite_core::platform::params::{Bool, QueryList, Text, Uid};
    use appwrite_core::platform::{ActionContext, Group, Labels, Module, Reply, Route};
    use appwrite_core::{Result, ok, params, route};
    use utopia_http::Method;

    static CALLS: AtomicUsize = AtomicUsize::new(0);

    params! { Params {
        team_id: param!("teamId", Uid, "Team ID."),
        search: param!("search", Text(64, "all"), "Search term."),
        total: param!("total", Bool(true), "Count results."),
        filters: param!("filters", QueryList(&collections::TEAMS, "Teams"), "Team filters."),
    } }

    async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
        CALLS.fetch_add(1, Ordering::Relaxed);
        Ok(context.ok(&(params.team_id, params.search, params.total, params.filters.into_inner().len())))
    }

    struct TypedTeams;
    impl Module for TypedTeams {
        fn name(&self) -> &'static str {
            "teams"
        }

        fn routes(&self) -> Vec<Route> {
            vec![route!(
                Method::GET, "/v1/teams/:teamId/typed",
                namespace: "teams",
                name: "typedTeams",
                sdk: "typed",
                scopes: &["teams.read"],
                groups: &[Group::Api, Group::Teams],
                labels: Labels::NONE,
                summary: "Typed dispatch",
                description: "Exercise the generated reader.",
                group: "teams",
                auth: &["Session"],
                params: Params,
                responses: &[ok!("any")],
                action: action,
            )]
        }
    }

    let platform = serving("typed_dispatch", "{}").await.module(&TypedTeams);
    let path = "/v1/teams/team1/typed";
    let defaults = get(&platform, &format!("{path}?teamId=ignored"), &[ADA]).await;
    assert_eq!(defaults.status, 200);
    assert_eq!(defaults.body, json!(["team1", "all", true, 0]));

    let filters = query(r#"{"method":"limit","values":[1]}"#).replacen("queries", "filters", 1);
    let provided = get(&platform, &format!("{path}?search=crew&total=false&{filters}"), &[ADA]).await;
    assert_eq!(provided.status, 200);
    assert_eq!(provided.body, json!(["team1", "crew", false, 1]));

    let invalid = query(r#"{"method":"equal","attribute":"prefs","values":["x"]}"#).replacen("queries", "filters", 1);
    let rejected = get(&platform, &format!("{path}?{invalid}"), &[ADA]).await;
    assert_eq!(rejected.refusal(), (400, "general_argument_invalid"));
    assert_eq!(
        rejected.body["message"],
        "Invalid `filters` param: Invalid query: Attribute not found in schema: prefs"
    );
    assert_eq!(CALLS.load(Ordering::Relaxed), 2);
    remove_databases("typed_dispatch");
}

#[utopia_async::test]
async fn team_updates_check_access_and_replace_only_the_requested_fields() {
    use support::{BOB, send_body};

    let platform = serving("updates", "{}").await;
    let json = ("content-type", "application/json");
    let path = "/v1/teams/team1";
    let prefs = "/v1/teams/team1/prefs";
    let rename = r#"{"name":"Crew two"}"#;
    let replace = r#"{"prefs":{"flags":[true,false]}}"#;
    for (target, body) in [(path, rename), (prefs, replace)] {
        let denied = send_body(&platform, "PUT", target, &[BOB, json], body.into()).await;
        assert_eq!(denied.refusal(), (401, "user_unauthorized"));
        let hidden = send_body(&platform, "PUT", target, &[DEE, json], body.into()).await;
        assert_eq!(hidden.refusal(), (404, "team_not_found"));
    }
    let before = get(&platform, path, &[ADA]).await;
    assert_eq!(before.body["name"], "Crew");
    assert_eq!(before.body["prefs"], json!({"theme":"dark"}));

    let owner = [ADA, json];
    let renamed = send_body(&platform, "PUT", path, &owner, rename.into()).await;
    assert_eq!(renamed.status, 200);
    assert_eq!(renamed.body["name"], "Crew two");
    assert_eq!(renamed.body["prefs"], before.body["prefs"]);
    for _ in 0..2 {
        let result = send_body(&platform, "PUT", prefs, &owner, replace.into()).await;
        assert_eq!(result.status, 200);
        assert_eq!(result.body, json!({"flags":[true,false]}));
        assert_eq!(get(&platform, prefs, &[ADA]).await.body, result.body);
    }
    let nested = r#"{"prefs":{"panel":{},"order":[],"deep":{"inner":{}}}}"#;
    let result = send_body(&platform, "PUT", prefs, &owner, nested.into()).await;
    assert_eq!(result.status, 200);
    assert_eq!(result.body, json!({"panel":{},"order":[],"deep":{"inner":{}}}));
    let restored = send_body(&platform, "PUT", prefs, &owner, replace.into()).await;
    assert_eq!(restored.status, 200);
    let invalid = send_body(&platform, "PUT", prefs, &owner, r#"{"prefs":{"$id":42}}"#.into()).await;
    assert_eq!(invalid.refusal(), (400, "document_invalid_structure"));
    assert_eq!(get(&platform, prefs, &[ADA]).await.body, json!({"flags":[true,false]}));
    let cleared = send_body(&platform, "PUT", prefs, &owner, r#"{"prefs":{}}"#.into()).await;
    assert_eq!(cleared.status, 200);
    assert_eq!(cleared.body, json!({}));
    let after = get(&platform, path, &[ADA]).await;
    assert_eq!(after.body["name"], "Crew two");
    assert_eq!(after.body["prefs"], json!({}));
    remove_databases("updates");
}

#[utopia_async::test]
async fn deleting_a_team_cleans_up_only_its_memberships() {
    let pools = pools("team-delete").await;
    let (_, db) = seed(&pools, "{}").await;
    let api = support::platform(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None).await;
    let path = "/v1/teams/team1";
    assert_eq!(support::send(&api, "DELETE", path, &[support::BOB]).await.status, 401);
    assert_eq!(db.count("memberships", Vec::new(), None).await.unwrap(), 6);
    assert_eq!(support::send(&api, "DELETE", path, &[ADA]).await.status, 204);
    assert_eq!(get(&api, path, &[ADA]).await.status, 404);
    for id in ["m0", "m1", "m2", "m3", "m5"] {
        assert!(db.get_document("memberships", id, Vec::new(), false).await.unwrap().is_empty());
    }
    assert!(!db.get_document("memberships", "m4", Vec::new(), false).await.unwrap().is_empty());
    remove_databases("team-delete");
}

/// A team that is gone by the time it is deleted was not found.
#[utopia_async::test]
async fn deleting_a_team_that_is_already_gone_is_not_found() {
    let pools = pools("team-delete-gone").await;
    let (_, db) = seed(&pools, "{}").await;
    let api = support::platform(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None).await;
    let path = "/v1/teams/team1";
    // The API has read the team, and another connection removes it.
    assert_eq!(get(&api, path, &[ADA]).await.status, 200);
    assert!(db.delete_document("teams", "team1").await.unwrap());
    let gone = support::send(&api, "DELETE", path, &[ADA]).await;
    assert_eq!(gone.refusal(), (404, "team_not_found"));
    remove_databases("team-delete-gone");
}

#[utopia_async::test]
async fn team_creation_is_atomic_and_server_keys_do_not_join() {
    let platform = serving("team-create", "{}").await;
    let json = ("content-type", "application/json");
    let payload = r#"{"teamId":"new-team","name":"New","roles":["editor"]}"#;
    let created = support::send_body(&platform, "POST", "/v1/teams", &[ADA, json], payload.into()).await;
    assert_eq!(created.status, 201);
    assert_eq!(created.body["total"], 1);
    let retry = support::send_body(&platform, "POST", "/v1/teams", &[ADA, json], payload.into()).await;
    assert_eq!(retry.refusal(), (409, "team_already_exists"));
    let members = get(&platform, "/v1/teams/new-team/memberships", &[ADA]).await;
    assert_eq!(members.body["total"], 1);
    let member = &members.body["memberships"][0];
    assert_eq!(member["confirm"], true);
    assert_eq!(member["roles"], json!(["editor", "owner"]));

    let writer = key(&["teams.write"]);
    let headers = [("x-appwrite-key", writer.as_str()), json];
    let payload = r#"{"teamId":"unique()","name":"Service"}"#;
    let server = support::send_body(&platform, "POST", "/v1/teams", &headers, payload.into()).await;
    assert_eq!(server.status, 201);
    assert_eq!(server.body["total"], 0);
    assert_ne!(server.body["$id"], "unique()");
    remove_databases("team-create");
}

/// A role leaves out the identifier `0`, so a team of that ID could not be stored.
#[utopia_async::test]
async fn a_new_team_cannot_have_the_id_zero() {
    let platform = serving("team-zero", "{}").await;
    let writer = key(&["teams.write", "teams.read"]);
    let json = ("content-type", "application/json");
    let as_key = ("x-appwrite-key", writer.as_str());
    let body = |id: &str| json!({"teamId": id, "name": "Zero"}).to_string();
    let before = get(&platform, "/v1/teams", &[as_key]).await.body["total"].clone();
    for caller in [ADA, as_key] {
        let answer = support::send_body(&platform, "POST", "/v1/teams", &[caller, json], body("0").into()).await;
        assert_eq!(answer.refusal(), (400, "general_argument_invalid"), "{}", answer.body);
    }
    assert_eq!(get(&platform, "/v1/teams", &[as_key]).await.body["total"], before, "a refused team was stored");
    for id in ["00", "0a", "unique()"] {
        let answer = support::send_body(&platform, "POST", "/v1/teams", &[ADA, json], body(id).into()).await;
        assert_eq!(answer.status, 201, "{id}: {}", answer.body);
    }
    remove_databases("team-zero");
}
