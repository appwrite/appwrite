//! The sign-up and sign-in routes: the account, anonymous and email and
//! password sessions, the email, magic URL and phone tokens and the sessions
//! they are exchanged for. What each answers, the cookies it sets, the
//! documents it writes, the mails, SMS, audits and events it leaves on Redis.

mod support;

use appwrite_core::config::Config;
use appwrite_core::database::documents::Attributes;
use serde_json::json;
use support::{ADA, Answer, CY, DEVICE, Stack, get, key, refused, remove_databases, stack, stack_configured, user};
use utopia_database::Value;

/// SMTP and an SMS provider, so the token routes send.
fn senders(config: &mut Config) {
    config.smtp_host = "maildev".to_owned();
    config.sms_provider = "sms://user:secret@mock".to_owned();
}

/// The `name=value` of the session cookie `answer` set, for a `Cookie` header.
fn session_cookie(answer: &Answer) -> String {
    let cookies = answer.headers.get("set-cookie").map(String::as_str).unwrap_or_default();
    let start = cookies.find("a_session_p1=").unwrap_or_else(|| panic!("no session cookie in {cookies}"));
    cookies[start..].split(';').next().unwrap_or_default().to_owned()
}

/// A new account with a password, as `POST /v1/account` registers it.
async fn sign_up(stack: &Stack, id: &str, email: &str) {
    let body = json!({"userId": id, "email": email, "password": "correct horse battery", "name": "Neo"});
    let answer = stack.send("POST", "/v1/account", &[], body).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
}

#[utopia_async::test]
async fn an_account_is_registered() {
    let stack = stack("sign_up", "{}").await;
    let body = json!({"userId": "neo", "email": "Neo@Example.com", "password": "correct horse battery", "name": "Neo"});
    let answer = stack.send("POST", "/v1/account", &[], body).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert_eq!((&answer.body["$id"], &answer.body["email"]), (&json!("neo"), &json!("neo@example.com")));
    assert_eq!((&answer.body["name"], &answer.body["emailVerification"]), (&json!("Neo"), &json!(false)));
    assert!(answer.body.get("password").is_none(), "{}", answer.body);
    assert_eq!(answer.body["targets"][0]["identifier"], "neo@example.com", "{}", answer.body);
    // A sign-up creates no session.
    assert!(!answer.headers.contains_key("set-cookie"));

    let stored = stack.document("users", "neo").await;
    assert_eq!(stored.string("hash").as_deref(), Some("argon2"));
    assert!(stored.string_or_empty("password").starts_with("$argon2id$v=19$m=7168,t=5,p=1$"));
    assert!(stored.datetime("passwordUpdate").is_some());
    assert_eq!(stored.string("search").as_deref(), Some("neo neo@example.com Neo"));
    assert!(stack.purged_user("neo"), "the user's cached document stays");
    // The account is the audit's actor; the database listener's event announces it.
    assert_eq!(stack.audits().await, [("user.create".to_owned(), "user/neo".to_owned(), "neo".to_owned())]);
    let events = stack.events().await;
    assert_eq!(events.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["users.neo.create"]);

    // FAILURE: a taken ID, an identity's address, a weak password.
    let taken = json!({"userId": "neo", "email": "other@example.com", "password": "correct horse battery"});
    assert_eq!(refused(&stack.send("POST", "/v1/account", &[], taken).await), (409, "user_already_exists"));
    // An identity's address: PHP's lookup keeps the caller's permissions, so only a caller who
    // can read the identity (an API key here) is refused.
    let identity = json!({"userId": "unique()", "email": "octo@example.com", "password": "correct horse battery"});
    let minting = key(&["sessions.write"]);
    let headers = [("x-appwrite-key", minting.as_str())];
    assert_eq!(
        refused(&stack.send("POST", "/v1/account", &headers, identity.clone()).await),
        (400, "general_bad_request")
    );
    assert_eq!(stack.send("POST", "/v1/account", &[], identity).await.status, 201);
    let weak = json!({"userId": "unique()", "email": "weak@example.com", "password": "short"});
    assert_eq!(refused(&stack.send("POST", "/v1/account", &[], weak).await), (400, "general_argument_invalid"));
    remove_databases("sign_up");

    // The project's user limit.
    let full = stack_configured("sign_up_limit", r#"{"limit": 5}"#, |_| {}).await;
    let body = json!({"userId": "unique()", "email": "six@example.com", "password": "correct horse battery"});
    assert_eq!(refused(&full.send("POST", "/v1/account", &[], body).await), (400, "user_count_exceeded"));
    remove_databases("sign_up_limit");
}

#[utopia_async::test]
async fn an_anonymous_session_is_created() {
    let stack = stack("anonymous", "{}").await;
    let answer = stack.send("POST", "/v1/account/sessions/anonymous", &[], json!({})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    let user_id = answer.body["userId"].as_str().unwrap().to_owned();
    let session_id = answer.body["$id"].as_str().unwrap().to_owned();
    assert_eq!((&answer.body["provider"], &answer.body["factors"]), (&json!("anonymous"), &json!(["anonymous"])));
    assert_eq!((&answer.body["current"], &answer.body["secret"]), (&json!(true), &json!("")));
    let cookies = &answer.headers["set-cookie"];
    assert!(cookies.contains("a_session_p1_legacy=") && cookies.contains("SameSite=None"), "{cookies}");
    // No origin to verify: the client keeps the session in the fallback header.
    assert!(answer.headers["x-fallback-cookies"].starts_with(r#"{"a_session_p1":""#), "{:?}", answer.headers);

    let cookie = session_cookie(&answer);
    let account = get(&stack.platform, "/v1/account", &[("cookie", &cookie)]).await;
    assert_eq!((account.status, &account.body["$id"]), (200, &json!(user_id)), "{}", account.body);
    let session = stack.document("sessions", &session_id).await;
    assert_eq!(session.string("countryCode").as_deref(), Some("--"));
    assert_eq!(session.string("userAgent").as_deref(), Some("UNKNOWN"));

    let events: Vec<String> = stack.events().await.into_iter().map(|(name, _)| name).collect();
    assert_eq!(events, [format!("users.{user_id}.create"), format!("users.{user_id}.sessions.{session_id}.create")]);
    assert_eq!(stack.audits().await, [("session.create".to_owned(), format!("user/{user_id}"), user_id.clone())]);

    // FAILURE: a caller with a session, and the console.
    let signed_in = stack.send("POST", "/v1/account/sessions/anonymous", &[ADA], json!({})).await;
    assert_eq!(refused(&signed_in), (401, "user_session_already_exists"));
    let console = [("x-appwrite-project", "console")];
    let refused_console = stack.send("POST", "/v1/account/sessions/anonymous", &console, json!({})).await;
    assert_eq!(refused(&refused_console), (401, "user_anonymous_console_prohibited"));
    assert_eq!(refused_console.body["message"], "Failed to create anonymous user");
    remove_databases("anonymous");
}

#[utopia_async::test]
async fn a_session_joins_the_device_the_browser_holds() {
    let stack = stack("joins_device", "{}").await;
    let before = stack.document("devices", "d1").await;
    let answer = stack.send("POST", "/v1/account/sessions/anonymous", &[DEVICE], json!({})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    let device = stack.document("devices", "d1").await;
    assert_eq!(device.string("activeSessionId"), answer.body["$id"].as_str().map(str::to_owned));
    assert_ne!(device.string("secret"), before.string("secret"), "the device keeps the secret it had");
    let session = stack.document("sessions", answer.body["$id"].as_str().unwrap()).await;
    assert_eq!(session.string("deviceId").as_deref(), Some("d1"));
    // The device cookie is issued again, with its new secret.
    let cookies = &answer.headers["set-cookie"];
    assert!(cookies.contains("a_device_p1=") && cookies.contains("a_device_p1_legacy="), "{cookies}");
    assert!(!cookies.contains("a_device_p1=eyJpZCI6ImQxIiwic2VjcmV0Ijoic2VjcmV0In0="), "{cookies}");
    remove_databases("joins_device");
}

#[utopia_async::test]
async fn a_signed_in_caller_adds_an_anonymous_account_to_the_device() {
    let stack = stack("device_adds_anonymous", "{}").await;
    // The browser holds Cy's session and the device: the device lets another account join it.
    let both = format!("{}; {}", CY.1, DEVICE.1);
    let answer = stack.send("POST", "/v1/account/sessions/anonymous", &[("cookie", both.as_str())], json!({})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    let user_id = answer.body["userId"].as_str().unwrap().to_owned();
    assert_ne!(user_id, "u3");
    // The anonymous account starts empty: nothing of Cy's carries over.
    let stored = stack.document("users", &user_id).await;
    assert_eq!(stored.string("email"), None);
    assert_ne!(stored.boolean("impersonator"), Some(true));
    let device = stack.document("devices", "d1").await;
    assert_eq!(device.string("activeSessionId"), answer.body["$id"].as_str().map(str::to_owned));
    remove_databases("device_adds_anonymous");
}

#[utopia_async::test]
async fn a_password_signs_in() {
    let stack = stack("password", r#"{"sessionAlerts": true}"#).await;
    sign_up(&stack, "neo", "neo@example.com").await;
    stack.audits().await;
    stack.events().await;

    let body = json!({"email": "NEO@example.com", "password": "correct horse battery"});
    let answer = stack.send("POST", "/v1/account/sessions/email", &[], body.clone()).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert_eq!((&answer.body["userId"], &answer.body["provider"]), (&json!("neo"), &json!("email")));
    assert_eq!(
        (&answer.body["providerUid"], &answer.body["factors"]),
        (&json!("neo@example.com"), &json!(["password"]))
    );
    let session_id = answer.body["$id"].as_str().unwrap().to_owned();
    let account = get(&stack.platform, "/v1/account", &[("cookie", &session_cookie(&answer))]).await;
    assert_eq!(account.body["$id"], "neo");
    let events: Vec<String> = stack.events().await.into_iter().map(|(name, _)| name).collect();
    assert_eq!(events, [format!("users.neo.sessions.{session_id}.create")]);
    assert_eq!(stack.audits().await, [("session.create".to_owned(), "user/neo".to_owned(), "neo".to_owned())]);
    // The account's first session sends no alert; the next one does.
    assert!(stack.queued("v1-mails").await.is_empty());
    assert_eq!(stack.counted_emails().await, 0);
    let alias = stack.send("POST", "/v1/account/sessions", &[], body.clone()).await;
    assert_eq!(alias.status, 201, "{}", alias.body);
    let mails = stack.queued("v1-mails").await;
    assert_eq!(mails.len(), 1, "{mails:?}");
    assert_eq!((&mails[0]["template"], &mails[0]["recipient"]), (&json!("session-alert"), &json!("neo@example.com")));
    assert_eq!((&mails[0]["variables"]["user"], &mails[0]["variables"]["device"]), (&json!("Neo"), &json!("UNKNOWN")));
    assert!(mails[0]["bodyTemplate"].as_str().unwrap().ends_with("/app/config/locale/templates/email-base.tpl"));
    assert_eq!(mails[0]["smtp"], json!([]));
    assert_eq!(stack.counted_emails().await, 1);
    // Each sign-in is one event, and a password proves no address.
    assert_eq!(stack.dispatched.take(), [("SessionCreated", "neo".to_owned()), ("SessionCreated", "neo".to_owned())]);

    // FAILURE: a wrong password, an unknown address, a session longer than the project's.
    let wrong = json!({"email": "neo@example.com", "password": "wrong horse battery"});
    assert_eq!(
        refused(&stack.send("POST", "/v1/account/sessions/email", &[], wrong).await),
        (401, "user_invalid_credentials")
    );
    let unknown = json!({"email": "nobody@example.com", "password": "correct horse battery"});
    assert_eq!(
        refused(&stack.send("POST", "/v1/account/sessions/email", &[], unknown).await),
        (401, "user_invalid_credentials")
    );
    let short = json!({"email": "neo@example.com", "password": "correct horse battery", "duration": 30});
    assert_eq!(
        refused(&stack.send("POST", "/v1/account/sessions/email", &[], short).await),
        (400, "general_argument_invalid")
    );
    remove_databases("password");

    let capped = stack_configured("password_capped", r#"{"duration": 3600}"#, |_| {}).await;
    sign_up(&capped, "neo", "neo@example.com").await;
    let long = json!({"email": "neo@example.com", "password": "correct horse battery", "duration": 7200});
    let answer = capped.send("POST", "/v1/account/sessions/email", &[], long).await;
    assert_eq!(refused(&answer), (400, "general_argument_invalid"));
    assert_eq!(
        answer.body["message"],
        "Session duration cannot exceed the project maximum session length of 3600 seconds."
    );
    remove_databases("password_capped");
}

#[utopia_async::test]
async fn a_password_of_another_algorithm_is_rehashed_and_a_blocked_account_refused() {
    let stack = stack("rehash", "{}").await;
    // md5("password123"), as an import keeps it.
    let fields = [
        ("email", Value::from("old@example.com")),
        ("password", Value::from("482c811da5d5b4bc6d497ffa98491e38")),
        ("hash", Value::from("md5")),
        ("hashOptions", Value::from("{}")),
        ("passwordUpdate", Value::from("2024-01-01T00:00:00.000+00:00")),
        ("status", Value::Bool(true)),
    ];
    user(&stack.db, "old", &fields).await;
    let body = json!({"email": "old@example.com", "password": "password123"});
    let answer = stack.send("POST", "/v1/account/sessions/email", &[], body.clone()).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    let stored = stack.document("users", "old").await;
    assert_eq!(stored.string("hash").as_deref(), Some("argon2"));
    assert!(stored.string_or_empty("password").starts_with("$argon2id$"), "{stored:?}");
    // The new hash checks the same password.
    let again = stack.send("POST", "/v1/account/sessions/email", &[], body.clone()).await;
    assert_eq!(again.status, 201, "{}", again.body);

    let mut blocked = utopia_database::Document::default();
    blocked.put("status", Value::Bool(false));
    stack.db.update_document("users", "old", blocked).await.unwrap();
    stack.db.purge_cached_document("users", "old").await.unwrap();
    assert_eq!(refused(&stack.send("POST", "/v1/account/sessions/email", &[], body).await), (403, "user_blocked"));
    remove_databases("rehash");
}

#[utopia_async::test]
async fn an_email_code_signs_in_and_claims_the_account() {
    let stack = stack_configured("email_code", "{}", senders).await;
    let body = json!({"userId": "otp", "email": "otp@example.com", "phrase": true});
    let answer = stack.send("POST", "/v1/account/tokens/email", &[], body).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    let token_id = answer.body["$id"].as_str().unwrap().to_owned();
    // Only an API key learns the account: anyone else gets the token's ID, and no secret.
    assert_eq!((&answer.body["userId"], &answer.body["secret"]), (&json!(token_id), &json!("")));
    let phrase = answer.body["phrase"].as_str().unwrap().to_owned();
    assert!(!phrase.is_empty());
    let mails = stack.queued("v1-mails").await;
    assert_eq!(mails.len(), 1, "{mails:?}");
    assert_eq!((&mails[0]["template"], &mails[0]["recipient"]), (&json!("otp"), &json!("otp@example.com")));
    assert_eq!(mails[0]["variables"]["phrase"], json!(phrase));
    assert_eq!(stack.counted_emails().await, 1);
    let code = mails[0]["variables"]["otp"].as_str().unwrap().to_owned();
    assert!(code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()), "{code}");
    let token = stack.document("tokens", &token_id).await;
    assert_eq!((token.string("userId").as_deref(), token.get("type")), (Some("otp"), Some(&Value::Int(9))));
    assert_eq!(token.string("secret"), Some(appwrite_core::auth::proofs::token_hash(&code).unwrap()));
    assert_eq!(stack.audits().await, [("session.create".to_owned(), "user/otp".to_owned(), String::new())]);
    stack.events().await;

    // FAILURE: a wrong code, whether the client names the token `tokenId` or `userId`.
    let wrong = json!({"tokenId": token_id, "secret": "000000"});
    assert_eq!(
        refused(&stack.send("POST", "/v1/account/sessions/token", &[], wrong).await),
        (401, "user_invalid_token")
    );
    let renamed = json!({"userId": token_id, "secret": "000000"});
    assert_eq!(
        refused(&stack.send("POST", "/v1/account/sessions/token", &[], renamed).await),
        (401, "user_invalid_token")
    );

    let redeem = json!({"tokenId": token_id, "secret": code});
    let answer = stack.send("POST", "/v1/account/sessions/token", &[], redeem.clone()).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert_eq!((&answer.body["userId"], &answer.body["provider"]), (&json!("otp"), &json!("token")));
    assert_eq!(answer.body["factors"], json!(["email"]));
    // The code proved the address, and claimed the account it was registered with.
    assert_eq!(stack.dispatched.verified(), ["otp"]);
    assert_eq!(stack.document("users", "otp").await.boolean("emailVerification"), Some(true));
    assert!(stack.document("tokens", &token_id).await.is_empty(), "the token outlives its session");
    let events: Vec<String> = stack.events().await.into_iter().map(|(name, _)| name).collect();
    let session_id = answer.body["$id"].as_str().unwrap();
    assert_eq!(events, ["users.otp.sessions.delete".to_owned(), format!("users.otp.sessions.{session_id}.create")]);
    // A token is spent once.
    assert_eq!(
        refused(&stack.send("POST", "/v1/account/sessions/token", &[], redeem).await),
        (401, "user_invalid_token")
    );

    // An API key that can mint tokens learns the account and the code.
    let minting = key(&["sessions.write", "users.write"]);
    let headers = [("x-appwrite-key", minting.as_str())];
    let answer = stack.send("POST", "/v1/account/tokens/email", &headers, json!({"email": "ada@example.com"})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert_eq!(answer.body["userId"], "u1");
    assert_eq!(answer.body["secret"].as_str().map(str::len), Some(6), "{}", answer.body);
    let reading = key(&["sessions.write"]);
    let headers = [("x-appwrite-key", reading.as_str())];
    let answer = stack.send("POST", "/v1/account/tokens/email", &headers, json!({"email": "ada@example.com"})).await;
    assert_eq!((&answer.body["userId"], &answer.body["secret"]), (&json!("u1"), &json!("")), "{}", answer.body);
    remove_databases("email_code");

    let unsent = stack_configured("email_code_disabled", "{}", |_| {}).await;
    let answer = unsent.send("POST", "/v1/account/tokens/email", &[], json!({"email": "otp@example.com"})).await;
    assert_eq!(refused(&answer), (503, "general_smtp_disabled"));
    assert_eq!(answer.body["message"], "SMTP disabled");
    remove_databases("email_code_disabled");
}

#[utopia_async::test]
async fn emails_through_the_project_s_own_smtp_are_not_counted() {
    let stack = stack_configured("custom_smtp", r#"{"sessionAlerts": true}"#, senders).await;
    let mut project = utopia_database::Document::default();
    project.put("smtp", Value::from_json(&json!({"enabled": true, "host": "smtp.example.com", "port": 587})));
    stack.console.update_document("projects", "p1", project).await.unwrap();

    let answer = stack.send("POST", "/v1/account/tokens/email", &[], json!({"email": "ada@example.com"})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    sign_up(&stack, "neo", "neo@example.com").await;
    let body = json!({"email": "neo@example.com", "password": "correct horse battery"});
    for _ in 0..2 {
        let answer = stack.send("POST", "/v1/account/sessions/email", &[], body.clone()).await;
        assert_eq!(answer.status, 201, "{}", answer.body);
    }
    let mails = stack.queued("v1-mails").await;
    let sent: Vec<_> = mails.iter().map(|mail| (&mail["template"], &mail["smtp"]["host"])).collect();
    let host = json!("smtp.example.com");
    assert_eq!(sent, [(&json!("otp"), &host), (&json!("session-alert"), &host)]);
    assert_eq!(stack.counted_emails().await, 0);
    remove_databases("custom_smtp");
}

#[utopia_async::test]
async fn a_magic_url_signs_in() {
    let stack = stack_configured("magic_url", "{}", senders).await;
    let body = json!({"userId": "mu", "email": "mu@example.com"});
    let answer = stack.send("POST", "/v1/account/tokens/magic-url", &[], body).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    // The emailed link carries the account's own ID, so the response does too.
    assert_eq!(answer.body["userId"], "mu");
    let mails = stack.queued("v1-mails").await;
    assert_eq!(mails.len(), 1, "{mails:?}");
    assert_eq!((&mails[0]["template"], &mails[0]["bodyTemplate"]), (&json!("magic-url"), &json!("")));
    assert_eq!(stack.counted_emails().await, 1);
    let redirect = mails[0]["variables"]["redirect"].as_str().unwrap().to_owned();
    assert!(redirect.contains("/auth/magic-url?userId=mu&tokenId="), "{redirect}");
    let secret = redirect.split("secret=").nth(1).unwrap().split('&').next().unwrap().to_owned();
    assert_eq!(secret.len(), 64, "{redirect}");
    // No target for a magic URL's account.
    assert!(stack.document("users", "mu").await.nested("targets").is_empty());

    let answer =
        stack.send("PUT", "/v1/account/sessions/magic-url", &[], json!({"userId": "mu", "secret": secret})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert_eq!((&answer.body["provider"], &answer.body["factors"]), (&json!("magic-url"), &json!(["email"])));
    assert_eq!(stack.document("users", "mu").await.boolean("emailVerification"), Some(true));

    // FAILURE: a redirect to a host the project does not list.
    let away = json!({"email": "mu@example.com", "url": "https://evil.example/done"});
    let answer = stack.send("POST", "/v1/account/tokens/magic-url", &[], away).await;
    assert_eq!(refused(&answer), (400, "general_argument_invalid"));
    remove_databases("magic_url");
}

#[utopia_async::test]
async fn a_phone_code_signs_in() {
    let auths = r#"{"mockNumbers": [{"phone": "+15550001111", "otp": "123456"}]}"#;
    let stack = stack_configured("phone", auths, senders).await;
    // A mock number gets its own code, and no SMS.
    let answer =
        stack.send("POST", "/v1/account/tokens/phone", &[], json!({"userId": "ph", "phone": "+15550001111"})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert!(stack.queued("v1-messaging").await.is_empty());
    let token_id = answer.body["$id"].as_str().unwrap().to_owned();
    assert_eq!(answer.body["userId"], json!(token_id));
    let user_target = stack.document("users", "ph").await;
    assert_eq!(user_target.string("phone").as_deref(), Some("+15550001111"));

    let redeem = json!({"userId": token_id, "secret": "123456"});
    let answer = stack.send("PUT", "/v1/account/sessions/phone", &[], redeem).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert_eq!((&answer.body["userId"], &answer.body["provider"]), (&json!("ph"), &json!("phone")));
    assert_eq!(stack.document("users", "ph").await.boolean("phoneVerification"), Some(true));

    // Any other number gets an SMS through the project's provider.
    let answer = stack.send("POST", "/v1/account/tokens/phone", &[], json!({"phone": "+14155552671"})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    let sent = stack.queued("v1-messaging").await;
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!((&sent[0]["type"], &sent[0]["providerType"]), (&json!("internal"), &json!("sms")));
    assert_eq!(sent[0]["recipients"], json!(["+14155552671"]));
    assert_eq!(sent[0]["message"]["$id"], answer.body["$id"]);
    let content = sent[0]["message"]["data"]["content"].as_str().unwrap();
    assert!(!content.contains('<') && content.chars().filter(char::is_ascii_digit).count() >= 6, "{content}");
    remove_databases("phone");

    let unsent = stack_configured("phone_disabled", "{}", |_| {}).await;
    let answer = unsent.send("POST", "/v1/account/tokens/phone", &[], json!({"phone": "+14155552671"})).await;
    assert_eq!(refused(&answer), (503, "general_phone_disabled"));
    remove_databases("phone_disabled");
}

/// The OAuth2 token flow hands `createSession` a signed token around the token's secret: the
/// session is the provider identity's, with its credentials.
#[utopia_async::test]
async fn an_oauth2_token_signs_in_as_its_identity() {
    let stack = stack("oauth2_token", "{}").await;
    let ada = stack.document("users", "u1").await;
    let mut token = utopia_database::Document::default();
    token.put("$id", Value::from("ot1"));
    token.put("userId", Value::from("u1"));
    token.put("userInternalId", Value::from(ada.sequence_text().as_str()));
    token.put("type", Value::Int(7));
    token.put("secret", Value::from(appwrite_core::auth::proofs::token_hash("oauth-secret").unwrap().as_str()));
    token.put("expire", Value::from("2099-01-01T00:00:00.000+00:00"));
    stack.db.create_document("tokens", token).await.unwrap();
    stack.db.purge_cached_document("users", "u1").await.unwrap();

    // The bare secret names no provider.
    let bare = json!({"tokenId": "ot1", "secret": "oauth-secret"});
    assert_eq!(
        refused(&stack.send("POST", "/v1/account/sessions/token", &[], bare).await),
        (401, "user_invalid_token")
    );

    let mut claims = serde_json::Map::new();
    claims.insert("provider".into(), "github".into());
    claims.insert("identity".into(), "i1".into());
    claims.insert("secret".into(), "oauth-secret".into());
    let signed = appwrite_core::auth::jwt::encode(support::OPENSSL_KEY, claims, 60);
    let answer =
        stack.send("POST", "/v1/account/sessions/token", &[], json!({"tokenId": "ot1", "secret": signed})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert_eq!((&answer.body["userId"], &answer.body["provider"]), (&json!("u1"), &json!("github")));
    assert_eq!(answer.body["factors"], json!(["email", "oauth2"]));
    // The identity's credentials are the client's own to read.
    assert_eq!(answer.body["providerAccessToken"], "provider-token");
    remove_databases("oauth2_token");
}

/// A QR token is issued to the user who approved the sign-in on another device: the session is
/// theirs, with the `qr` provider and factor. MFA that the approving session passed counts too.
#[utopia_async::test]
async fn a_qr_token_signs_in_as_the_user_who_approved_it() {
    let stack = stack("qr_token", "{}").await;
    let ada = stack.document("users", "u1").await;
    let mut token = utopia_database::Document::default();
    token.put("$id", Value::from("qt1"));
    token.put("userId", Value::from("u1"));
    token.put("userInternalId", Value::from(ada.sequence_text().as_str()));
    token.put("type", Value::Int(13));
    token.put("secret", Value::from(appwrite_core::auth::proofs::token_hash("qr-secret").unwrap().as_str()));
    token.put("expire", Value::from("2099-01-01T00:00:00.000+00:00"));
    stack.db.create_document("tokens", token.clone()).await.unwrap();
    // A second one, approved from a session that had completed MFA, and a third whose ID names a
    // challenge of another type.
    for (id, kind) in [("qt2", "qr"), ("qt3", "recoveryCode")] {
        token.put("$id", Value::from(id));
        stack.db.create_document("tokens", token.clone()).await.unwrap();
        let mut challenge = utopia_database::Document::default();
        challenge.put("$id", Value::from(id));
        challenge.put("type", Value::from(kind));
        challenge.put("expire", Value::from("2099-01-01T00:00:00.000+00:00"));
        challenge.put("qr", Value::Array([("mfa".into(), Value::Bool(true))].into_iter().collect()));
        stack.db.create_document("challenges", challenge).await.unwrap();
    }
    stack.db.purge_cached_document("users", "u1").await.unwrap();

    let redeem = json!({"tokenId": "qt1", "secret": "qr-secret"});
    let answer = stack.send("POST", "/v1/account/sessions/token", &[], redeem.clone()).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert_eq!((&answer.body["userId"], &answer.body["provider"]), (&json!("u1"), &json!("qr")));
    assert_eq!(answer.body["factors"], json!(["qr"]));
    // A token is spent once.
    assert_eq!(
        refused(&stack.send("POST", "/v1/account/sessions/token", &[], redeem).await),
        (401, "user_invalid_token")
    );

    let redeem = json!({"tokenId": "qt2", "secret": "qr-secret"});
    let answer = stack.send("POST", "/v1/account/sessions/token", &[], redeem).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert_eq!(answer.body["factors"], json!(["qr", "mfa"]));
    assert_eq!(answer.body["mfaUpdatedAt"], json!(""));

    let redeem = json!({"tokenId": "qt3", "secret": "qr-secret"});
    let answer = stack.send("POST", "/v1/account/sessions/token", &[], redeem).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert_eq!(answer.body["factors"], json!(["qr"]));
    remove_databases("qr_token");
}
