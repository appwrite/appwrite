//! The account's address and password changes, its verifications and its password recovery:
//! what each answers, what it stores and spends, and the mails and SMS it leaves on Redis.

mod support;

use appwrite_core::config::Config;
use appwrite_core::database::documents::Attributes;
use serde_json::json;
use support::{Answer, Stack, get, key, refused, remove_databases, stack_configured};

const PASSWORD: &str = "correct horse battery";

/// SMTP and an SMS provider.
fn senders(config: &mut Config) {
    config.smtp_host = "maildev".to_owned();
    config.sms_provider = "sms://user:secret@mock".to_owned();
}

fn session_cookie(answer: &Answer) -> String {
    let cookies = answer.headers.get("set-cookie").map(String::as_str).unwrap_or_default();
    let start = cookies.find("a_session_p1=").unwrap_or_else(|| panic!("no session cookie in {cookies}"));
    cookies[start..].split(';').next().unwrap_or_default().to_owned()
}

/// A new account with a password, signed in: its session cookie.
async fn signed_up(stack: &Stack, id: &str, email: &str) -> String {
    let body = json!({"userId": id, "email": email, "password": PASSWORD, "name": "Neo"});
    let answer = stack.send("POST", "/v1/account", &[], body).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    let answer =
        stack.send("POST", "/v1/account/sessions/email", &[], json!({"email": email, "password": PASSWORD})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    session_cookie(&answer)
}

/// A new anonymous account, signed in: its ID and session cookie.
async fn anonymous(stack: &Stack) -> (String, String) {
    let answer = stack.send("POST", "/v1/account/sessions/anonymous", &[], json!({})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    (answer.body["userId"].as_str().unwrap().to_owned(), session_cookie(&answer))
}

/// Drops what earlier steps left on Redis.
async fn drain(stack: &Stack) {
    stack.queued("v1-mails").await;
    stack.queued("v1-messaging").await;
    stack.audits().await;
    stack.events().await;
}

#[utopia_async::test]
async fn a_password_changes_with_the_current_one() {
    let stack = stack_configured("password_change", "{}", senders).await;
    let cookie = signed_up(&stack, "neo", "neo@example.com").await;
    // A second session, which the change ends.
    let other = stack
        .send("POST", "/v1/account/sessions/email", &[], json!({"email": "neo@example.com", "password": PASSWORD}))
        .await;
    let other = session_cookie(&other);
    // A pending recovery, which the change voids.
    assert_eq!(
        stack.send("POST", "/v1/account/recovery/otp", &[], json!({"email": "neo@example.com"})).await.status,
        201
    );
    drain(&stack).await;
    let me = [("cookie", cookie.as_str())];

    let wrong = json!({"password": "battery staple horse", "oldPassword": "wrong horse battery"});
    assert_eq!(
        refused(&stack.send("PATCH", "/v1/account/password", &me, wrong).await),
        (401, "user_invalid_credentials")
    );
    let weak = json!({"password": "short", "oldPassword": PASSWORD});
    assert_eq!(
        refused(&stack.send("PATCH", "/v1/account/password", &me, weak).await),
        (400, "general_argument_invalid")
    );

    let body = json!({"password": "battery staple horse", "oldPassword": PASSWORD});
    let answer = stack.send("PATCH", "/v1/account/password", &me, body).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.body["$id"], "neo");
    assert_eq!(get(&stack.platform, "/v1/account", &me).await.status, 200, "the current session ends");
    assert_eq!(get(&stack.platform, "/v1/account", &[("cookie", other.as_str())]).await.status, 401);
    let recovery = stack.db.find_one("tokens", vec![utopia_database::Query::equal("userId", ["neo"])]).await.unwrap();
    assert!(recovery.is_empty(), "a recovery token outlives the new password");
    let events: Vec<String> = stack.events().await.into_iter().map(|(name, _)| name).collect();
    assert_eq!(events, ["users.neo.update.password"]);
    assert_eq!(stack.audits().await, [("user.update".to_owned(), "user/neo".to_owned(), "neo".to_owned())]);

    let old = json!({"email": "neo@example.com", "password": PASSWORD});
    assert_eq!(
        refused(&stack.send("POST", "/v1/account/sessions/email", &[], old).await),
        (401, "user_invalid_credentials")
    );
    let new = json!({"email": "neo@example.com", "password": "battery staple horse"});
    assert_eq!(stack.send("POST", "/v1/account/sessions/email", &[], new).await.status, 201);
    remove_databases("password_change");

    // A project that keeps a password history refuses one used before.
    let history = stack_configured("password_history", r#"{"passwordHistory": 5}"#, senders).await;
    let cookie = signed_up(&history, "neo", "neo@example.com").await;
    let again = json!({"password": PASSWORD, "oldPassword": PASSWORD});
    let answer = history.send("PATCH", "/v1/account/password", &[("cookie", cookie.as_str())], again).await;
    assert_eq!(refused(&answer), (400, "password_recently_used"));
    remove_databases("password_history");
}

/// Marks `id`'s password as one to reset, as `DELETE /v1/users/:userId/password` does.
async fn force_reset(stack: &Stack, id: &str) {
    let mut updates = utopia_database::Document::default();
    updates.put("reset", utopia_database::Value::Bool(true));
    stack.db.update_document("users", id, updates).await.unwrap();
    stack.db.purge_cached_document("users", id).await.unwrap();
}

#[utopia_async::test]
async fn a_forced_reset_refuses_the_password_until_a_new_one_is_set() {
    let stack = stack_configured("forced_reset", "{}", senders).await;
    let cookie = signed_up(&stack, "neo", "neo@example.com").await;
    signed_up(&stack, "trin", "trin@example.com").await;
    let me = [("cookie", cookie.as_str())];
    let sign_in = async |email: &str, password: &str| {
        let body = json!({"email": email, "password": password});
        stack.send("POST", "/v1/account/sessions/email", &[], body).await
    };
    force_reset(&stack, "neo").await;

    let answer = sign_in("neo@example.com", PASSWORD).await;
    assert_eq!(refused(&answer), (412, "user_password_reset_required"));
    assert!(!answer.headers.contains_key("set-cookie"));
    // A wrong password learns nothing of the reset, and nobody else is asked for one.
    assert_eq!(refused(&sign_in("neo@example.com", "wrong horse battery").await), (401, "user_invalid_credentials"));
    assert_eq!(sign_in("trin@example.com", PASSWORD).await.status, 201);

    // The session the user still has works, and sets a new password.
    assert_eq!(get(&stack.platform, "/v1/account", &me).await.status, 200);
    let body = json!({"password": "battery staple horse", "oldPassword": PASSWORD});
    let answer = stack.send("PATCH", "/v1/account/password", &me, body).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(sign_in("neo@example.com", "battery staple horse").await.status, 201);

    // Without one, recovery does.
    force_reset(&stack, "neo").await;
    drain(&stack).await;
    let answer = stack.send("POST", "/v1/account/recovery/otp", &[], json!({"email": "neo@example.com"})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    let mails = stack.queued("v1-mails").await;
    let code = mails[0]["variables"]["otp"].as_str().unwrap();
    let body = json!({"userId": answer.body["userId"], "secret": code, "password": "horse battery staple"});
    let answer = stack.send("PUT", "/v1/account/recovery/otp", &[], body).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(sign_in("neo@example.com", "horse battery staple").await.status, 201);
    remove_databases("forced_reset");
}

#[utopia_async::test]
async fn an_address_changes_with_the_password() {
    let stack = stack_configured("address_change", "{}", senders).await;
    let cookie = signed_up(&stack, "neo", "neo@example.com").await;
    drain(&stack).await;
    let me = [("cookie", cookie.as_str())];

    let wrong = json!({"email": "new@example.com", "password": "wrong horse battery"});
    assert_eq!(refused(&stack.send("PATCH", "/v1/account/email", &me, wrong).await), (401, "user_invalid_credentials"));
    // Another account's address has its target.
    signed_up(&stack, "trin", "trin@example.com").await;
    drain(&stack).await;
    let taken = json!({"email": "TRIN@example.com", "password": PASSWORD});
    let answer = stack.send("PATCH", "/v1/account/email", &me, taken).await;
    assert_eq!(refused(&answer), (409, "user_target_already_exists"), "{}", answer.body);

    let answer =
        stack.send("PATCH", "/v1/account/email", &me, json!({"email": "New@Example.com", "password": PASSWORD})).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!((&answer.body["email"], &answer.body["emailVerification"]), (&json!("new@example.com"), &json!(false)));
    // The account's target follows the address.
    assert_eq!(answer.body["targets"][0]["identifier"], "new@example.com", "{}", answer.body);
    let stored = stack.document("users", "neo").await;
    assert_eq!(stored.string("emailCanonical").as_deref(), Some("new@example.com"));
    let events: Vec<String> = stack.events().await.into_iter().map(|(name, _)| name).collect();
    assert_eq!(events, ["users.neo.update.email"]);

    let answer =
        stack.send("PATCH", "/v1/account/phone", &me, json!({"phone": "+14155552671", "password": PASSWORD})).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!((&answer.body["phone"], &answer.body["phoneVerification"]), (&json!("+14155552671"), &json!(false)));
    remove_databases("address_change");
}

#[utopia_async::test]
async fn an_anonymous_account_sets_its_first_password_with_an_address() {
    let stack = stack_configured("first_password", "{}", senders).await;
    let (id, cookie) = anonymous(&stack).await;
    let me = [("cookie", cookie.as_str())];
    // The first password meets the policies of a sign-up.
    let weak = json!({"email": "anon@example.com", "password": "short"});
    let answer = stack.send("PATCH", "/v1/account/email", &me, weak).await;
    assert_eq!(refused(&answer), (400, "general_argument_invalid"), "{}", answer.body);
    assert!(answer.body["message"].as_str().unwrap().starts_with("Invalid `password` param: "), "{}", answer.body);

    let answer =
        stack.send("PATCH", "/v1/account/email", &me, json!({"email": "anon@example.com", "password": PASSWORD})).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let stored = stack.document("users", &id).await;
    assert!(stored.string_or_empty("password").starts_with("$argon2id$"), "{stored:?}");
    assert!(stored.datetime("passwordUpdate").is_some());
    let signed_in = json!({"email": "anon@example.com", "password": PASSWORD});
    assert_eq!(stack.send("POST", "/v1/account/sessions/email", &[], signed_in).await.status, 201);
    remove_databases("first_password");
}

#[utopia_async::test]
async fn an_email_verification_link_proves_the_address() {
    let stack = stack_configured("verify_link", "{}", senders).await;
    let cookie = signed_up(&stack, "neo", "neo@example.com").await;
    drain(&stack).await;
    let me = [("cookie", cookie.as_str())];

    let body = json!({"url": "http://localhost/verify?from=mail"});
    let answer = stack.send("POST", "/v1/account/verifications/email", &me, body).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert_eq!((&answer.body["userId"], &answer.body["secret"]), (&json!("neo"), &json!("")));
    let mails = stack.queued("v1-mails").await;
    assert_eq!(mails.len(), 1, "{mails:?}");
    assert_eq!((&mails[0]["template"], &mails[0]["recipient"]), (&json!("verification"), &json!("neo@example.com")));
    assert_eq!((&mails[0]["name"], &mails[0]["variables"]["user"]), (&json!("Neo"), &json!("Neo")));
    let redirect = mails[0]["variables"]["redirect"].as_str().unwrap().to_owned();
    assert!(redirect.starts_with("http://localhost/verify?from=mail&userId=neo&secret="), "{redirect}");
    let secret = redirect.split("secret=").nth(1).unwrap().split('&').next().unwrap().to_owned();
    assert_eq!(secret.len(), 256);
    let events = stack.events().await;
    let token_id = answer.body["$id"].as_str().unwrap();
    assert_eq!(events[0].0, format!("users.neo.verification.{token_id}.create"));
    assert_eq!(stack.audits().await, [("verification.create".to_owned(), "user/neo".to_owned(), "neo".to_owned())]);

    // FAILURE: a wrong secret, an unknown account, a redirect off the project's hosts.
    let wrong = json!({"userId": "neo", "secret": "nope"});
    assert_eq!(
        refused(&stack.send("PUT", "/v1/account/verifications/email", &[], wrong).await),
        (401, "user_invalid_token")
    );
    let unknown = json!({"userId": "nobody", "secret": secret});
    assert_eq!(
        refused(&stack.send("PUT", "/v1/account/verifications/email", &[], unknown).await),
        (401, "user_invalid_token")
    );
    let away = json!({"url": "https://evil.example/verify"});
    assert_eq!(
        refused(&stack.send("POST", "/v1/account/verifications/email", &me, away).await),
        (400, "general_argument_invalid")
    );

    stack.dispatched.take();
    let redeem = json!({"userId": "neo", "secret": secret});
    let answer = stack.send("PUT", "/v1/account/verifications/email", &[], redeem.clone()).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(stack.dispatched.verified(), ["neo"]);
    assert_eq!(answer.body["$id"], json!(token_id));
    assert_eq!(stack.document("users", "neo").await.boolean("emailVerification"), Some(true));
    assert!(stack.document("tokens", token_id).await.is_empty(), "the token outlives its use");
    assert_eq!(
        refused(&stack.send("PUT", "/v1/account/verifications/email", &[], redeem).await),
        (401, "user_invalid_token")
    );
    // A verified address needs no other proof.
    let again =
        stack.send("POST", "/v1/account/verifications/email", &me, json!({"url": "http://localhost/verify"})).await;
    assert_eq!(refused(&again), (409, "user_email_already_verified"));
    remove_databases("verify_link");
}

#[utopia_async::test]
async fn an_email_verification_code_proves_the_address() {
    let stack = stack_configured("verify_code", "{}", senders).await;
    let cookie = signed_up(&stack, "neo", "neo@example.com").await;
    drain(&stack).await;
    let me = [("cookie", cookie.as_str())];
    let answer = stack.send("POST", "/v1/account/verifications/email/otp", &me, json!({"phrase": true})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert!(!answer.body["phrase"].as_str().unwrap().is_empty(), "{}", answer.body);
    let mails = stack.queued("v1-mails").await;
    assert_eq!(mails[0]["template"], "otp-verification");
    assert_eq!(mails[0]["variables"]["phrase"], answer.body["phrase"]);
    let code = mails[0]["variables"]["otp"].as_str().unwrap().to_owned();
    let redeem = json!({"userId": "neo", "secret": code});
    let answer = stack.send("PUT", "/v1/account/verifications/email/otp", &[], redeem).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(stack.dispatched.verified(), ["neo"]);
    assert_eq!(stack.document("users", "neo").await.boolean("emailVerification"), Some(true));
    remove_databases("verify_code");
}

#[utopia_async::test]
async fn a_phone_verification_code_proves_the_number() {
    let auths = r#"{"mockNumbers": [{"phone": "+15550001111", "otp": "654321"}]}"#;
    let stack = stack_configured("verify_phone", auths, senders).await;
    let cookie = signed_up(&stack, "neo", "neo@example.com").await;
    let me = [("cookie", cookie.as_str())];
    assert_eq!(
        refused(&stack.send("POST", "/v1/account/verifications/phone", &me, json!({})).await),
        (400, "user_phone_not_found")
    );
    let number = json!({"phone": "+15550001111", "password": PASSWORD});
    let answer = stack.send("PATCH", "/v1/account/phone", &me, number).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    drain(&stack).await;

    // A mock number gets its own code, and no SMS.
    let answer = stack.send("POST", "/v1/account/verifications/phone", &me, json!({})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert!(stack.queued("v1-messaging").await.is_empty());
    let wrong = json!({"userId": "neo", "secret": "000000"});
    assert_eq!(
        refused(&stack.send("PUT", "/v1/account/verifications/phone", &[], wrong).await),
        (401, "user_invalid_token")
    );
    let answer =
        stack.send("PUT", "/v1/account/verifications/phone", &[], json!({"userId": "neo", "secret": "654321"})).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(stack.document("users", "neo").await.boolean("phoneVerification"), Some(true));

    // Any other number gets an SMS.
    let number = json!({"phone": "+14155552671", "password": PASSWORD});
    assert_eq!(stack.send("PATCH", "/v1/account/phone", &me, number).await.status, 200);
    assert_eq!(stack.send("POST", "/v1/account/verifications/phone", &me, json!({})).await.status, 201);
    let sent = stack.queued("v1-messaging").await;
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0]["recipients"], json!(["+14155552671"]));
    remove_databases("verify_phone");
}

#[utopia_async::test]
async fn a_recovery_link_resets_the_password() {
    let stack = stack_configured("recovery_link", "{}", senders).await;
    signed_up(&stack, "neo", "neo@example.com").await;
    drain(&stack).await;

    let body = json!({"email": "NEO@example.com", "url": "http://localhost/reset"});
    let answer = stack.send("POST", "/v1/account/recovery", &[], body).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    let token_id = answer.body["$id"].as_str().unwrap().to_owned();
    // Only an API key learns the account.
    assert_eq!((&answer.body["userId"], &answer.body["secret"]), (&json!(token_id), &json!("")));
    let mails = stack.queued("v1-mails").await;
    assert_eq!((&mails[0]["template"], &mails[0]["recipient"]), (&json!("recovery"), &json!("neo@example.com")));
    let redirect = mails[0]["variables"]["redirect"].as_str().unwrap().to_owned();
    let secret = redirect.split("secret=").nth(1).unwrap().split('&').next().unwrap().to_owned();
    assert_eq!(stack.audits().await, [("recovery.create".to_owned(), "user/neo".to_owned(), String::new())]);
    stack.events().await;

    // An unknown address answers alike, and nothing is sent or kept.
    let answer = stack
        .send(
            "POST",
            "/v1/account/recovery",
            &[],
            json!({"email": "nobody@example.com", "url": "http://localhost/reset"}),
        )
        .await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert!(stack.queued("v1-mails").await.is_empty());
    assert!(stack.document("tokens", answer.body["$id"].as_str().unwrap()).await.is_empty());

    let weak = json!({"userId": "neo", "secret": secret, "password": "short"});
    assert_eq!(refused(&stack.send("PUT", "/v1/account/recovery", &[], weak).await), (400, "general_argument_invalid"));
    let reset = json!({"userId": "neo", "secret": secret, "password": "battery staple horse"});
    let answer = stack.send("PUT", "/v1/account/recovery", &[], reset.clone()).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.body["$id"], json!(token_id));
    assert_eq!(stack.dispatched.verified(), ["neo"]);
    assert_eq!(refused(&stack.send("PUT", "/v1/account/recovery", &[], reset).await), (401, "user_invalid_token"));
    let new = json!({"email": "neo@example.com", "password": "battery staple horse"});
    assert_eq!(stack.send("POST", "/v1/account/sessions/email", &[], new).await.status, 201);
    // Recovery proved the address the sign-up left unverified, and claimed the account.
    assert_eq!(stack.document("users", "neo").await.boolean("emailVerification"), Some(true));
    let events: Vec<String> = stack.events().await.into_iter().map(|(name, _)| name).collect();
    assert!(events.contains(&format!("users.neo.recovery.{token_id}.update")), "{events:?}");

    // An API key that can mint tokens learns the account and the secret.
    let minting = key(&["sessions.write", "users.write"]);
    let headers = [("x-appwrite-key", minting.as_str())];
    let body = json!({"email": "neo@example.com", "url": "http://localhost/reset"});
    let answer = stack.send("POST", "/v1/account/recovery", &headers, body).await;
    assert_eq!(answer.body["userId"], "neo", "{}", answer.body);
    assert_eq!(answer.body["secret"].as_str().map(str::len), Some(256));
    remove_databases("recovery_link");
}

#[utopia_async::test]
async fn a_recovery_code_resets_the_password() {
    let stack = stack_configured("recovery_code", "{}", senders).await;
    signed_up(&stack, "neo", "neo@example.com").await;
    drain(&stack).await;
    let answer = stack.send("POST", "/v1/account/recovery/otp", &[], json!({"email": "neo@example.com"})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    let token_id = answer.body["$id"].as_str().unwrap().to_owned();
    let mails = stack.queued("v1-mails").await;
    assert_eq!(mails[0]["template"], "otp-recovery");
    let code = mails[0]["variables"]["otp"].as_str().unwrap().to_owned();

    // An older SDK's userId is renamed to tokenId by the request filter.
    let reset = json!({"userId": token_id, "secret": code, "password": "battery staple horse"});
    let legacy = [("x-appwrite-response-format", "2.7.2")];
    let answer = stack.send("PUT", "/v1/account/recovery/otp", &legacy, reset).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let new = json!({"email": "neo@example.com", "password": "battery staple horse"});
    assert_eq!(stack.send("POST", "/v1/account/sessions/email", &[], new).await.status, 201);

    // A REST call without a response format may still send userId.
    drain(&stack).await;
    let answer = stack.send("POST", "/v1/account/recovery/otp", &[], json!({"email": "neo@example.com"})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    let token_id = answer.body["$id"].as_str().unwrap().to_owned();
    let code = stack.queued("v1-mails").await[0]["variables"]["otp"].as_str().unwrap().to_owned();
    let reset = json!({"userId": token_id, "secret": code, "password": "correct horse battery"});
    let answer = stack.send("PUT", "/v1/account/recovery/otp", &[], reset).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let new = json!({"email": "neo@example.com", "password": "correct horse battery"});
    assert_eq!(stack.send("POST", "/v1/account/sessions/email", &[], new).await.status, 201);
    remove_databases("recovery_code");
}
