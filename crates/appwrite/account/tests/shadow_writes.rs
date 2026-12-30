//! Dry runs of Account writes in shadow mode (`appwrite_core::shadow::DryRun`), from the current
//! state, as the e2e client's tee makes them: before each write a live platform makes, a shadow
//! platform over the same databases and cache is sent it as a dry run. The dry run answers as the
//! write does and writes nothing: the databases, the cache and Redis are as they were, and no
//! guard had anything to refuse. One account story walks every write route, each write building
//! on the ones before it, as a client's would.

mod support;

use std::collections::BTreeSet;
use std::sync::Arc;

use appwrite_core::config::Config;
use appwrite_core::database::list_cache::md5;
use appwrite_core::platform::{DefaultHooks, Module, Platform};
use appwrite_core::shadow::Shadow;
use p256::ecdsa::signature::Signer as _;
use p256::ecdsa::{Signature, SigningKey};
use php_std::Value as CacheValue;
use serde_json::{Value as Json, json};
use sha2::{Digest, Sha256};
use support::{
    ADA, Answer, Arguments, CY, Commands, CountingCache, EVE, effects, messages, platform_configured, pools,
    recording_redis, remove_databases, rows, seed, send_json, settle,
};
use utopia_auth::passkeys::{Ceremony, RelyingParty};
use utopia_database::{Database, Document, Value};

/// The shadow process's key ([`appwrite_core::shadow::key`] of the signing key).
const SHADOW_KEY: &str = "shadow-key";

/// The headers of a dry run from the current state that asks for its effects.
const DRY_RUN: [(&str, &str); 3] =
    [("x-appwrite-shadow", "1"), ("x-appwrite-shadow-key", SHADOW_KEY), ("x-appwrite-shadow-effects", "1")];

/// The times a run takes as now, and what each run generates for itself, at any depth of an answer.
const GENERATED: [&str; 14] = [
    "challenge",
    // The handle a person has in their passkeys.
    "id",
    "$createdAt",
    "$updatedAt",
    "accessedAt",
    "registration",
    "passwordUpdate",
    "expire",
    "mfaUpdatedAt",
    "secret",
    "jwt",
    "recoveryCodes",
    "phrase",
    "uri",
];

/// `value` in base64url without padding.
fn base64url(value: &[u8]) -> String {
    php_std::encoding::base64_encode(value).replace('+', "-").replace('/', "_").replace('=', "")
}

/// A passkey's answer to the ceremony `options`, with the client data of `kind` and what `response`
/// makes of its SHA-256.
fn passkey(kind: &str, options: &Json, response: impl Fn(&[u8]) -> Vec<(&'static str, String)>) -> Json {
    let client = json!({"type": kind, "challenge": options["challenge"], "origin": "http://localhost"}).to_string();
    let mut fields = serde_json::Map::new();
    fields.insert("clientDataJSON".to_owned(), Json::String(base64url(client.as_bytes())));
    for (name, value) in response(&Sha256::digest(client.as_bytes())) {
        fields.insert(name.to_owned(), Json::String(value));
    }
    let id = base64url(&[7; 16]);
    json!({"id": id, "rawId": id, "type": "public-key", "response": fields})
}

/// The data an authenticator signs for `localhost`: the person was verified, `flags` say the rest.
fn authenticator_data(flags: u8, counter: u8) -> Vec<u8> {
    let mut data = Sha256::digest(b"localhost").to_vec();
    data.extend([5 | flags, 0, 0, 0, counter]);
    data
}

/// SMTP and an SMS provider, so the token routes send.
fn senders(config: &mut Config) {
    config.smtp_host = "maildev".to_owned();
    config.sms_provider = "sms://user:secret@mock".to_owned();
}

/// The TOTP authenticator's current code, never in the last seconds of its step, so the dry run
/// and the write check it within the same step.
fn totp_code(secret: &str) -> String {
    let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    while now() % 30 > 24 {
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    appwrite_core::auth::totp::at(secret, now()).unwrap()
}

/// `json` with each value under a key of [`GENERATED`] replaced by its shape (what it is and how
/// long), and every `ID::unique()` inside a string replaced by `<id>`.
fn shaped(json: &Json) -> Json {
    fn shape(json: &Json) -> Json {
        match json {
            Json::String(text) if text.is_empty() => json.clone(),
            Json::String(text) => Json::String(format!("<{} characters>", text.len())),
            Json::Array(items) => Json::Array(items.iter().map(shape).collect()),
            Json::Object(fields) => Json::Object(fields.iter().map(|(k, v)| (k.clone(), shape(v))).collect()),
            other => other.clone(),
        }
    }
    match json {
        Json::Object(fields) => Json::Object(
            fields
                .iter()
                .map(|(k, v)| (k.clone(), if GENERATED.contains(&k.as_str()) { shape(v) } else { shaped(v) }))
                .collect(),
        ),
        Json::Array(items) => Json::Array(items.iter().map(shaped).collect()),
        Json::String(text) => Json::String(without_generated_ids(text)),
        other => other.clone(),
    }
}

/// `text` with each `ID::unique()` in it (20 lowercase hex characters between other characters)
/// replaced by `<id>`.
fn without_generated_ids(text: &str) -> String {
    let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
    let mut out = String::with_capacity(text.len());
    let mut run = String::new();
    for c in text.chars().chain(std::iter::once('\0')) {
        if hex(c) {
            run.push(c);
            continue;
        }
        out.push_str(if run.len() == 20 { "<id>" } else { &run });
        run.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

/// The `name=value` of the session cookie `answer` set, for a `Cookie` header.
fn session_cookie(answer: &Answer) -> String {
    cookie(answer, "a_session_p1=")
}

/// The `name=value` of the cookie `answer` set that starts with `name`.
fn cookie(answer: &Answer, name: &str) -> String {
    let cookies = answer.headers.get("set-cookie").map(String::as_str).unwrap_or_default();
    let start = cookies.find(name).unwrap_or_else(|| panic!("no {name} cookie in {cookies}"));
    cookies[start..].split(';').next().unwrap_or_default().to_owned()
}

/// A live platform and a shadow one over the same databases and cache, each with its own Redis.
struct Rig {
    platform_db: Database,
    project_db: Database,
    cache: Arc<CountingCache>,
    live: Platform,
    live_sent: Arguments,
    shadowed: Platform,
    shadow: Arc<Shadow>,
    shadow_redis: Commands,
    /// The write routes dry-run so far, as `METHOD /path/:param`.
    checked: BTreeSet<String>,
}

impl Rig {
    async fn new(test: &str, auths: &str) -> Rig {
        let pools = pools(test).await;
        let (platform_db, project_db) = seed(&pools, auths).await;
        let cache = Arc::new(CountingCache::default());
        let live_sent = Arguments::default();
        let port = recording_redis(Commands::default(), live_sent.clone());
        let hooks = || Arc::new(DefaultHooks);
        let live = platform_configured(&pools, cache.clone(), port, None, "cloud", hooks(), senders)
            .await
            .module(&appwrite_account::Account);
        let shadow = Arc::new(Shadow::new(SHADOW_KEY));
        let shadow_redis = Commands::default();
        let port = recording_redis(shadow_redis.clone(), Arguments::default());
        let shadowed =
            platform_configured(&pools, cache.clone(), port, Some(shadow.clone()), "cloud", hooks(), senders)
                .await
                .module(&appwrite_account::Account);
        Rig {
            platform_db,
            project_db,
            cache,
            live,
            live_sent,
            shadowed,
            shadow,
            shadow_redis,
            checked: BTreeSet::new(),
        }
    }

    /// What the stores hold and were sent: the rows, the cache's writes and the Redis commands
    /// that are not reads (a shadow reads the abuse counters).
    async fn stores(&self) -> (String, usize, Vec<String>) {
        let sent = effects(&self.shadow_redis).into_iter().filter(|c| !c.starts_with("GET ")).collect();
        (rows(&self.platform_db, &self.project_db).await, self.cache.writes(), sent)
    }

    /// The dry run of `method target` as `route`, then the write itself: the same status and the
    /// same answer but for what each generates, and nothing written by the dry run. Returns the
    /// write's answer.
    async fn write(
        &mut self,
        method: &str,
        route: &str,
        target: &str,
        headers: &[(&str, &str)],
        body: Option<Json>,
        status: u16,
    ) -> Answer {
        let before = self.stores().await;
        let mut marked = headers.to_vec();
        marked.extend(DRY_RUN);
        let dry_run = send_json(&self.shadowed, method, target, &marked, body.as_ref()).await;
        settle().await;
        assert_eq!(dry_run.status, 200, "{method} {target}: {}", dry_run.body);
        let envelope = dry_run.body;
        assert_eq!(envelope["mode"], "current", "{method} {target}");
        assert_eq!(envelope["status"], status, "{method} {target}: {envelope}");
        assert_eq!(self.stores().await, before, "{method} {target}: the dry run wrote");
        assert_eq!(self.shadow.blocked_total(), 0, "{method} {target}: a guard refused a write");

        let live = send_json(&self.live, method, target, headers, body.as_ref()).await;
        settle().await;
        assert_eq!(live.status, status, "{method} {target}: {}", live.body);
        assert_eq!(shaped(&envelope["body"]), shaped(&live.body), "{method} {target}: the dry run answered otherwise");
        let writes = envelope["effects"]["database"].as_array().map_or(0, Vec::len);
        let writes_nothing = matches!(
            route,
            "/v1/account/jwts"
                | "/v1/account/receipts/:type"
                | "/v1/account/sessions/oauth2/callback/:provider/:projectId"
        );
        assert_eq!(writes == 0, writes_nothing, "{method} {target}: {}", envelope["effects"]);
        self.checked.insert(format!("{method} {route}"));
        live
    }

    /// The last job the live platform queued on `queue` (`v1-mails`).
    fn queued(&self, queue: &str) -> Json {
        let jobs = messages(&self.live_sent, "LPUSH", &format!("utopia-queue.queue.{queue}"));
        jobs.last().unwrap_or_else(|| panic!("nothing was queued on {queue}"))["payload"].clone()
    }
}

#[utopia_async::test]
async fn every_account_write_dry_runs_as_the_write_it_precedes() {
    // The story's future holds every write it awaits: on the heap, not the test thread's stack.
    Box::pin(account_writes_story()).await;
}

async fn account_writes_story() {
    let auths = r#"{"passkey": true, "passkeyRpId": "localhost", "passkeyOrigins": ["http://localhost"],
        "mockNumbers": [{"phone": "+15550001111", "otp": "123456"}, {"phone": "+15550002222", "otp": "654321"}]}"#;
    let mut rig = Rig::new("shadow_writes", auths).await;

    // A guest signs up and in, by every method.
    let account =
        json!({"userId": "neo", "email": "neo@example.com", "password": "correct horse battery", "name": "Neo"});
    rig.write("POST", "/v1/account", "/v1/account", &[], Some(account), 201).await;
    let password = json!({"email": "neo@example.com", "password": "correct horse battery"});
    let route = "/v1/account/sessions/email";
    let neo = rig.write("POST", route, route, &[], Some(password), 201).await;
    let neo = session_cookie(&neo);
    let route = "/v1/account/sessions/anonymous";
    let anonymous = rig.write("POST", route, route, &[], Some(json!({})), 201).await;
    let anonymous = session_cookie(&anonymous);

    let route = "/v1/account/tokens/email";
    let token =
        rig.write("POST", route, route, &[], Some(json!({"userId": "otp", "email": "otp@example.com"})), 201).await;
    let code = rig.queued("v1-mails")["variables"]["otp"].as_str().unwrap().to_owned();
    let redeem = json!({"tokenId": token.body["$id"], "secret": code});
    let route = "/v1/account/sessions/token";
    let browser = rig.write("POST", route, route, &[], Some(redeem), 201).await;

    let route = "/v1/account/tokens/magic-url";
    rig.write("POST", route, route, &[], Some(json!({"userId": "mu", "email": "mu@example.com"})), 201).await;
    let redirect = rig.queued("v1-mails")["variables"]["redirect"].as_str().unwrap().to_owned();
    let secret = redirect.split("secret=").nth(1).unwrap().split('&').next().unwrap().to_owned();
    let route = "/v1/account/sessions/magic-url";
    rig.write("PUT", route, route, &[], Some(json!({"userId": "mu", "secret": secret})), 201).await;

    let route = "/v1/account/tokens/phone";
    let token = rig.write("POST", route, route, &[], Some(json!({"userId": "ph", "phone": "+15550001111"})), 201).await;
    let route = "/v1/account/sessions/phone";
    rig.write("PUT", route, route, &[], Some(json!({"userId": token.body["$id"], "secret": "123456"})), 201).await;

    // Neo proves and changes his addresses, then his password, and recovers it twice.
    let me = [("cookie", neo.as_str())];
    let route = "/v1/account/verifications/email";
    rig.write("POST", route, route, &me, Some(json!({"url": "http://localhost/verify"})), 201).await;
    let redirect = rig.queued("v1-mails")["variables"]["redirect"].as_str().unwrap().to_owned();
    let secret = redirect.split("secret=").nth(1).unwrap().split('&').next().unwrap().to_owned();
    rig.write("PUT", route, route, &[], Some(json!({"userId": "neo", "secret": secret})), 200).await;
    let route = "/v1/account/email";
    let email = json!({"email": "neo2@example.com", "password": "correct horse battery"});
    rig.write("PATCH", route, route, &me, Some(email), 200).await;
    let route = "/v1/account/verifications/email/otp";
    rig.write("POST", route, route, &me, Some(json!({})), 201).await;
    let code = rig.queued("v1-mails")["variables"]["otp"].as_str().unwrap().to_owned();
    rig.write("PUT", route, route, &[], Some(json!({"userId": "neo", "secret": code})), 200).await;
    let route = "/v1/account/phone";
    let phone = json!({"phone": "+15550002222", "password": "correct horse battery"});
    rig.write("PATCH", route, route, &me, Some(phone), 200).await;
    let route = "/v1/account/verifications/phone";
    rig.write("POST", route, route, &me, Some(json!({})), 201).await;
    rig.write("PUT", route, route, &[], Some(json!({"userId": "neo", "secret": "654321"})), 200).await;
    let route = "/v1/account/password";
    let changed = json!({"password": "battery staple horse", "oldPassword": "correct horse battery"});
    rig.write("PATCH", route, route, &me, Some(changed), 200).await;
    let route = "/v1/account/recovery";
    let recovery = json!({"email": "neo2@example.com", "url": "http://localhost/reset"});
    rig.write("POST", route, route, &[], Some(recovery), 201).await;
    let redirect = rig.queued("v1-mails")["variables"]["redirect"].as_str().unwrap().to_owned();
    let secret = redirect.split("secret=").nth(1).unwrap().split('&').next().unwrap().to_owned();
    let reset = json!({"userId": "neo", "secret": secret, "password": "horse battery staple"});
    rig.write("PUT", route, route, &[], Some(reset), 200).await;
    let route = "/v1/account/recovery/otp";
    let token = rig.write("POST", route, route, &[], Some(json!({"email": "neo2@example.com"})), 201).await;
    let code = rig.queued("v1-mails")["variables"]["otp"].as_str().unwrap().to_owned();
    let reset = json!({"tokenId": token.body["$id"], "secret": code, "password": "staple battery horse"});
    rig.write("PUT", route, route, &[], Some(reset), 200).await;

    // Ada changes her account.
    let route = "/v1/account/name";
    rig.write("PATCH", route, route, &[ADA], Some(json!({"name": "Admiral"})), 200).await;
    let route = "/v1/account/prefs";
    rig.write("PATCH", route, route, &[ADA], Some(json!({"prefs": {"theme": "light"}})), 200).await;
    let (route, target) = ("/v1/account/receipts/:type", "/v1/account/receipts/changelog");
    rig.write("PATCH", route, target, &[ADA], Some(json!({"accountId": "ada", "ids": ["entry"]})), 401).await;
    let route = "/v1/account/jwts";
    rig.write("POST", route, route, &[ADA], None, 201).await;
    let route = "/v1/account/identities/:identityId";
    rig.write("DELETE", route, "/v1/account/identities/i1", &[ADA], None, 204).await;
    let route = "/v1/account/mfa";
    rig.write("PATCH", route, route, &[ADA], Some(json!({"mfa": true})), 200).await;
    let route = "/v1/account/mfa/recovery-codes";
    rig.write("POST", route, route, &[EVE], None, 201).await;
    rig.write("PATCH", route, route, &[ADA], None, 200).await;
    let route = "/v1/account/mfa/authenticators/:type";
    rig.write("DELETE", route, "/v1/account/mfa/authenticators/totp", &[ADA], None, 204).await;
    let enrolled = rig.write("POST", route, "/v1/account/mfa/authenticators/totp", &[ADA], Some(json!({})), 200).await;
    let otp = totp_code(enrolled.body["secret"].as_str().unwrap());
    rig.write("PUT", route, "/v1/account/mfa/authenticators/totp", &[ADA], Some(json!({"otp": otp})), 200).await;
    let route = "/v1/account/mfa/challenges";
    let challenge = rig.write("POST", route, route, &[ADA], Some(json!({"factor": "email"})), 201).await;
    let otp = rig.queued("v1-mails")["variables"]["otp"].as_str().unwrap().to_owned();
    let completed = json!({"challengeId": challenge.body["$id"], "otp": otp});
    rig.write("PUT", route, route, &[ADA], Some(completed), 200).await;
    let route = "/v1/account/passkeys/:passkeyId";
    rig.write("PATCH", route, "/v1/account/passkeys/k1", &[ADA], Some(json!({"name": "Laptop"})), 200).await;
    rig.write("DELETE", route, "/v1/account/passkeys/k2", &[ADA], None, 204).await;

    // Give the existing test authenticator a verified record for localhost.
    let key = SigningKey::from_slice(&[7; 32]).unwrap();
    let ceremony = Ceremony::new(RelyingParty::new("localhost", "Example", vec!["http://localhost".into()]));
    let registration = ceremony.register(b"Ada", b"Ada", &[]).unwrap();
    let options = CacheValue::<php_std::Never>::Array(registration.options).to_json();
    let credential = passkey("webauthn.create", &options, |_| {
        let point = key.verifying_key().to_sec1_point(false);
        let mut data = authenticator_data(0x40, 0);
        data.extend([0; 16]);
        data.extend([0, 16]);
        data.extend([7; 16]);
        // The COSE key of an ES256 passkey.
        data.extend([0xa5, 1, 2, 3, 0x26, 0x20, 1, 0x21, 0x58, 32]);
        data.extend(point.x().unwrap());
        data.extend([0x22, 0x58, 32]);
        data.extend(point.y().unwrap());
        let mut attestation = b"\xa3\x63fmt\x64none\x67attStmt\xa0\x68authData\x58".to_vec();
        attestation.push(data.len() as u8);
        attestation.extend(data);
        vec![("attestationObject", base64url(&attestation))]
    });
    let CacheValue::Array(credential) = CacheValue::from_json(&credential) else { unreachable!() };
    let registered = ceremony.verify_registration(registration.state.as_bytes(), &credential).unwrap();
    let mut fields = Document::default();
    fields.put("userId", Value::from("u1"));
    fields.put("identifier", Value::from(registered.identifier.as_str()));
    fields.put(
        "data",
        Value::from_json(&json!({"record": CacheValue::<php_std::Never>::Array(registered.record).to_json()})),
    );
    rig.project_db.update_document("authenticators", "k1", fields).await.unwrap();

    let route = "/v1/account/tokens/passkey";
    let started = rig.write("POST", route, route, &[], None, 201).await;
    let credential = passkey("webauthn.get", &started.body["publicKey"], |client| {
        let data = authenticator_data(0, 1);
        let signature: Signature = key.sign(&[data.as_slice(), client].concat());
        vec![
            ("authenticatorData", base64url(&data)),
            ("signature", base64url(signature.to_der().as_bytes())),
            ("userHandle", String::new()),
        ]
    });
    let completed = json!({"challengeId": started.body["$id"], "credential": credential});
    let signed_in = rig.write("PUT", route, route, &[], Some(completed), 201).await;
    assert_eq!(signed_in.body["userId"], "u1");
    assert!(signed_in.body["secret"].as_str().is_some_and(|secret| !secret.is_empty()));

    // Ada registers another passkey, and approves a sign-in on another device.
    let route = "/v1/account/passkeys";
    let started = rig.write("POST", route, route, &[ADA], Some(json!({"passkeyId": "k5"})), 201).await;
    let mut credential = passkey("webauthn.create", &started.body["publicKey"], |_| {
        let point = key.verifying_key().to_sec1_point(false);
        let mut data = authenticator_data(0x40, 0);
        data.extend([0; 16]);
        data.extend([0, 16]);
        data.extend([8; 16]);
        // The COSE key of an ES256 passkey.
        data.extend([0xa5, 1, 2, 3, 0x26, 0x20, 1, 0x21, 0x58, 32]);
        data.extend(point.x().unwrap());
        data.extend([0x22, 0x58, 32]);
        data.extend(point.y().unwrap());
        let mut attestation = b"\xa3\x63fmt\x64none\x67attStmt\xa0\x68authData\x58".to_vec();
        attestation.push(data.len() as u8);
        attestation.extend(data);
        vec![("attestationObject", base64url(&attestation))]
    });
    credential["id"] = json!(base64url(&[8; 16]));
    credential["rawId"] = credential["id"].clone();
    let route = "/v1/account/passkeys/:passkeyId/verification";
    let target = "/v1/account/passkeys/k5/verification";
    rig.write("PUT", route, target, &[ADA], Some(json!({"credential": credential})), 200).await;
    let route = "/v1/account/tokens/qr";
    let token = rig.write("POST", route, route, &[], Some(json!({"url": "http://localhost/qr"})), 201).await;
    let target = format!("/v1/account/tokens/qr/{}/status", token.body["$id"].as_str().unwrap());
    let route = "/v1/account/tokens/qr/:tokenId/status";
    rig.write("PATCH", route, &target, &[ADA], Some(json!({"status": "approved"})), 200).await;

    // A browser gets a device, which takes its session in, switches to that session and signs out.
    let signed_in = session_cookie(&browser);
    let route = "/v1/account/devices";
    let device = rig.write("POST", route, route, &[("cookie", &signed_in)], Some(json!({})), 201).await;
    assert_eq!(device.body["activeSessionId"], browser.body["$id"]);
    let held = cookie(&device, "a_device_p1=");
    let route = "/v1/account/devices/:deviceId/session";
    let switch = json!({"sessionId": browser.body["$id"]});
    let target = "/v1/account/devices/current/session";
    rig.write("PATCH", route, target, &[("cookie", &held)], Some(switch), 200).await;
    let route = "/v1/account/devices/:deviceId";
    rig.write("DELETE", route, "/v1/account/devices/current", &[("cookie", &held)], None, 204).await;

    let route = "/v1/account/targets/push";
    rig.write("POST", route, route, &[ADA], Some(json!({"targetId": "push1", "identifier": "token-1"})), 201).await;
    let (route, target) = ("/v1/account/targets/:targetId/push", "/v1/account/targets/push1/push");
    rig.write("PUT", route, target, &[ADA], Some(json!({"identifier": "token-2"})), 200).await;
    rig.write("DELETE", route, target, &[ADA], None, 204).await;

    // The provider sends a sign-in back through the form post callback.
    let route = "/v1/account/sessions/oauth2/callback/:provider/:projectId";
    let body = json!({"code": "abcdef", "state": "s"});
    rig.write("POST", route, "/v1/account/sessions/oauth2/callback/mock/p1", &[], Some(body), 301).await;

    // An app sends the ID token a provider gave it.
    let keys = utopia_auth::jwt::generate_key_pair(2048).unwrap();
    let cached = CacheValue::from_json(&json!({"key-1": keys.public_key}));
    let issuer = "https://accounts.google.com";
    let name = format!("oidc-jwks-pem:{}", md5("https://www.googleapis.com/oauth2/v3/certs"));
    assert!(utopia_cache::Cache::from_arc(rig.cache.clone()).save(&name, &cached, "", 0).await.unwrap());
    let part = |json: Json| {
        let encoded = php_std::encoding::base64_encode(json.to_string().as_bytes());
        encoded.replace('+', "-").replace('/', "_").replace('=', "")
    };
    let expiry = utopia_database::datetime::Timestamp::now().unix() + 3600;
    let claims = json!({"iss": issuer, "aud": "app-1", "exp": expiry, "sub": "google-1", "email": "native@example.com",
        "email_verified": true, "name": "Native"});
    let input = format!("{}.{}", part(json!({"alg": "RS256", "kid": "key-1"})), part(claims));
    let signature = utopia_auth::jwt::rs256(keys.private_key.as_bytes(), input.as_bytes()).unwrap();
    let signature = php_std::encoding::base64_encode(&signature).replace('+', "-").replace('/', "_").replace('=', "");
    let route = "/v1/account/sessions/id-token";
    let body = json!({"provider": "google", "idToken": format!("{input}.{signature}")});
    let first = rig.write("POST", route, route, &[], Some(body.clone()), 201).await;
    let cookie = session_cookie(&first);
    let headers = [("cookie", cookie.as_str())];
    let second = rig.write("POST", route, route, &headers, Some(body.clone()), 201).await;
    assert_eq!(first.body["userId"], second.body["userId"]);
    assert_ne!(first.body["$id"], second.body["$id"]);
    let session = |answer: &Answer| answer.body["$id"].as_str().unwrap().to_owned();
    assert!(rig.project_db.get_document("sessions", &session(&first), Vec::new(), false).await.unwrap().is_empty());

    // A different account cannot link this identity. The owner's new session survives.
    let conflict = send_json(&rig.live, "POST", route, &[ADA], Some(&body)).await;
    assert_eq!(conflict.status, 409);
    assert!(!rig.project_db.get_document("sessions", &session(&second), Vec::new(), false).await.unwrap().is_empty());

    // Sessions are extended and end, an account is blocked and another deleted.
    let route = "/v1/account/sessions/:sessionId";
    rig.write("PATCH", route, "/v1/account/sessions/current", &[ADA], None, 200).await;
    rig.write("DELETE", route, "/v1/account/sessions/s2", &[ADA], None, 204).await;
    rig.write("DELETE", "/v1/account/sessions", "/v1/account/sessions", &[ADA], None, 204).await;
    let route = "/v1/account/status";
    rig.write("PATCH", route, route, &[CY], Some(json!({"status": false})), 200).await;
    rig.write("DELETE", "/v1/account", "/v1/account", &[("cookie", &anonymous)], None, 204).await;

    // Every Rust-served write was dry-run.
    let writes: BTreeSet<String> = appwrite_account::Account
        .rust_routes()
        .filter(|route| route.method().as_str() != "GET")
        .map(|route| format!("{} {}", route.method(), route.path()))
        .collect();
    assert_eq!(rig.checked, writes);
    remove_databases("shadow_writes");
}
