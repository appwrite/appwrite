//! The names a project's clients address it by ([`Hooks::project_names`]): CE's at every place
//! a request is read by one, and an edition's own in their place.

mod support;

use std::sync::Arc;

use appwrite_core::database::Project;
use appwrite_core::platform::{DefaultHooks, Hooks, Platform, ProjectNames};
use serde_json::json;
use support::{Commands, document, fake_redis, platform_with, pools, remove_databases, seed, send, send_json};
use utopia_cache::Memory;
use utopia_database::Value;

/// The stores of Ada's session, the console user's session and the device, as a cookie holds them.
const ADA: &str = "eyJpZCI6InUxIiwic2VjcmV0Ijoic2VjcmV0In0=";
const ADMIN: &str = "eyJpZCI6ImFkbWluIiwic2VjcmV0Ijoic2VjcmV0In0=";
const DEVICE: &str = "eyJpZCI6ImQxIiwic2VjcmV0Ijoic2VjcmV0In0=";

/// Names every project, the console included, as Cloud names an environment.
struct Renamed;

impl Hooks for Renamed {
    fn project_names(&self, project: &Project) -> ProjectNames {
        ProjectNames {
            session: format!("a_session_{}_env_test", project.id),
            device: format!("a_device_{}_env_test", project.id),
            callback_scheme: format!("appwrite-callback-{}-test", project.id),
        }
    }
}

/// A platform with `hooks` serving the Account and the Users over the databases of `test`, where
/// the console user owns project `p1`'s team.
async fn serving(test: &str, hooks: Arc<dyn Hooks>) -> Platform {
    let pools = pools(test).await;
    let (platform, _) = seed(&pools, "{}").await;
    let team = platform.create_document("teams", document("org", &["any"], &[])).await.unwrap();
    let team = team.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let admin = platform.get_document("users", "admin", Vec::new(), false).await.unwrap();
    let fields = [
        ("userId", Value::from("admin")),
        ("userInternalId", admin.sequence().cloned().unwrap_or_default()),
        ("teamId", Value::from("org")),
        ("roles", utopia_database::value::list([Value::from("owner")])),
        ("confirm", Value::Bool(true)),
    ];
    platform.create_document("memberships", document("owner", &["any"], &fields)).await.unwrap();
    let mut project = platform.get_document("projects", "p1", Vec::new(), false).await.unwrap();
    project.put("teamInternalId", Value::from(team.as_str()));
    platform.update_document("projects", "p1", project).await.unwrap();

    platform_with(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None, "self-hosted", hooks)
        .await
        .module(&appwrite_account::Account)
        .module(&appwrite_users::Users)
}

/// What a request shows, its method, its target and its headers.
type Asked = (&'static str, &'static str, &'static str, Vec<(&'static str, String)>);

/// Every place a request is read by a project's name, each asked with `project`'s names (the
/// session in admin mode with `console`'s): what was asked and the status it got. A session the
/// place does not read by name travels in `X-Appwrite-Session`.
async fn asked(platform: &Platform, project: &ProjectNames, console: &ProjectNames) -> Vec<(&'static str, u16)> {
    let (session, device) = (&project.session, &project.device);
    let header = ("x-appwrite-session", ADA);
    let origin = format!("{}://localhost", project.callback_scheme);
    let requests: Vec<Asked> = vec![
        ("session cookie, an Account read", "GET", "/v1/account", vec![("cookie", format!("{session}={ADA}"))]),
        ("legacy session cookie", "GET", "/v1/account", vec![("cookie", format!("{session}_legacy={ADA}"))]),
        (
            "session in X-Fallback-Cookies",
            "GET",
            "/v1/account",
            vec![("x-fallback-cookies", json!({ session.as_str(): ADA }).to_string())],
        ),
        (
            "session cookie, an Account write",
            "PATCH",
            "/v1/account/prefs",
            vec![("cookie", format!("{session}={ADA}"))],
        ),
        (
            "console session cookie in admin mode, a Users read",
            "GET",
            "/v1/users",
            vec![("x-appwrite-mode", "admin".to_owned()), ("cookie", format!("{}={ADMIN}", console.session))],
        ),
        (
            "device cookie",
            "GET",
            "/v1/account/devices/current",
            vec![header_owned(header), ("cookie", format!("{device}={DEVICE}"))],
        ),
        (
            "legacy device cookie",
            "GET",
            "/v1/account/devices/current",
            vec![header_owned(header), ("cookie", format!("{device}_legacy={DEVICE}"))],
        ),
        (
            "device in X-Fallback-Cookies",
            "GET",
            "/v1/account/devices/current",
            vec![header_owned(header), ("x-fallback-cookies", json!({ device.as_str(): DEVICE }).to_string())],
        ),
        ("callback scheme origin", "GET", "/v1/account", vec![header_owned(header), ("origin", origin)]),
    ];
    let mut seen = Vec::new();
    for (what, method, target, headers) in requests {
        let headers: Vec<(&str, &str)> = headers.iter().map(|(name, value)| (*name, value.as_str())).collect();
        let body = (method == "PATCH").then(|| json!({"prefs": {"theme": "light"}}));
        let answer = send_json(platform, method, target, &headers, body.as_ref()).await;
        // No route served here writes a cookie, under any name.
        for sent in ["set-cookie", "x-fallback-cookies"] {
            assert!(!answer.headers.contains_key(sent), "{what} sent {sent}");
        }
        seen.push((what, answer.status));
    }
    seen
}

fn header_owned((name, value): (&'static str, &str)) -> (&'static str, String) {
    (name, value.to_owned())
}

/// The statuses of [`asked`] when every name is the project's, and when none is.
const SERVED: [u16; 9] = [200; 9];
const REFUSED: [u16; 9] = [401, 401, 401, 401, 401, 404, 404, 404, 403];

fn statuses(seen: &[(&'static str, u16)]) -> Vec<u16> {
    seen.iter().map(|(_, status)| *status).collect()
}

/// `X-Debug-Fallback` of a preflight for project `p1` carrying `cookie`: `false` alone when the
/// cookie is the session's.
async fn preflight(platform: &Platform, cookie: &str) -> String {
    let answer = send(platform, "OPTIONS", "/v1/account?project=p1", &[("cookie", cookie)]).await;
    assert_eq!(answer.status, 204);
    answer.headers["x-debug-fallback"].clone()
}

#[utopia_async::test]
async fn ce_names_a_project_by_its_id() {
    let platform = serving("names-ce", Arc::new(DefaultHooks)).await;
    let names = |id: &str| ProjectNames {
        session: format!("a_session_{id}"),
        device: format!("a_device_{id}"),
        callback_scheme: format!("appwrite-callback-{id}"),
    };
    assert_eq!(ProjectNames::of("p1"), names("p1"));
    assert_eq!(DefaultHooks.project_names(&Project::console("default", "http://localhost")), names("console"));

    let seen = asked(&platform, &names("p1"), &names("console")).await;
    assert_eq!(statuses(&seen), SERVED, "{seen:?}");
    // Another project's names, and in admin mode the project's own, are not read.
    let seen = asked(&platform, &names("p2"), &names("p1")).await;
    assert_eq!(statuses(&seen), REFUSED, "{seen:?}");

    assert_eq!(preflight(&platform, &format!("a_session_p1={ADA}")).await, "false");
    assert_eq!(preflight(&platform, &format!("a_session_p1_legacy={ADA}")).await, "false");
    assert_eq!(preflight(&platform, &format!("a_session_p2={ADA}")).await, "false, true");
    remove_databases("names-ce");
}

#[utopia_async::test]
async fn an_edition_names_a_project_its_own_way() {
    let platform = serving("names-edition", Arc::new(Renamed)).await;
    let project = |id: &str| {
        let mut project = Project::empty();
        project.id = id.to_owned();
        project
    };
    let (p1, console) = (Renamed.project_names(&project("p1")), Renamed.project_names(&project("console")));
    assert_eq!(p1.session, "a_session_p1_env_test");

    let seen = asked(&platform, &p1, &console).await;
    assert_eq!(statuses(&seen), SERVED, "{seen:?}");
    // CE's names are not the project's any more.
    let seen = asked(&platform, &ProjectNames::of("p1"), &ProjectNames::of("console")).await;
    assert_eq!(statuses(&seen), REFUSED, "{seen:?}");

    // A preflight reads no project, so it knows CE's name only.
    assert_eq!(preflight(&platform, &format!("a_session_p1={ADA}")).await, "false");
    assert_eq!(preflight(&platform, &format!("{}={ADA}", p1.session)).await, "false, true");
    remove_databases("names-edition");
}
