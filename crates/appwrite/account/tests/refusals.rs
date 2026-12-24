//! The log of what a route refuses (`log_refusals`): one line with the error's type and the
//! project, and nothing else of the request. A password sign-in names the kind of the stored
//! password, and logs its project when it completes.

mod support;

use std::sync::Arc;

use appwrite_core::platform::{BoxFuture, Context, DefaultHooks, Hooks, Platform};
use serde_json::json;
use support::{
    Answer, Commands, Log, Stack, exhausted_redis, fake_redis, get, platform_with, pools, refused, remove_databases,
    seed, send_json, session, stack, user,
};
use utopia_cache::Memory;
use utopia_database::Value;
use utopia_http::Response;

/// An edition whose hook answers in the action's place, with no error type.
struct Blocking;

impl Hooks for Blocking {
    fn init<'a>(&'a self, context: &'a mut Context) -> BoxFuture<'a, appwrite_core::Result<()>> {
        let mut blocked = Response::no_content_response();
        blocked.set_status_code(403).unwrap();
        context.send(blocked);
        Box::pin(async { Ok(()) })
    }
}

/// The fields of each line of `logged` that says `message`.
fn lines(logged: &str, message: &str) -> Vec<String> {
    logged.lines().filter_map(|line| line.split_once(message)).map(|(_, fields)| fields.trim().to_owned()).collect()
}

#[utopia_async::test]
async fn a_labelled_route_logs_what_it_refuses() {
    let (log, _guard) = Log::capture();

    let pools = pools("refusals").await;
    seed(&pools, "{}").await;
    let serving = async |redis: u16, hooks: Arc<dyn Hooks>| -> Platform {
        platform_with(&pools, Arc::new(Memory::new()), redis, None, "cloud", hooks)
            .await
            .module(&appwrite_account::Account)
    };
    let live = serving(fake_redis(Commands::default()), Arc::new(DefaultHooks)).await;
    let limited = serving(exhausted_redis(), Arc::new(DefaultHooks)).await;
    let blocked = serving(fake_redis(Commands::default()), Arc::new(Blocking)).await;

    let account =
        json!({"userId": "u1", "email": "private@example.com", "password": "private-password", "name": "Private"});
    let name = json!({"name": "Private"});
    for (platform, method, target, body, status, error) in [
        (&live, "POST", "/v1/account", &account, 409, Some("user_already_exists")),
        (&limited, "POST", "/v1/account", &account, 429, Some("general_rate_limit_exceeded")),
        (&blocked, "POST", "/v1/account", &account, 403, Some("unknown")),
        (&live, "PATCH", "/v1/account/name", &name, 401, None),
    ] {
        log.take();
        let answer = send_json(platform, method, target, &[], Some(body)).await;
        assert_eq!(answer.status, status, "{}", answer.body);

        let logged = log.take();
        let expected = error.map(|error| {
            format!(
                "method=\"{method}\" route=\"{target}\" project=\"p1\" request_mode=\"default\" status={status} error=\"{error}\""
            )
        });
        assert_eq!(lines(&logged, "request refused "), Vec::from_iter(expected));
        assert!(!logged.to_lowercase().contains("private"), "{logged}");
    }
    remove_databases("refusals");
}

/// The line of a sign-in whose stored password cannot be checked.
fn broken_as(kind: &str, check: &str) -> String {
    format!(
        "method=\"POST\" route=\"/v1/account/sessions/email\" project=\"p1\" request_mode=\"default\" status=500 error=\"general_unknown\" password_kind=\"{kind}\" password_check=\"{check}\""
    )
}

/// The cookie of `user`'s session.
fn signed_in(user: &str) -> String {
    format!("a_session_p1={}", appwrite_core::auth::proofs::session_store(user, "secret").unwrap())
}

/// What each change that asks for the current password answers `user`.
async fn changes(stack: &Stack, user: &str) -> Vec<(&'static str, Answer)> {
    let cookie = signed_in(user);
    let mut answers = Vec::new();
    for (route, body) in [
        ("/v1/account/password", json!({"password": "battery staple", "oldPassword": "password123"})),
        ("/v1/account/email", json!({"email": format!("new-{user}@example.com"), "password": "password123"})),
        ("/v1/account/phone", json!({"phone": "+15550000009", "password": "password123"})),
    ] {
        answers.push((route, stack.send("PATCH", route, &[("cookie", cookie.as_str())], body).await));
    }
    answers
}

#[utopia_async::test]
async fn a_refused_password_logs_the_kind_of_the_stored_one() {
    let (log, _guard) = Log::capture();
    let stack = stack("password_kinds", "{}").await;
    let sign_in = async |id: &str, password: &str| {
        log.take();
        let body = json!({"email": format!("{id}@example.com"), "password": password});
        let answer = stack.send("POST", "/v1/account/sessions/email", &[], body).await;
        (answer, log.take())
    };
    let refused_as = |kind: &str| {
        format!(
            "method=\"POST\" route=\"/v1/account/sessions/email\" project=\"p1\" request_mode=\"default\" status=401 error=\"user_invalid_credentials\" password_kind=\"{kind}\""
        )
    };
    // `password123`, hashed by PHP.
    for (kind, hash, options) in [
        (
            "argon2",
            "$argon2id$v=19$m=2048,t=4,p=3$Y3RSeWx5TFJaeS5COUwuNg$P+jQAmFOlMpZ3eo+K7rijgtyFSjgTRjDcIIvAghUUsc",
            json!({"memory_cost": 2048, "time_cost": 4, "threads": 3}),
        ),
        ("bcrypt", "$2y$05$1B44o0H50ogJLSqoTXR3wuO7UyUpErRGdmQajZjmy/cQ7OT/73/Li", json!({"cost": 5})),
        (
            "scrypt",
            "d1fd89b76df0f6d2cd3f463b7dadcb9f56fb058ec9cceb2238a0fafcfced929d",
            json!({"costCpu": 16384, "costMemory": 13, "costParallel": 2, "length": 32, "salt": "appwrite"}),
        ),
        (
            "scryptMod",
            "anGQcbkWcYahWPqvE2ci47Vr03Lqxr21s5qXTPun9m/4y71NMHO7rszB91Sm7IW6LDl0Wop5XqfgnherDKvHjQ==",
            json!({"salt": "UxLMreBr6tYyjQ==", "saltSeparator": "Bw==", "signerKey": "XyEKE9RcTDeLEsL/RjwPDBv/RqDl8fb3gpYEOQaPihbxf1ZAtSOHCjuAAa7Q3oHpCYhXSN9tizHgVOwn6krflQ=="}),
        ),
        (
            "sha",
            "bed4efa1d4fdbd954bd3705d6a2a78270ec9a52ecfbfb010c61862af5c76af1761ffeb1aef6aca1bf5d02b3781aa854fabd2b69c790de74e17ecfec3cb6ac4bf",
            json!({"version": "sha512"}),
        ),
        ("md5", "482c811da5d5b4bc6d497ffa98491e38", json!({})),
        ("phpass", "$P$BKA8rJIYfvNA3WIIj4ePEJqwsTXrqf.", json!({"iteration_count_log2": 8, "portable_hashes": true})),
    ] {
        let fields = [
            ("email", Value::from(format!("{kind}@example.com").to_lowercase().as_str())),
            ("password", Value::from(hash)),
            ("hash", Value::from(kind)),
            ("hashOptions", Value::from(options.to_string().as_str())),
            ("passwordUpdate", Value::from("2024-01-01T00:00:00.000+00:00")),
            ("status", Value::Bool(true)),
        ];
        user(&stack.db, kind, &fields).await;

        let (answer, logged) = sign_in(kind, "wrong horse battery").await;
        assert_eq!(refused(&answer), (401, "user_invalid_credentials"), "{kind}");
        assert_eq!(lines(&logged, "request refused "), [refused_as(kind)]);
        for private in ["example.com", "horse", hash] {
            assert!(!logged.contains(private), "{private} in {logged}");
        }

        let (answer, logged) = sign_in(kind, "password123").await;
        assert_eq!(answer.status, 201, "{kind}: {}", answer.body);
        assert_eq!(
            lines(&logged, "password sign-in completed "),
            ["route=\"/v1/account/sessions/email\" project=\"p1\""]
        );
    }

    // A check that fails is a server error, and the log says so.
    let fields = [
        ("email", Value::from("broken@example.com")),
        ("password", Value::from("private")),
        ("hash", Value::from("sha")),
        ("hashOptions", Value::from(r#"{"version": 512}"#)),
        ("passwordUpdate", Value::from("2024-01-01T00:00:00.000+00:00")),
        ("status", Value::Bool(true)),
    ];
    let sequence = user(&stack.db, "broken", &fields).await;
    let (answer, logged) = sign_in("broken", "password123").await;
    assert_eq!(refused(&answer), (500, "general_unknown"));
    assert_eq!(lines(&logged, "request refused "), [broken_as("sha", "failed")]);
    stack.db.create_document("sessions", session("s-broken", "broken", &sequence, &[])).await.unwrap();
    for (route, answer) in changes(&stack, "broken").await {
        assert_eq!(refused(&answer), (500, "general_unknown"), "{route}");
    }
    let logged = logged + &log.take();
    assert!(!logged.contains("private"), "{logged}");

    user(&stack.db, "none", &[("email", Value::from("none@example.com")), ("status", Value::Bool(true))]).await;
    for (id, kind) in [("none", "none"), ("nobody", "no_user")] {
        let (answer, logged) = sign_in(id, "password123").await;
        assert_eq!(refused(&answer), (401, "user_invalid_credentials"), "{kind}");
        assert_eq!(lines(&logged, "request refused "), [refused_as(kind)]);
    }

    remove_databases("password_kinds");
}

#[utopia_async::test]
async fn a_stored_password_that_cannot_be_checked_is_a_server_error_where_one_is_checked() {
    let (log, _guard) = Log::capture();
    let stack = stack("password_unread", "{}").await;
    let encrypted = |tag: &str, version: &str| {
        let fields = json!({"data": "cHJpdmF0ZQ==", "method": "aes-128-gcm", "iv": "303132333435363738396162", "tag": tag, "version": version});
        Value::from(fields.to_string().as_str())
    };
    let tag = "00".repeat(16);
    let refusal = (401, "user_invalid_credentials");
    let failure = (500, "general_unknown");
    let cases = [
        ("missing", Value::Null, "missing", failure),
        ("plain", Value::from("private"), "unreadable", failure),
        ("empty", Value::from(""), "unreadable", failure),
        ("altered", encrypted(&tag, "1"), "unreadable", refusal),
        ("unknown", encrypted(&tag, "9"), "unreadable", refusal),
    ];
    // Stored before the attribute is encrypted, so each is stored as it is here.
    for (id, stored, ..) in &cases {
        let fields = [
            ("email", Value::from(format!("{id}@example.com").as_str())),
            ("password", stored.clone()),
            ("hash", Value::from("argon2")),
            ("passwordUpdate", Value::from("2024-01-01T00:00:00.000+00:00")),
            ("status", Value::Bool(true)),
        ];
        let sequence = user(&stack.db, id, &fields).await;
        stack.db.create_document("sessions", session(&format!("s-{id}"), id, &sequence, &[])).await.unwrap();
    }
    let filter = utopia_database::attribute::Update { filters: Some(vec!["encrypt".into()]), ..Default::default() };
    stack.db.update_attribute("users", "password", filter).await.unwrap();

    for (id, _, check, expected) in cases {
        log.take();
        let body = json!({"email": format!("{id}@example.com"), "password": "password123"});
        let answer = stack.send("POST", "/v1/account/sessions/email", &[], body).await;
        let logged = log.take();
        assert_eq!(refused(&answer), expected, "{id}");
        let line = match expected.0 {
            500 => broken_as("argon2", check),
            _ => broken_as("argon2", check)
                .replace("status=500 error=\"general_unknown\"", "status=401 error=\"user_invalid_credentials\""),
        };
        assert_eq!(lines(&logged, "request refused "), [line], "{id}");

        for (route, answer) in changes(&stack, id).await {
            assert_eq!(refused(&answer), expected, "{id} {route}");
        }
        let cookie = signed_in(id);
        let read = get(&stack.platform, "/v1/account", &[("cookie", cookie.as_str())]).await;
        assert_eq!(read.status, 200, "{id}: the account still reads");
        let logged = logged + &log.take();
        assert!(!logged.contains("private") && !logged.contains("cHJpdmF0ZQ"), "{logged}");
    }
    remove_databases("password_unread");
}
