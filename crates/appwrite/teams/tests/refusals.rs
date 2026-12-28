//! Every refusal of the Teams reads, with PHP's status and error body:
//! `type`, `code` and `message`. Cloud's shadow compares only the reads PHP
//! answers with a 2xx, so these are what pins the error paths. The messages
//! are PHP's: `app/config/errors.php`, the `api` init hook's scope check
//! (`app/controllers/shared/api.php:570`), the `UID` and `Text` validators and
//! each action's own, cited by file and line under
//! `src/Appwrite/Platform/Modules/Teams/Http/`.

mod support;

use support::{ADA, Answer, DEE, get, key, query, remove_databases, serving};

/// `(status, type, code, message)` of an error.
fn error(answer: &Answer) -> (u16, &str, i64, &str) {
    (
        answer.status,
        answer.kind(),
        answer.body["code"].as_i64().unwrap_or_default(),
        answer.body["message"].as_str().unwrap_or_default(),
    )
}

const READS: [&str; 5] = [
    "/v1/teams",
    "/v1/teams/team1",
    "/v1/teams/team1/prefs",
    "/v1/teams/team1/memberships",
    "/v1/teams/team1/memberships/m1",
];

const TEAM_NOT_FOUND: (u16, &str, i64, &str) =
    (404, "team_not_found", 404, "Team with the requested ID could not be found.");
const MEMBERSHIP_NOT_FOUND: (u16, &str, i64, &str) =
    (404, "membership_not_found", 404, "Membership with the requested ID could not be found.");
const MISMATCH: (u16, &str, i64, &str) =
    (404, "team_membership_mismatch", 404, "The membership ID does not belong to the team ID.");

/// `api.php:570`: no session, and a key without `teams.read`, whose actor is
/// the key's application user (`app.<project>@service.<hostname>`).
#[utopia_async::test]
async fn no_credentials_and_a_missing_scope() {
    let platform = serving("refusal-scope", "{}").await;
    let users_only = key(&["users.read"]);
    for target in READS {
        let guest = get(&platform, target, &[]).await;
        assert_eq!(
            error(&guest),
            (401, "general_unauthorized_scope", 401, "User (role: guests) missing scopes ([\"teams.read\"])"),
            "{target}"
        );
        let answer = get(&platform, target, &[("x-appwrite-key", &users_only)]).await;
        assert_eq!(
            error(&answer),
            (
                401,
                "general_unauthorized_scope",
                401,
                "app.p1@service.localhost (role: applications) missing scopes ([\"teams.read\"])"
            ),
            "{target}"
        );
    }
    remove_databases("refusal-scope");
}

/// A team the user may not read is not found, as one that does not exist
/// (`Teams/Get.php:53-57`, `Preferences/Get.php:55-59`,
/// `Memberships/XList.php:70-74`, `Memberships/Get.php:61-65`), and a list
/// holds none of it (`Teams/XList.php:93`).
#[utopia_async::test]
async fn a_team_the_user_may_not_read() {
    let platform = serving("refusal-permissions", "{}").await;
    for team in ["team2", "missing"] {
        for target in [
            format!("/v1/teams/{team}"),
            format!("/v1/teams/{team}/prefs"),
            format!("/v1/teams/{team}/memberships"),
            format!("/v1/teams/{team}/memberships/m4"),
        ] {
            assert_eq!(error(&get(&platform, &target, &[ADA]).await), TEAM_NOT_FOUND, "{target}");
        }
    }
    // Dee is no member of `team1`: she is refused it whatever the privacy policy.
    for target in &READS[1..] {
        assert_eq!(error(&get(&platform, target, &[DEE]).await), TEAM_NOT_FOUND, "{target}");
    }
    let dee = get(&platform, "/v1/teams", &[DEE]).await;
    assert_eq!((dee.status, &dee.body["total"]), (200, &serde_json::json!(1)));
    remove_databases("refusal-permissions");
}

/// `Memberships/Get.php:67-75`: a membership that does not exist, that names
/// no user, or that belongs to another team.
#[utopia_async::test]
async fn a_membership_not_found_or_of_another_team() {
    let platform = serving("refusal-membership", "{}").await;
    for (target, caller, expected) in [
        ("/v1/teams/team1/memberships/missing", ADA, MEMBERSHIP_NOT_FOUND),
        ("/v1/teams/team1/memberships/m0", ADA, MEMBERSHIP_NOT_FOUND),
        ("/v1/teams/team1/memberships/m4", ADA, MISMATCH),
        ("/v1/teams/team2/memberships/m1", DEE, MISMATCH),
    ] {
        assert_eq!(error(&get(&platform, target, &[caller]).await), expected, "{target}");
    }
    remove_databases("refusal-membership");
}

/// The parameters' validators, in declaration order: `UID`
/// (`Teams/Get.php:45`, `Preferences/Get.php:47`, `Memberships/XList.php:56`,
/// `Memberships/Get.php:49-50`), `Queries\Teams` and `Queries\Memberships`,
/// `Text(256)` and `Boolean(true)` (`Teams/XList.php:52-54`,
/// `Memberships/XList.php:57-59`).
#[utopia_async::test]
async fn invalid_parameters() {
    let platform = serving("refusal-params", "{}").await;
    let uid = "UID must contain at most 36 chars. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a leading period, hyphen, or underscore";
    let long = "a".repeat(37);
    for (target, param) in [
        (format!("/v1/teams/{long}"), "teamId"),
        (format!("/v1/teams/{long}/prefs"), "teamId"),
        (format!("/v1/teams/{long}/memberships"), "teamId"),
        ("/v1/teams/_team1/memberships/m1".to_owned(), "teamId"),
        (format!("/v1/teams/team1/memberships/{long}"), "membershipId"),
        // The team is validated before the membership.
        (format!("/v1/teams/{long}/memberships/{long}"), "teamId"),
    ] {
        let message = format!("Invalid `{param}` param: {uid}");
        assert_eq!(
            error(&get(&platform, &target, &[ADA]).await),
            (400, "general_argument_invalid", 400, message.as_str()),
            "{target}"
        );
    }

    for list in ["/v1/teams", "/v1/teams/team1/memberships"] {
        let unknown = query(r#"{"method":"equal","attribute":"secret","values":["x"]}"#);
        assert_eq!(
            error(&get(&platform, &format!("{list}?{unknown}"), &[ADA]).await),
            (
                400,
                "general_argument_invalid",
                400,
                "Invalid `queries` param: Invalid query: Attribute not found in schema: secret"
            ),
            "{list}"
        );
        let select = query(r#"{"method":"select","values":["name"]}"#);
        assert_eq!(
            error(&get(&platform, &format!("{list}?{select}"), &[ADA]).await),
            (400, "general_argument_invalid", 400, "Invalid `queries` param: Invalid query method: select"),
            "{list}"
        );
        let search = "x".repeat(257);
        assert_eq!(
            error(&get(&platform, &format!("{list}?search={search}"), &[ADA]).await),
            (
                400,
                "general_argument_invalid",
                400,
                "Invalid `search` param: Value must be a valid string and at least 1 chars and no longer than 256 chars"
            ),
            "{list}"
        );
        assert_eq!(
            error(&get(&platform, &format!("{list}?total=maybe"), &[ADA]).await),
            (400, "general_argument_invalid", 400, "Invalid `total` param: Value must be a valid boolean"),
            "{list}"
        );
    }
    // The queries are validated before the team is looked up (`Memberships/XList.php:56-59` then `:70`).
    let unknown = query(r#"{"method":"equal","attribute":"secret","values":["x"]}"#);
    let answer = get(&platform, &format!("/v1/teams/missing/memberships?{unknown}"), &[ADA]).await;
    assert_eq!(answer.refusal(), (400, "general_argument_invalid"));
    remove_databases("refusal-params");
}

/// `Teams/XList.php:82-86` and `Memberships/XList.php:99-103`: a cursor that
/// is not found, or that the user may not read.
#[utopia_async::test]
async fn a_cursor_not_found() {
    let platform = serving("refusal-cursor", "{}").await;
    for (list, id, label) in [
        ("/v1/teams", "missing", "Team"),
        ("/v1/teams", "team2", "Team"),
        ("/v1/teams/team1/memberships", "missing", "Membership"),
    ] {
        let cursor = query(&format!(r#"{{"method":"cursorAfter","values":["{id}"]}}"#));
        let message = format!("{label} '{id}' for the 'cursor' value not found.");
        assert_eq!(
            error(&get(&platform, &format!("{list}?{cursor}"), &[ADA]).await),
            (400, "general_cursor_not_found", 400, message.as_str()),
            "{list} {id}"
        );
    }
    remove_databases("refusal-cursor");
}
