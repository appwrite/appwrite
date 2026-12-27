//! `GET /v1/teams/:teamId/memberships` and
//! `GET /v1/teams/:teamId/memberships/:membershipId`, under each membership
//! privacy policy and to each kind of caller. Each test names the PHP it
//! mirrors, under `src/Appwrite/Platform/Modules/Teams/Http/Memberships/`.

mod support;

use std::sync::Arc;

use appwrite_core::platform::Hooks;
use serde_json::{Value as Json, json};
use support::{
    ADA, Arguments, BOB, Commands, DEE, EVE, fake_redis, get, key, messages, platform, platform_with, pools, query,
    recording_redis, remove_databases, seed, serving,
};
use utopia_cache::Memory;

/// The policy that hides every member field it governs.
const HIDDEN: &str = r#"{"membershipsUserName":false,"membershipsUserEmail":false,"membershipsMfa":false,"membershipsUserId":false,"membershipsUserPhone":false,"membershipsUserAccessedAt":false}"#;

/// The `membership` model's keys, in order.
const KEYS: [&str; 15] = [
    "$id",
    "$createdAt",
    "$updatedAt",
    "userId",
    "userName",
    "userEmail",
    "userPhone",
    "teamId",
    "teamName",
    "invited",
    "joined",
    "confirm",
    "mfa",
    "userAccessedAt",
    "roles",
];

/// What a membership shows of its member: `(id, userId, userName, userEmail,
/// userPhone, mfa, userAccessedAt)`.
fn member(membership: &Json) -> (&str, &str, &str, &str, &str, bool, &str) {
    let text = |key: &str| membership[key].as_str().unwrap_or_else(|| panic!("{key}: {membership}"));
    (
        text("$id"),
        text("userId"),
        text("userName"),
        text("userEmail"),
        text("userPhone"),
        membership["mfa"].as_bool().unwrap(),
        text("userAccessedAt"),
    )
}

fn listed(body: &Json) -> Vec<(&str, &str, &str, &str, &str, bool, &str)> {
    body["memberships"].as_array().unwrap().iter().map(member).collect()
}

/// The seeded `accessedAt` of Ada and Bob.
const ACCESSED: &str = "2026-06-01T00:00:00.000+00:00";

/// The caller's own `userAccessedAt`, which the request itself stamped
/// before the action read it, as PHP's `api` init hook does.
const NOW: &str = "now";

/// [`listed`], with an `accessedAt` the request stamped as [`NOW`].
fn stamped(body: &Json) -> Vec<(&str, &str, &str, &str, &str, bool, &str)> {
    let mut members = listed(body);
    for member in &mut members {
        if !member.6.is_empty() && member.6 != ACCESSED {
            assert!(member.6 > ACCESSED, "{}", member.6);
            member.6 = NOW;
        }
    }
    members
}

/// `XList.php:42`, `Get.php:35`: each route needs `teams.read`.
#[utopia_async::test]
async fn a_guest_is_refused_with_the_scope_the_route_needs() {
    let platform = serving("memberships-scope", "{}").await;
    for target in ["/v1/teams/team1/memberships", "/v1/teams/team1/memberships/m1"] {
        let answer = get(&platform, target, &[]).await;
        assert_eq!(answer.refusal(), (401, "general_unauthorized_scope"), "{target}");
        assert_eq!(answer.body["message"], "User (role: guests) missing scopes ([\"teams.read\"])");
    }
    remove_databases("memberships-scope");
}

/// `XList.php:124-198` under the default policy (`XList.php:127-134`): every
/// field but `userAccessedAt` shows, `mfa` only with a factor to enforce it
/// (`XList.php:156-171`), and the membership left without its user is not
/// listed though `total` counts it (`XList.php:108-124`).
#[utopia_async::test]
async fn a_member_lists_the_team_under_the_default_policy() {
    let platform = serving("memberships-default", "{}").await;

    let answer = get(&platform, "/v1/teams/team1/memberships", &[BOB]).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.keys(), ["total", "memberships"]);
    assert_eq!(answer.body["total"], 5);
    let first = &answer.body["memberships"][0];
    let keys: Vec<&str> = first.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, KEYS);
    assert_eq!(
        (&first["teamId"], &first["teamName"], &first["roles"], &first["confirm"]),
        (&json!("team1"), &json!("Crew"), &json!(["owner"]), &json!(true))
    );
    assert_eq!(
        (&first["invited"], &first["joined"]),
        (&json!("2026-01-01T00:00:00.000+00:00"), &json!("2026-01-02T00:00:00.000+00:00"))
    );
    assert_eq!(
        stamped(&answer.body),
        [
            ("m1", "u1", "Ada", "ada@example.com", "+15550001", false, ""),
            // Bob's own: every field, `userAccessedAt` too (`XList.php:144-150`).
            ("m2", "u2", "Bob", "bob@example.com", "+15550002", true, NOW),
            ("m3", "u3", "Cy", "cy@example.com", "", true, ""),
            ("m5", "u5", "Eve", "eve@example.com", "", false, ""),
        ]
    );
    remove_databases("memberships-default");
}

/// `XList.php:136-150` and `:173-193`: the policy hides other members'
/// fields, `userId` included; a member still sees all of their own.
#[utopia_async::test]
async fn the_policy_hides_other_members_but_not_the_caller() {
    let platform = serving("memberships-hidden", HIDDEN).await;

    let answer = get(&platform, "/v1/teams/team1/memberships", &[ADA]).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(
        stamped(&answer.body),
        [
            ("m1", "u1", "Ada", "ada@example.com", "+15550001", false, NOW),
            ("m2", "", "", "", "", false, ""),
            ("m3", "", "", "", "", false, ""),
            ("m5", "", "", "", "", false, ""),
        ]
    );
    // The membership's own fields stay.
    assert_eq!(
        (&answer.body["memberships"][1]["teamName"], &answer.body["memberships"][1]["roles"]),
        (&json!("Crew"), &json!(["member"]))
    );

    // `Get.php:92-97`: the same of one membership.
    let other = get(&platform, "/v1/teams/team1/memberships/m2", &[ADA]).await;
    assert_eq!(other.status, 200, "{}", other.body);
    assert_eq!(member(&other.body), ("m2", "", "", "", "", false, ""));
    let own = get(&platform, "/v1/teams/team1/memberships/m2", &[BOB]).await;
    let own = json!({ "memberships": [own.body] });
    assert_eq!(stamped(&own), [("m2", "u2", "Bob", "bob@example.com", "+15550002", true, NOW)]);
    remove_databases("memberships-hidden");
}

/// `XList.php:127-134`: each setting on its own, `userAccessedAt` shown when
/// the project turns it on.
#[utopia_async::test]
async fn each_setting_hides_its_own_field() {
    for (n, (auths, expected)) in [
        (r#"{"membershipsUserName":false}"#, ("m3", "u3", "", "cy@example.com", "", true, "")),
        (r#"{"membershipsUserEmail":false}"#, ("m3", "u3", "Cy", "", "", true, "")),
        (r#"{"membershipsMfa":false}"#, ("m3", "u3", "Cy", "cy@example.com", "", false, "")),
        (r#"{"membershipsUserId":false}"#, ("m3", "", "Cy", "cy@example.com", "", true, "")),
        (r#"{"membershipsUserPhone":false}"#, ("m2", "u2", "Bob", "bob@example.com", "", true, "")),
        (r#"{"membershipsUserAccessedAt":true}"#, ("m2", "u2", "Bob", "bob@example.com", "+15550002", true, ACCESSED)),
    ]
    .into_iter()
    .enumerate()
    {
        let test = format!("memberships-settings-{n}");
        let pools = pools(&test).await;
        seed(&pools, auths).await;
        let platform = support::platform(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None).await;
        let id = expected.0;
        let caller = if id == "m2" { EVE } else { ADA };
        let answer = get(&platform, &format!("/v1/teams/team1/memberships/{id}"), &[caller]).await;
        assert_eq!(answer.status, 200, "{auths}: {}", answer.body);
        assert_eq!(member(&answer.body), expected, "{auths}");
        let list = get(&platform, "/v1/teams/team1/memberships", &[caller]).await;
        let found = listed(&list.body).into_iter().find(|m| m.0 == id).unwrap();
        assert_eq!(found, expected, "{auths}: the list");
        remove_databases(&test);
    }
}

/// `XList.php:136-142`: a key sees past the policy (`User::isKey()`).
#[utopia_async::test]
async fn a_key_sees_every_field() {
    let platform = serving("memberships-key", HIDDEN).await;
    let read = key(&["teams.read"]);
    let answer = get(&platform, "/v1/teams/team1/memberships", &[("x-appwrite-key", &read)]).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(
        listed(&answer.body),
        [
            ("m1", "u1", "Ada", "ada@example.com", "+15550001", false, ACCESSED),
            ("m2", "u2", "Bob", "bob@example.com", "+15550002", true, ACCESSED),
            ("m3", "u3", "Cy", "cy@example.com", "", true, ""),
            ("m5", "u5", "Eve", "eve@example.com", "", false, ""),
        ]
    );
    let one = get(&platform, "/v1/teams/team1/memberships/m3", &[("x-appwrite-key", &read)]).await;
    assert_eq!(member(&one.body), ("m3", "u3", "Cy", "cy@example.com", "", true, ""));
    remove_databases("memberships-key");
}

/// `XList.php:152-154`, `Get.php:99-101`: each member is `getDocument('users', ...)`, so a
/// copy of the user the document cache still holds is what the membership shows, as PHP
/// shows it, though the row has moved on (here, written through another cache).
#[utopia_async::test]
async fn a_member_is_read_through_the_document_cache() {
    let pools = pools("memberships-cached").await;
    let (_, db) = seed(&pools, "{}").await;
    let platform = platform(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None).await;
    let read = key(&["teams.read"]);
    let header = [("x-appwrite-key", read.as_str())];

    let first = get(&platform, "/v1/teams/team1/memberships", &header).await;
    assert_eq!(first.status, 200, "{}", first.body);
    assert_eq!(listed(&first.body)[0].6, ACCESSED);

    let mut later = utopia_database::Document::default();
    later.put("accessedAt", utopia_database::Value::from("2026-07-01T00:00:00.000+00:00"));
    db.update_document("users", "u1", later).await.unwrap();

    let list = get(&platform, "/v1/teams/team1/memberships", &header).await;
    assert_eq!(listed(&list.body)[0], ("m1", "u1", "Ada", "ada@example.com", "+15550001", false, ACCESSED));
    let one = get(&platform, "/v1/teams/team1/memberships/m1", &header).await;
    assert_eq!(member(&one.body).6, ACCESSED);
    remove_databases("memberships-cached");
}

/// An edition's privileged role (Cloud's `User::isPrivileged()`), here Bob's.
struct BobIsPrivileged;

impl Hooks for BobIsPrivileged {
    fn privileged_role(&self, role: &str) -> bool {
        role == "user:u2"
    }
}

/// `XList.php:136-142`, `Get.php:92-97`: a user the edition makes privileged
/// sees past the policy.
#[utopia_async::test]
async fn an_edition_s_privileged_role_sees_every_field() {
    let pools = pools("memberships-privileged").await;
    seed(&pools, HIDDEN).await;
    let platform = platform_with(
        &pools,
        Arc::new(Memory::new()),
        fake_redis(Commands::default()),
        None,
        Arc::new(BobIsPrivileged),
    )
    .await;
    let bob = get(&platform, "/v1/teams/team1/memberships/m3", &[BOB]).await;
    assert_eq!(bob.status, 200, "{}", bob.body);
    assert_eq!(member(&bob.body), ("m3", "u3", "Cy", "cy@example.com", "", true, ""));
    let list = get(&platform, "/v1/teams/team1/memberships", &[BOB]).await;
    assert_eq!(listed(&list.body)[0], ("m1", "u1", "Ada", "ada@example.com", "+15550001", false, ACCESSED));
    // Ada holds no such role.
    let ada = get(&platform, "/v1/teams/team1/memberships/m3", &[ADA]).await;
    assert_eq!(member(&ada.body), ("m3", "", "", "", "", false, ""));
    remove_databases("memberships-privileged");
}

/// `Get.php:61-75`: the team first, then the membership, which must name a
/// user and belong to the team.
#[utopia_async::test]
async fn a_membership_is_found_in_its_own_team() {
    let platform = serving("memberships-get", "{}").await;

    let found = get(&platform, "/v1/teams/team1/memberships/m3", &[ADA]).await;
    assert_eq!(found.status, 200, "{}", found.body);
    let keys: Vec<&str> = found.body.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, KEYS);
    assert_eq!(member(&found.body), ("m3", "u3", "Cy", "cy@example.com", "", true, ""));
    assert_eq!(found.body["teamName"], "Crew");

    for (target, caller, refusal) in [
        // A team the caller cannot read, before its membership is looked at.
        ("/v1/teams/team2/memberships/m4", ADA, (404, "team_not_found")),
        ("/v1/teams/missing/memberships/m1", ADA, (404, "team_not_found")),
        ("/v1/teams/team1/memberships/missing", ADA, (404, "membership_not_found")),
        // `m0` names no user (`Get.php:69`).
        ("/v1/teams/team1/memberships/m0", ADA, (404, "membership_not_found")),
        // Dee's membership is of another team (`Get.php:73`).
        ("/v1/teams/team1/memberships/m4", ADA, (404, "team_membership_mismatch")),
        ("/v1/teams/team2/memberships/m1", DEE, (404, "team_membership_mismatch")),
    ] {
        let answer = get(&platform, target, &[caller]).await;
        assert_eq!(answer.refusal(), refusal, "{target}: {}", answer.body);
    }
    let long = "a".repeat(37);
    let invalid = get(&platform, &format!("/v1/teams/team1/memberships/{long}"), &[ADA]).await;
    assert_eq!(invalid.refusal(), (400, "general_argument_invalid"));
    assert!(invalid.body["message"].as_str().unwrap().starts_with("Invalid `membershipId` param: "));
    remove_databases("memberships-get");
}

/// `XList.php:56-59`, `:70-121`: the team, the queries, the cursor and
/// `total`.
#[utopia_async::test]
async fn the_list_takes_queries_a_cursor_and_total() {
    let platform = serving("memberships-queries", "{}").await;

    let missing = get(&platform, "/v1/teams/team2/memberships", &[ADA]).await;
    assert_eq!(missing.refusal(), (404, "team_not_found"));
    // `XList.php:70-79`: the team is looked up before the queries are parsed, after they are validated.
    let invalid =
        format!("/v1/teams/missing/memberships?{}", query(r#"{"method":"equal","attribute":"secret","values":["x"]}"#));
    let answer = get(&platform, &invalid, &[ADA]).await;
    assert_eq!(answer.refusal(), (400, "general_argument_invalid"));
    assert_eq!(answer.body["message"], "Invalid `queries` param: Invalid query: Attribute not found in schema: secret");

    let limited =
        get(&platform, &format!("/v1/teams/team1/memberships?{}", query(r#"{"method":"limit","values":[2]}"#)), &[ADA])
            .await;
    assert_eq!(limited.body["total"], 5);
    // The first two memberships are `m0`, which is left out, and `m1`.
    let ids: Vec<&str> = listed(&limited.body).iter().map(|m| m.0).collect();
    assert_eq!(ids, ["m1"]);

    let roles = query(r#"{"method":"contains","attribute":"roles","values":["owner"]}"#);
    let owners = get(&platform, &format!("/v1/teams/team1/memberships?{roles}"), &[ADA]).await;
    assert_eq!(owners.status, 200, "{}", owners.body);
    assert_eq!((&owners.body["total"], &owners.body["memberships"][0]["$id"]), (&json!(1), &json!("m1")));

    let after = query(r#"{"method":"cursorAfter","values":["m2"]}"#);
    let paged = get(&platform, &format!("/v1/teams/team1/memberships?{after}"), &[ADA]).await;
    let ids: Vec<&str> = listed(&paged.body).iter().map(|m| m.0).collect();
    assert_eq!((ids, &paged.body["total"]), (vec!["m3", "m5"], &json!(5)));
    // `XList.php:99-103`: any membership of the project may be the cursor, even another team's.
    let other = query(r#"{"method":"cursorBefore","values":["m4"]}"#);
    let before = get(&platform, &format!("/v1/teams/team1/memberships?{other}"), &[ADA]).await;
    assert_eq!(before.status, 200, "{}", before.body);
    let gone = query(r#"{"method":"cursorAfter","values":["gone"]}"#);
    let answer = get(&platform, &format!("/v1/teams/team1/memberships?{gone}"), &[ADA]).await;
    assert_eq!(answer.refusal(), (400, "general_cursor_not_found"));
    assert_eq!(answer.body["message"], "Membership 'gone' for the 'cursor' value not found.");

    let untotalled = get(&platform, "/v1/teams/team1/memberships?total=false", &[ADA]).await;
    assert_eq!((&untotalled.body["total"], listed(&untotalled.body).len()), (&json!(0), 4));
    remove_databases("memberships-queries");
}

/// `Response\Filters\V17` and `V23`: an older client's membership has no
/// `mfa` before 1.5.0 and no `userPhone` before 1.9.2.
#[utopia_async::test]
async fn an_older_format_leaves_the_newer_fields_out() {
    let platform = serving("memberships-format", "{}").await;
    for (format, gone) in [("1.4.0", vec!["mfa", "userPhone"]), ("1.9.1", vec!["userPhone"]), ("1.9.2", vec![])] {
        let headers = [ADA, ("x-appwrite-response-format", format)];
        let one = get(&platform, "/v1/teams/team1/memberships/m2", &headers).await;
        let list = get(&platform, "/v1/teams/team1/memberships", &headers).await;
        for body in [&one.body, &list.body["memberships"][0]] {
            for field in ["mfa", "userPhone"] {
                assert_eq!(body.get(field).is_none(), gone.contains(&field), "{format} {field}: {body}");
            }
        }
    }
    remove_databases("memberships-format");
}

#[utopia_async::test]
async fn role_updates_require_an_owner_and_respect_the_member_privacy_policy() {
    let platform = serving("membership-update", HIDDEN).await;
    let path = "/v1/teams/team1/memberships/m2";
    let json = ("content-type", "application/json");
    let roles = r#"{"roles":["editor"]}"#;
    let denied = support::send_body(&platform, "PATCH", path, &[BOB, json], roles.into()).await;
    assert_eq!(denied.refusal(), (401, "user_unauthorized"));
    let invalid = support::send_body(&platform, "PATCH", path, &[ADA, json], r#"{"roles":["bad role"]}"#.into()).await;
    assert_eq!(invalid.status, 400);
    let unchanged = get(&platform, path, &[ADA]).await;
    assert_eq!(unchanged.body["roles"], json!(["member"]));
    let changed = support::send_body(&platform, "PATCH", path, &[ADA, json], roles.into()).await;
    assert_eq!(changed.status, 200);
    assert_eq!(changed.body["roles"], json!(["editor"]));
    assert_eq!(changed.body["userName"], "");
    assert_eq!(changed.body["userEmail"], "");
    assert_eq!(get(&platform, path, &[BOB]).await.body["roles"], json!(["editor"]));
    remove_databases("membership-update");
}

#[utopia_async::test]
async fn deleting_a_confirmed_member_decrements_the_total_only_once() {
    let platform = serving("membership-delete", "{}").await;
    let target = "/v1/teams/team1/memberships/m2";
    assert_eq!(support::send(&platform, "DELETE", target, &[ADA]).await.status, 204);
    let retry = support::send(&platform, "DELETE", target, &[ADA]).await;
    assert_eq!(retry.refusal(), (404, "team_invite_not_found"));
    assert_eq!(get(&platform, "/v1/teams/team1", &[ADA]).await.body["total"], 3);
    remove_databases("membership-delete");
}

#[utopia_async::test]
async fn accepting_an_old_invitation_cannot_increment_a_replacement_team() {
    use appwrite_core::database::{Project, documents::Attributes};
    use std::sync::atomic::{AtomicBool, Ordering};
    use utopia_database::{Database, Document, Value, database::Hook, event::Domain, hook::Lifecycle};

    // Replace the team after the action reads it, leaving the old invitation
    // in place as it would be before membership cleanup finishes.
    #[derive(Clone)]
    struct ReplaceTeam {
        db: Database,
        replaced: Arc<AtomicBool>,
    }

    #[async_trait::async_trait]
    impl Lifecycle for ReplaceTeam {
        async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
            if let Domain::DocumentRead { collection, document } = event
                && collection == "teams"
                && document.id() == "team1"
                && !self.replaced.swap(true, Ordering::SeqCst)
            {
                self.db.delete_document("teams", "team1").await?;
                let replacement = support::document("team1", &[], &[("total", Value::Int(0))]);
                self.db.create_document("teams", replacement).await?;
            }
            Ok(())
        }
    }

    impl Hooks for ReplaceTeam {
        fn project_handle(&self, _: &Project, db: &Database) -> appwrite_core::Result<()> {
            db.add_hook(Hook::lifecycle(Arc::new(self.clone())))?;
            Ok(())
        }
    }

    let pools = pools("invite-team-reuse").await;
    let (_, db) = seed(&pools, "{}").await;
    let mut pending = Document::default();
    pending.put("confirm", Value::Bool(false));
    pending.put("joined", Value::Null);
    pending.put("secret", Value::from(appwrite_core::auth::proofs::token_hash("proof").unwrap().as_str()));
    pending.put("$permissions", support::strings(&[r#"read("any")"#, r#"update("user:u2")"#]));
    let old = db.update_document("memberships", "m2", pending).await.unwrap();
    let hooks = Arc::new(ReplaceTeam { db: db.clone(), replaced: Arc::new(AtomicBool::new(false)) });
    let api =
        platform_with(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None, hooks.clone()).await;
    let headers = [BOB, ("content-type", "application/json")];
    let body = r#"{"userId":"u2","secret":"proof"}"#;
    let reply = support::send_body(&api, "PATCH", "/v1/teams/team1/memberships/m2/status", &headers, body.into()).await;
    assert!(hooks.replaced.load(Ordering::SeqCst));
    assert_eq!(reply.refusal(), (404, "team_not_found"));
    db.purge_cached_document("teams", "team1").await.unwrap();
    db.purge_cached_document("memberships", "m2").await.unwrap();
    let replacement = db.get_document("teams", "team1", Vec::new(), false).await.unwrap();
    assert!(!replacement.is_empty());
    assert_ne!(replacement.sequence_text(), old.string_or_empty("teamInternalId"));
    assert_eq!(replacement.get("total"), Some(&Value::Int(0)));
    let invite = db.get_document("memberships", "m2", Vec::new(), false).await.unwrap();
    assert_eq!(invite.boolean("confirm"), Some(false));
    assert!(invite.get("joined").is_none_or(|value| matches!(value, Value::Null)));
    remove_databases("invite-team-reuse");
}

#[utopia_async::test]
async fn accepting_a_pending_invite_checks_the_proof_and_counts_it_once() {
    use appwrite_core::database::{Project, documents::Attributes};
    use std::sync::atomic::{AtomicBool, Ordering};
    use utopia_database::{Database, Document, Value, database::Hook, event::Domain, hook::Lifecycle};

    // Fail the final write after confirmation and the count increment. Keep
    // rejecting it across transaction retries until the test releases it.
    #[derive(Clone, Default)]
    struct Verification {
        reject: Arc<AtomicBool>,
        rejected: Arc<AtomicBool>,
        notifications: support::VerifiedEmails,
    }

    #[async_trait::async_trait]
    impl Lifecycle for Verification {
        fn transactional(&self) -> bool {
            true
        }

        async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
            if let Domain::DocumentUpdated { collection, document } = event
                && collection == "users"
                && document.id() == "u5"
                && document.boolean("emailVerification") == Some(true)
                && self.reject.load(Ordering::SeqCst)
            {
                self.rejected.store(true, Ordering::SeqCst);
                return Err(utopia_database::Error::database("verification update rejected"));
            }
            Ok(())
        }
    }

    impl Hooks for Verification {
        fn project_handle(&self, _: &Project, db: &Database) -> appwrite_core::Result<()> {
            db.add_hook(Hook::lifecycle(Arc::new(self.clone())))?;
            Ok(())
        }

        fn listeners(&self) -> Vec<Box<dyn appwrite_core::bus::Listener>> {
            self.notifications.listeners()
        }
    }

    let pools = pools("invite-accept").await;
    let (_, db) = seed(&pools, "{}").await;
    // One of the four seeded members has an outstanding invitation.
    let mut team = Document::default();
    team.put("total", Value::Int(3));
    db.update_document("teams", "team1", team).await.unwrap();
    let mut pending = Document::default();
    pending.put("confirm", Value::Bool(false));
    pending.put("joined", Value::Null);
    pending.put("secret", Value::from(appwrite_core::auth::proofs::token_hash("proof").unwrap().as_str()));
    pending.put("$permissions", support::strings(&[r#"read("any")"#, r#"update("user:u5")"#]));
    db.update_document("memberships", "m5", pending).await.unwrap();
    let verification = Arc::new(Verification::default());
    let notifications = verification.notifications.clone();
    let api =
        platform_with(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None, verification.clone())
            .await;
    let target = "/v1/teams/team1/memberships/m5/status";
    let headers = [EVE, ("content-type", "application/json")];
    let wrong = r#"{"userId":"u5","secret":"invalid"}"#;
    let refused = support::send_body(&api, "PATCH", target, &headers, wrong.into()).await;
    assert_eq!(refused.refusal(), (401, "team_invalid_secret"));
    assert_eq!(notifications.count(), 0);
    let body = r#"{"userId":"u5","secret":"proof"}"#;
    let mismatch = r#"{"userId":"u4","secret":"proof"}"#;
    for (request, email) in [(&headers[..], "eve@example.com"), (&headers[1..], "")] {
        let reply = support::send_body(&api, "PATCH", target, request, mismatch.into()).await;
        assert_eq!(reply.refusal(), (401, "team_invite_mismatch"));
        assert_eq!(reply.body["message"], format!("Invite does not belong to current user ({email})"));
    }
    verification.reject.store(true, Ordering::SeqCst);
    let failed = support::send_body(&api, "PATCH", target, &headers, body.into()).await;
    assert!(verification.rejected.load(Ordering::SeqCst));
    assert_eq!(failed.status, 500);
    assert_eq!(notifications.count(), 0);
    // The fixture handle has its own cache, independent of the request.
    db.purge_cached_document("memberships", "m5").await.unwrap();
    db.purge_cached_document("users", "u5").await.unwrap();
    let membership = db.get_document("memberships", "m5", Vec::new(), false).await.unwrap();
    assert_eq!(membership.boolean("confirm"), Some(false));
    assert!(membership.get("joined").is_none_or(|value| matches!(value, Value::Null)));
    let user = db.get_document("users", "u5", Vec::new(), false).await.unwrap();
    assert!(!user.is_empty());
    assert_ne!(user.boolean("emailVerification"), Some(true));
    assert_eq!(get(&api, "/v1/teams/team1", &[ADA]).await.body["total"], 3);

    verification.reject.store(false, Ordering::SeqCst);
    let accepted = support::send_body(&api, "PATCH", target, &headers, body.into()).await;
    assert_eq!(accepted.status, 200);
    assert_eq!(accepted.body["confirm"], true);
    assert_eq!(notifications.count(), 1);
    let retry = support::send_body(&api, "PATCH", target, &headers, body.into()).await;
    assert_eq!(retry.refusal(), (409, "membership_already_confirmed"));
    assert_eq!(get(&api, "/v1/teams/team1", &[ADA]).await.body["total"], 4);
    assert_eq!(notifications.count(), 1);
    remove_databases("invite-accept");
}

#[utopia_async::test]
async fn server_membership_creation_confirms_immediately_and_rejects_retries() {
    let platform = serving("membership-create", "{}").await;
    let writer = key(&["teams.write", "teams.read"]);
    let headers = [("x-appwrite-key", writer.as_str()), ("content-type", "application/json")];
    let path = "/v1/teams/team1/memberships";
    let body = r#"{"membershipId":"added","userId":"u4","roles":["guest"]}"#;
    let created = support::send_body(&platform, "POST", path, &headers, body.into()).await;
    assert_eq!(created.status, 201);
    assert_eq!(created.body["$id"], "added");
    assert_eq!(created.body["confirm"], true);
    assert_eq!(created.body["roles"], json!(["guest"]));
    let retry = support::send_body(&platform, "POST", path, &headers, body.into()).await;
    assert_eq!(retry.refusal(), (409, "membership_already_confirmed"));
    assert_eq!(get(&platform, "/v1/teams/team1", &headers).await.body["total"], 5);
    remove_databases("membership-create");
}

#[utopia_async::test]
async fn server_confirmation_keeps_the_pending_invitation_id_and_roles_on_retry() {
    use utopia_database::{Document, Value};

    let pools = pools("invite-confirm").await;
    let (_, db) = seed(&pools, "{}").await;
    // One of the four seeded members has an outstanding invitation.
    let mut team = Document::default();
    team.put("total", Value::Int(3));
    db.update_document("teams", "team1", team).await.unwrap();
    let mut pending = Document::default();
    pending.put("confirm", Value::Bool(false));
    pending.put("joined", Value::Null);
    db.update_document("memberships", "m2", pending).await.unwrap();
    let api = platform(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None).await;
    let writer = key(&["teams.write", "teams.read"]);
    let headers = [("x-appwrite-key", writer.as_str()), ("content-type", "application/json")];
    let path = "/v1/teams/team1/memberships";
    let body = r#"{"membershipId":"replacement","userId":"u2","roles":["editor"]}"#;

    let confirmed = support::send_body(&api, "POST", path, &headers, body.into()).await;
    assert_eq!(confirmed.status, 201);
    assert_eq!(confirmed.body["$id"], "m2");
    assert_eq!(confirmed.body["roles"], json!(["member"]));
    assert_eq!(confirmed.body["confirm"], true);

    let retry = support::send_body(&api, "POST", path, &headers, body.into()).await;
    assert_eq!(retry.refusal(), (409, "membership_already_confirmed"));
    let stored = get(&api, "/v1/teams/team1/memberships/m2", &headers).await;
    assert_eq!(stored.status, 200);
    assert_eq!(stored.body["roles"], json!(["member"]));
    assert_eq!(stored.body["joined"], confirmed.body["joined"]);
    assert_eq!(get(&api, "/v1/teams/team1/memberships/replacement", &headers).await.status, 404);
    assert_eq!(get(&api, "/v1/teams/team1", &headers).await.body["total"], 4);
    remove_databases("invite-confirm");
}

#[utopia_async::test]
async fn disabled_invitations_refuse_the_request_before_creating_a_member() {
    let platform = serving("invites-off", r#"{"invites":false}"#).await;
    let target = "/v1/teams/team1/memberships";
    let headers = [ADA, ("content-type", "application/json")];
    let payload = r#"{"userId":"u4","roles":["guest"],"url":"https://localhost/accept"}"#;
    let result = support::send_body(&platform, "POST", target, &headers, payload.into()).await;
    assert_eq!(result.refusal(), (501, "user_auth_method_unsupported"));
    assert_eq!(get(&platform, "/v1/teams/team1", &[ADA]).await.body["total"], 4);
    remove_databases("invites-off");
}

/// `Realtime::hiddenMembershipFields()`: every member of a team receives its membership events, so
/// they leave out what the policy hides, whatever the team's id looks like.
#[utopia_async::test]
async fn a_membership_event_reaches_its_own_team_without_the_hidden_fields() {
    let pools = pools("membership-event").await;
    seed(&pools, HIDDEN).await;
    let arguments = Arguments::default();
    let redis = recording_redis(Commands::default(), arguments.clone());
    let api = platform(&pools, Arc::new(Memory::new()), redis, None).await;
    let writer = key(&["teams.write", "teams.read"]);
    let headers = [("x-appwrite-key", writer.as_str()), ("content-type", "application/json")];
    for (index, team) in ["acme", "acme.eu", "acme.membershipId"].into_iter().enumerate() {
        let body = json!({"teamId": team, "name": "Acme"}).to_string();
        assert_eq!(support::send_body(&api, "POST", "/v1/teams", &headers, body.into()).await.status, 201);
        support::settle().await;
        arguments.lock().unwrap().clear();

        let id = format!("m.{index}");
        let body = json!({"membershipId": id, "userId": "u2", "roles": ["editor"]}).to_string();
        let path = format!("/v1/teams/{team}/memberships");
        let created = support::send_body(&api, "POST", &path, &headers, body.into()).await;
        assert_eq!(created.status, 201);
        // The key that writes sees the member's fields.
        assert_ne!(created.body["userName"], "");
        assert_ne!(created.body["userEmail"], "");
        support::settle().await;

        let sent = messages(&arguments, "PUBLISH", "realtime");
        assert_eq!(sent.len(), 1, "{team}: {sent:?}");
        assert_eq!(sent[0]["roles"], json!([format!("team:{team}")]));
        assert_eq!(
            sent[0]["data"]["channels"],
            json!([
                "memberships",
                format!("memberships.{id}"),
                "memberships.create",
                format!("memberships.{id}.create")
            ])
        );
        let payload = &sent[0]["data"]["payload"];
        assert_eq!(payload["$id"], json!(id));
        for field in ["userName", "userEmail", "userPhone", "mfa", "userId", "userAccessedAt"] {
            assert!(payload.get(field).is_none(), "{team}: {field}");
        }
    }
    remove_databases("membership-event");
}

/// `Memberships/Status/Update.php`: an API key accepts for the user invited, whom the event names.
#[utopia_async::test]
async fn the_event_of_an_invitation_a_key_accepts_names_the_invited_user() {
    use utopia_database::{Attribute, Collection, Document, Value};

    let pools = pools("invite-event").await;
    let (_, db) = seed(&pools, "{}").await;
    let events = vec![Attribute::string("events", 256).array(true)];
    let functions = Collection::create("functions", "functions", events, vec![], None, true, Default::default());
    db.create_collection(functions.unwrap()).await.unwrap();
    let subscribed = support::strings(&["teams.*.memberships.*.update.status"]);
    db.create_document("functions", support::document("f1", &[], &[("events", subscribed)])).await.unwrap();
    let mut verified = Document::default();
    verified.put("emailVerification", Value::Bool(true));
    db.update_document("users", "u4", verified).await.unwrap();
    let mut pending = Document::default();
    pending.put("confirm", Value::Bool(false));
    pending.put("secret", Value::from(appwrite_core::auth::proofs::token_hash("proof").unwrap().as_str()));
    db.update_document("memberships", "m4", pending).await.unwrap();

    let arguments = Arguments::default();
    let redis = recording_redis(Commands::default(), arguments.clone());
    let api = platform(&pools, Arc::new(Memory::new()), redis, None).await;
    let writer = key(&["teams.write", "teams.read"]);
    let headers = [("x-appwrite-key", writer.as_str()), ("content-type", "application/json")];
    let body = r#"{"userId":"u4","secret":"proof"}"#;
    let target = "/v1/teams/team2/memberships/m4/status";
    let accepted = support::send_body(&api, "PATCH", target, &headers, body.into()).await;
    assert_eq!(accepted.status, 200, "{}", accepted.body);
    support::settle().await;

    let jobs = messages(&arguments, "LPUSH", "utopia-queue.queue.v1-functions");
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    assert_eq!(jobs[0]["payload"]["user"]["$id"], "u4");
    assert_eq!(jobs[0]["payload"]["user"]["email"], "dee@example.com");
    remove_databases("invite-event");
}
