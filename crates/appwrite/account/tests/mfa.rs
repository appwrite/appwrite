//! TOTP authenticators and MFA challenges: what each answers, what it stores and spends, and
//! the mails it leaves on Redis.

mod support;

use appwrite_core::auth::totp;
use appwrite_core::config::Config;
use appwrite_core::database::documents::Attributes;
use serde_json::json;
use support::{ADA, Answer, Stack, refused, remove_databases, stack_configured};

const PASSWORD: &str = "correct horse battery";

fn senders(config: &mut Config) {
    config.smtp_host = "maildev".to_owned();
    config.sms_provider = "sms://user:secret@mock".to_owned();
}

fn session_cookie(answer: &Answer) -> String {
    let cookies = answer.headers.get("set-cookie").map(String::as_str).unwrap_or_default();
    let start = cookies.find("a_session_p1=").unwrap_or_else(|| panic!("no session cookie in {cookies}"));
    cookies[start..].split(';').next().unwrap_or_default().to_owned()
}

async fn signed_up(stack: &Stack, id: &str, email: &str) -> String {
    let body = json!({"userId": id, "email": email, "password": PASSWORD, "name": "Neo"});
    assert_eq!(stack.send("POST", "/v1/account", &[], body).await.status, 201);
    let answer =
        stack.send("POST", "/v1/account/sessions/email", &[], json!({"email": email, "password": PASSWORD})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    session_cookie(&answer)
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

/// The authenticator's current code, never in the last seconds of its step, so the server
/// checks it within the same step.
fn code(secret: &str) -> String {
    while now() % 30 > 26 {
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    totp::at(secret, now()).unwrap()
}

#[utopia_async::test]
async fn an_authenticator_is_enrolled_with_a_code_spent_once() {
    let stack = stack_configured("mfa_enrol", "{}", senders).await;
    let cookie = signed_up(&stack, "neo", "neo@example.com").await;
    stack.events().await;
    stack.audits().await;
    let me = [("cookie", cookie.as_str())];

    let answer = stack.send("POST", "/v1/account/mfa/authenticators/totp", &me, json!({})).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let secret = answer.body["secret"].as_str().unwrap().to_owned();
    assert_eq!(secret.len(), 103);
    let uri = answer.body["uri"].as_str().unwrap();
    assert!(uri.starts_with("otpauth://totp/") && uri.contains("%3Aneo%40example.com?issuer="), "{uri}");
    assert!(uri.ends_with(&format!("&secret={secret}")), "{uri}");
    let events: Vec<String> = stack.events().await.into_iter().map(|(name, _)| name).collect();
    assert_eq!(events, ["users.neo.update.mfa"]);
    // A second enrolment replaces the unverified authenticator.
    let again = stack.send("POST", "/v1/account/mfa/authenticators/totp", &me, json!({})).await;
    let secret = again.body["secret"].as_str().unwrap().to_owned();
    let sequence = stack.document("users", "neo").await.sequence().map(utopia_database::value::to_text).unwrap();
    let mine = || vec![utopia_database::Query::equal("userInternalId", [sequence.as_str()])];
    let queries = mine();
    let stored = stack.db.find("authenticators", queries, utopia_database::PermissionType::Read).await.unwrap();
    assert_eq!(stored.len(), 1);

    let wrong = json!({"otp": "000000"});
    let answer = stack.send("PUT", "/v1/account/mfa/authenticators/totp", &me, wrong).await;
    assert_eq!(refused(&answer), (401, "user_invalid_token"));
    let otp = code(&secret);
    let answer = stack.send("PUT", "/v1/account/mfa/authenticators/totp", &me, json!({"otp": otp})).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.body["$id"], "neo");
    let authenticator = stack.db.find_one("authenticators", mine());
    let authenticator = authenticator.await.unwrap();
    assert_eq!(authenticator.boolean("verified"), Some(true));
    assert_eq!(authenticator.json("data").unwrap()["step"], json!(now() / 30), "{authenticator:?}");
    let session = stack.db.find_one("sessions", vec![utopia_database::Query::equal("userId", ["neo"])]).await.unwrap();
    assert!(session.strings("factors").contains(&"totp".to_owned()), "{session:?}");
    let verified = stack.send("POST", "/v1/account/mfa/authenticators/totp", &me, json!({})).await;
    assert_eq!(refused(&verified).1, "user_authenticator_already_verified");

    // The enrolment code can't also complete a challenge.
    let answer = stack.send("POST", "/v1/account/mfa/challenges", &me, json!({"factor": "totp"})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    let challenge = json!({"challengeId": answer.body["$id"], "otp": otp});
    assert_eq!(
        refused(&stack.send("PUT", "/v1/account/mfa/challenges", &me, challenge).await),
        (401, "user_invalid_token")
    );

    // A code of a step not yet spent completes it, once.
    let fresh = code(&secret);
    let mut rewound = utopia_database::Document::default();
    let data = json!({"secret": secret, "step": now() / 30 - 1});
    rewound.put("data", utopia_database::Value::from_json(&data));
    stack.db.update_document("authenticators", authenticator.id(), rewound).await.unwrap();
    // The platform caches the row in its own cache.
    utopia_cache::Adapter::flush(&*stack.cache).await.unwrap();
    let challenge = json!({"challengeId": answer.body["$id"], "otp": fresh});
    let completed = stack.send("PUT", "/v1/account/mfa/challenges", &me, challenge).await;
    assert_eq!(completed.status, 200, "{}", completed.body);
    assert!(completed.body["factors"].as_array().unwrap().contains(&json!("totp")), "{}", completed.body);
    let spent = stack.db.find_one("authenticators", mine()).await.unwrap();
    assert_eq!(spent.json("data").unwrap()["step"], json!(now() / 30));
    let again = stack.send("POST", "/v1/account/mfa/challenges", &me, json!({"factor": "totp"})).await;
    let replay = json!({"challengeId": again.body["$id"], "otp": fresh});
    assert_eq!(
        refused(&stack.send("PUT", "/v1/account/mfa/challenges", &me, replay).await),
        (401, "user_invalid_token")
    );

    // Without an email, the phone number labels the authenticator.
    let cookie = signed_up(&stack, "trinity", "trinity@example.com").await;
    let mut phone_only = utopia_database::Document::default();
    phone_only.put("email", utopia_database::Value::from(""));
    phone_only.put("phone", utopia_database::Value::from("+14155552671"));
    stack.db.update_document("users", "trinity", phone_only).await.unwrap();
    utopia_cache::Adapter::flush(&*stack.cache).await.unwrap();
    let me = [("cookie", cookie.as_str())];
    let answer = stack.send("POST", "/v1/account/mfa/authenticators/totp", &me, json!({})).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let uri = answer.body["uri"].as_str().unwrap();
    assert!(uri.contains("%3A%2B14155552671?issuer="), "{uri}");
    remove_databases("mfa_enrol");
}

#[utopia_async::test]
async fn a_challenge_is_completed_by_an_emailed_code_or_a_recovery_code() {
    let stack = stack_configured("mfa_challenge", "{}", senders).await;

    let answer = stack.send("POST", "/v1/account/mfa/challenges", &[ADA], json!({"factor": "email"})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert_eq!(answer.body["userId"], "u1");
    let id = answer.body["$id"].as_str().unwrap().to_owned();
    let events: Vec<String> = stack.events().await.into_iter().map(|(name, _)| name).collect();
    assert_eq!(events, [format!("users.u1.challenges.{id}.create")]);
    assert_eq!(stack.audits().await, [("challenge.create".to_owned(), "user/u1".to_owned(), "u1".to_owned())]);
    let mails = stack.queued("v1-mails").await;
    assert_eq!(mails.len(), 1, "{mails:?}");
    assert_eq!((&mails[0]["template"], &mails[0]["recipient"]), (&json!("mfa-challenge"), &json!("ada@example.com")));
    assert!(mails[0]["variables"].get("phrase").is_none() && mails[0]["variables"].get("team").is_none());
    let code = mails[0]["variables"]["otp"].as_str().unwrap().to_owned();

    let wrong = json!({"challengeId": id, "otp": "000000"});
    assert_eq!(
        refused(&stack.send("PUT", "/v1/account/mfa/challenges", &[ADA], wrong).await),
        (401, "user_invalid_token")
    );
    let right = json!({"challengeId": id, "otp": code});
    let answer = stack.send("PUT", "/v1/account/mfa/challenges", &[ADA], right.clone()).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!((&answer.body["$id"], &answer.body["current"]), (&json!("s1"), &json!(false)));
    assert!(answer.body["factors"].as_array().unwrap().contains(&json!("email")), "{}", answer.body);
    assert!(stack.document("challenges", &id).await.is_empty(), "the challenge outlives its use");
    assert_eq!(
        refused(&stack.send("PUT", "/v1/account/mfa/challenges", &[ADA], right).await),
        (401, "user_invalid_token")
    );
    let events: Vec<String> = stack.events().await.into_iter().map(|(name, _)| name).collect();
    assert_eq!(events, ["users.u1.sessions.s1.create"]);
    let audits = stack.audits().await;
    assert_eq!(audits.last().unwrap().0, "challenges.update");

    // The whitelist matches any case; the challenge stores the canonical spelling.
    let answer = stack.send("POST", "/v1/account/mfa/challenges", &[ADA], json!({"factor": "RECOVERYCODE"})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    let id = answer.body["$id"].as_str().unwrap().to_owned();
    assert_eq!(stack.document("challenges", &id).await.string("type").as_deref(), Some("recoveryCode"));
    let redeem = json!({"challengeId": id, "otp": "aaaaaaaaaa"});
    assert_eq!(stack.send("PUT", "/v1/account/mfa/challenges", &[ADA], redeem).await.status, 200);
    assert_eq!(stack.document("users", "u1").await.strings("mfaRecoveryCodes"), ["bbbbbbbbbb"]);
    let answer = stack.send("POST", "/v1/account/mfa/challenges", &[ADA], json!({"factor": "recoveryCode"})).await;
    let spent = json!({"challengeId": answer.body["$id"], "otp": "aaaaaaaaaa"});
    assert_eq!(
        refused(&stack.send("PUT", "/v1/account/mfa/challenges", &[ADA], spent).await),
        (401, "user_invalid_token")
    );

    // Custom challenges are off unless the project turns them on; Ada has no number.
    let custom = stack.send("POST", "/v1/account/mfa/challenges", &[ADA], json!({"factor": "custom"})).await;
    assert_eq!(refused(&custom).1, "user_auth_method_unsupported");
    let phone = stack.send("POST", "/v1/account/mfa/challenges", &[ADA], json!({"factor": "phone"})).await;
    assert_eq!(refused(&phone).1, "user_phone_not_found");
    remove_databases("mfa_challenge");
}

#[utopia_async::test]
async fn a_phone_challenge_texts_the_bare_code() {
    let stack = stack_configured("mfa_phone", "{}", senders).await;
    let cookie = signed_up(&stack, "neo", "neo@example.com").await;
    let me = [("cookie", cookie.as_str())];
    let mut verified = utopia_database::Document::default();
    verified.put("phone", utopia_database::Value::from("+14155552671"));
    verified.put("phoneVerification", utopia_database::Value::from(true));
    stack.db.update_document("users", "neo", verified).await.unwrap();
    // The platform caches the row in its own cache.
    utopia_cache::Adapter::flush(&*stack.cache).await.unwrap();
    stack.queued("v1-messaging").await;

    let answer = stack.send("POST", "/v1/account/mfa/challenges", &me, json!({"factor": "phone"})).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    let id = answer.body["$id"].as_str().unwrap().to_owned();
    let sent = stack.queued("v1-messaging").await;
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0]["recipients"], json!(["+14155552671"]));
    assert_eq!(sent[0]["message"]["$id"], json!(id));
    let code = sent[0]["message"]["data"]["content"].as_str().unwrap().to_owned();
    assert_eq!(stack.document("challenges", &id).await.string("code").as_deref(), Some(code.as_str()));

    let answer = stack.send("PUT", "/v1/account/mfa/challenges", &me, json!({"challengeId": id, "otp": code})).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert!(answer.body["factors"].as_array().unwrap().contains(&json!("phone")), "{}", answer.body);
    remove_databases("mfa_phone");
}
