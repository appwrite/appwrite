//! The log of what a route refuses (`log_refusals`): one line with the error's type and the
//! project, and nothing else of the request.

mod support;

use std::sync::{Arc, Mutex};

use appwrite_core::platform::{BoxFuture, Context, DefaultHooks, Hooks, Platform};
use serde_json::json;
use support::{Commands, exhausted_redis, fake_redis, platform_with, pools, remove_databases, seed, send_json};
use utopia_cache::Memory;
use utopia_http::Response;

/// What the test's thread logs.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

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

#[utopia_async::test]
async fn a_labelled_route_logs_what_it_refuses() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _guard = tracing_subscriber::util::SubscriberInitExt::set_default(subscriber);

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
        log.0.lock().unwrap().clear();
        let answer = send_json(platform, method, target, &[], Some(body)).await;
        assert_eq!(answer.status, status, "{}", answer.body);

        let logged = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
        let lines: Vec<&str> =
            logged.lines().filter_map(|line| line.split_once("request refused ")).map(|(_, fields)| fields).collect();
        let expected = error.map(|error| {
            format!(
                "method=\"{method}\" route=\"{target}\" project=\"p1\" request_mode=\"default\" status={status} error=\"{error}\""
            )
        });
        assert_eq!(lines, Vec::from_iter(expected.as_deref()));
        assert!(!logged.to_lowercase().contains("private"), "{logged}");
    }
    remove_databases("refusals");
}
