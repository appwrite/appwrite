//! Failed sign-in, recovery and MFA attempts: each is audited as
//! `<audits.event>.failed`, naming the account when it is known and a keyed
//! hash of what was sent otherwise, never a password or the address itself.

mod support;

use serde_json::{Value as Json, json};
use support::{Stack, refused, remove_databases, stack_counted};

const SECRET: &str = "server-secret";
const PASSWORD: &str = "correct horse battery";
const WRONG: &str = "wrong horse battery";

async fn sign_up(stack: &Stack, id: &str, email: &str) {
    let body = json!({"userId": id, "email": email, "password": PASSWORD, "name": "Neo"});
    let answer = stack.send("POST", "/v1/account", &[], body).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
}

fn failed(audits: &[Json]) -> Vec<&Json> {
    audits.iter().filter(|audit| audit["event"].as_str().is_some_and(|event| event.ends_with(".failed"))).collect()
}

#[utopia_async::test]
async fn a_wrong_password_is_audited_once_without_secrets() {
    let stack = stack_counted("failed_password", "{}", |config| config.openssl_key_v1 = SECRET.to_owned()).await;
    sign_up(&stack, "neo", "neo@example.com").await;
    stack.audit_messages().await;

    let wrong = json!({"email": "Neo@Example.com", "password": WRONG});
    let answer = stack.send("POST", "/v1/account/sessions/email", &[("x-sdk-name", "Web")], wrong).await;
    assert_eq!(refused(&answer), (401, "user_invalid_credentials"));

    let audits = stack.audit_messages().await;
    assert_eq!(audits.len(), 1, "{audits:?}");
    let audit = &audits[0];
    assert_eq!(audit["event"], "session.create.failed");
    assert_eq!(audit["resource"], "user/neo");
    assert_eq!(audit["user"]["$id"], "neo");
    assert_eq!(audit["user"]["type"], "user");
    assert_eq!(audit["sdk"], "web");
    assert_eq!(audit["data"]["error"], "user_invalid_credentials");
    assert_eq!(audit["data"]["code"], 401);
    assert_eq!(audit["data"]["method"], "email-password");
    assert_eq!(audit["data"]["identifierType"], "email");
    assert_eq!(audit["data"]["identifier"].as_str().map(str::len), Some(64));
    let queued = audit.to_string().to_lowercase();
    for secret in [WRONG, PASSWORD, "neo@example.com"] {
        assert!(!queued.contains(secret), "{secret} in {queued}");
    }
    assert!(audit["user"].get("name").is_none() && audit["user"].get("email").is_none(), "{}", audit["user"]);
    remove_databases("failed_password");
}

#[utopia_async::test]
async fn an_unknown_account_is_named_by_a_hash_of_its_address() {
    let stack = stack_counted("failed_unknown", "{}", |config| config.openssl_key_v1 = SECRET.to_owned()).await;

    let unknown = json!({"email": "Nobody@Example.com", "password": WRONG});
    assert_eq!(
        refused(&stack.send("POST", "/v1/account/sessions/email", &[], unknown).await),
        (401, "user_invalid_credentials")
    );
    let again = json!({"email": "nobody@example.com", "password": PASSWORD});
    assert_eq!(
        refused(&stack.send("POST", "/v1/account/sessions/email", &[], again).await),
        (401, "user_invalid_credentials")
    );

    let audits = stack.audit_messages().await;
    let failed = failed(&audits);
    assert_eq!(failed.len(), 2, "{audits:?}");
    let identifier = failed[0]["data"]["identifier"].as_str().unwrap().to_owned();
    assert_eq!(identifier.len(), 64);
    // Both attempts on one address group under one hash, whatever its case.
    assert_eq!(failed[1]["data"]["identifier"], identifier.as_str());
    assert_eq!(failed[0]["resource"], format!("identifier/{identifier}"));
    assert_eq!(failed[0]["user"]["type"], "guest");
    assert!(failed[0]["user"].get("$id").is_none(), "{}", failed[0]["user"]);
    let queued = Json::Array(audits.clone()).to_string().to_lowercase();
    assert!(!queued.contains("nobody@example.com"), "{queued}");
    assert!(!queued.contains(WRONG) && !queued.contains(PASSWORD), "{queued}");
    remove_databases("failed_unknown");
}

#[utopia_async::test]
async fn a_success_and_other_routes_audit_no_failure() {
    let stack = stack_counted("failed_none", "{}", |config| config.openssl_key_v1 = SECRET.to_owned()).await;
    sign_up(&stack, "neo", "neo@example.com").await;
    let body = json!({"email": "neo@example.com", "password": PASSWORD});
    assert_eq!(stack.send("POST", "/v1/account/sessions/email", &[], body).await.status, 201);
    // A sign-up refused is not a sign-in, recovery or MFA attempt.
    let taken = json!({"userId": "neo", "email": "neo@example.com", "password": PASSWORD});
    assert_eq!(stack.send("POST", "/v1/account", &[], taken).await.status, 409);
    let audits = stack.audit_messages().await;
    assert!(failed(&audits).is_empty(), "{audits:?}");
    remove_databases("failed_none");
}

#[utopia_async::test]
async fn a_wrong_recovery_secret_names_the_account_and_an_unknown_one_a_hash() {
    let stack = stack_counted("failed_recovery", "{}", |config| config.openssl_key_v1 = SECRET.to_owned()).await;
    sign_up(&stack, "neo", "neo@example.com").await;
    stack.audit_messages().await;

    let wrong = json!({"userId": "neo", "secret": "not-the-secret", "password": "another horse battery"});
    assert_eq!(refused(&stack.send("PUT", "/v1/account/recovery", &[], wrong).await), (401, "user_invalid_token"));
    let unknown = json!({"userId": "nobody", "secret": "not-the-secret", "password": "another horse battery"});
    assert_eq!(refused(&stack.send("PUT", "/v1/account/recovery", &[], unknown).await), (401, "user_invalid_token"));

    let audits = stack.audit_messages().await;
    let failed = failed(&audits);
    assert_eq!(failed.len(), 2, "{audits:?}");
    assert_eq!(failed[0]["event"], "recovery.update.failed");
    assert_eq!(failed[0]["resource"], "user/neo");
    assert_eq!(failed[0]["user"]["$id"], "neo");
    assert_eq!(failed[0]["data"]["error"], "user_invalid_token");
    assert_eq!(failed[0]["data"]["identifierType"], "userId");
    let identifier = failed[1]["data"]["identifier"].as_str().unwrap();
    assert_eq!(failed[1]["event"], "recovery.update.failed");
    assert_eq!(failed[1]["resource"], format!("identifier/{identifier}"));
    assert_eq!(failed[1]["user"]["type"], "guest");
    let queued = Json::Array(audits.clone()).to_string();
    assert!(!queued.contains("not-the-secret") && !queued.contains("another horse battery"), "{queued}");
    remove_databases("failed_recovery");
}

#[utopia_async::test]
async fn a_wrong_token_secret_names_the_account_it_was_for() {
    let stack = stack_counted("failed_token", "{}", |config| config.openssl_key_v1 = SECRET.to_owned()).await;
    sign_up(&stack, "neo", "neo@example.com").await;
    stack.audit_messages().await;

    let wrong = json!({"tokenId": "neo", "secret": "not-the-secret"});
    assert_eq!(
        refused(&stack.send("POST", "/v1/account/sessions/token", &[], wrong).await),
        (401, "user_invalid_token")
    );

    let audits = stack.audit_messages().await;
    let failed = failed(&audits);
    assert_eq!(failed.len(), 1, "{audits:?}");
    assert_eq!(failed[0]["event"], "session.create.failed");
    assert_eq!(failed[0]["resource"], "user/neo");
    assert_eq!(failed[0]["user"]["$id"], "neo");
    assert_eq!(failed[0]["data"]["method"], "token");
    assert!(!Json::Array(audits.clone()).to_string().contains("not-the-secret"));
    remove_databases("failed_token");
}

#[utopia_async::test]
async fn a_wrong_secret_for_a_stored_token_names_its_owner() {
    let stack = stack_counted("failed_stored_token", "{}", |config| {
        config.openssl_key_v1 = SECRET.to_owned();
        config.smtp_host = "maildev".to_owned();
    })
    .await;
    sign_up(&stack, "neo", "neo@example.com").await;
    let token =
        stack.send("POST", "/v1/account/tokens/email", &[], json!({"userId": "neo", "email": "neo@example.com"})).await;
    assert_eq!(token.status, 201, "{}", token.body);
    let token_id = token.body["$id"].as_str().unwrap().to_owned();
    assert_ne!(token_id, "neo");
    stack.audit_messages().await;

    let wrong = json!({"tokenId": token_id, "secret": "000000"});
    assert_eq!(
        refused(&stack.send("POST", "/v1/account/sessions/token", &[], wrong).await),
        (401, "user_invalid_token")
    );

    let audits = stack.audit_messages().await;
    let failed = failed(&audits);
    assert_eq!(failed.len(), 1, "{audits:?}");
    assert_eq!(failed[0]["resource"], "user/neo");
    assert_eq!(failed[0]["user"]["$id"], "neo");
    remove_databases("failed_stored_token");
}
