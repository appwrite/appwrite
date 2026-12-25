//! The event bus over real requests: the order its listeners run in, a listener that fails,
//! shadow mode, and the certificate hook's event and job.

mod support;

use std::sync::{Arc, Mutex};

use appwrite_core::bus::events::{EmailVerified, RuleCreated, SessionCreated};
use appwrite_core::bus::listeners::Mails;
use appwrite_core::bus::{Event, EventType, Listener, event};
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{BoxFuture, Context, Hooks, Platform};
use appwrite_core::shadow::Shadow;
use appwrite_core::{Error, Result};
use serde_json::json;
use support::{
    Arguments, Commands, CountingCache, messages, platform_configured, pools, recording_redis, remove_databases, seed,
    send_json, settle,
};
use utopia_database::Query;

/// What the listeners did, in order.
type Seen = Arc<Mutex<Vec<String>>>;

#[derive(Clone, Copy)]
enum Outcome {
    Succeeds,
    Fails,
    /// What it needs cannot be opened.
    Lacks,
    /// CE's `Mails`, whose outcome is kept.
    Mails,
}

struct Step {
    name: &'static str,
    events: &'static [EventType],
    outcome: Outcome,
    seen: Seen,
}

impl Listener for Step {
    fn name(&self) -> &'static str {
        self.name
    }

    fn events(&self) -> &'static [EventType] {
        self.events
    }

    fn shadow(&self) -> bool {
        matches!(self.outcome, Outcome::Mails) && Mails.shadow()
    }

    fn handle<'a>(&'a self, context: &'a mut Context, event: &'a dyn Event) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            // The next listener waits for this one.
            self.seen.lock().unwrap().push(format!("{} starts", self.name));
            utopia_async::sleep(std::time::Duration::from_millis(5)).await;
            let outcome = match self.outcome {
                Outcome::Succeeds => Ok(()),
                Outcome::Fails => Err(Error::internal("refused")),
                Outcome::Lacks => {
                    let missing = context.db()?.find_one("missing", vec![Query::equal("$id", ["x"])]).await;
                    missing.map(|_| ()).map_err(Error::from)
                }
                Outcome::Mails => Mails.handle(context, event).await,
            };
            let end = if outcome.is_ok() { "succeeds" } else { "fails" };
            self.seen.lock().unwrap().push(format!("{} {end}", self.name));
            outcome
        })
    }
}

/// An edition with these listeners.
struct Edition(Seen);

impl Hooks for Edition {
    fn listeners(&self) -> Vec<Box<dyn Listener>> {
        let step = |name, events, outcome| -> Box<dyn Listener> {
            Box::new(Step { name, events, outcome, seen: self.0.clone() })
        };
        vec![
            step("first", const { &[event::<SessionCreated>(), event::<RuleCreated>()] }, Outcome::Succeeds),
            step("refusing", const { &[event::<SessionCreated>(), event::<RuleCreated>()] }, Outcome::Fails),
            step("lacking", const { &[event::<SessionCreated>()] }, Outcome::Lacks),
            step("other", const { &[event::<EmailVerified>()] }, Outcome::Succeeds),
            step("mails", Mails.events(), Outcome::Mails),
            step("last", const { &[event::<SessionCreated>(), event::<RuleCreated>()] }, Outcome::Succeeds),
        ]
    }
}

/// What `seen` holds since the last call.
fn take(seen: &Seen) -> Vec<String> {
    std::mem::take(&mut *seen.lock().unwrap())
}

const PASSWORD: &str = "correct horse battery";

/// Registers Neo and signs him in once, so that the next session is alerted of.
async fn signed_up(platform: &Platform) {
    let account = json!({"userId": "neo", "email": "neo@example.com", "password": PASSWORD, "name": "Neo"});
    assert_eq!(send_json(platform, "POST", "/v1/account", &[], Some(&account)).await.status, 201);
    assert_eq!(sign_in(platform, &[]).await.status, 201);
}

async fn sign_in(platform: &Platform, headers: &[(&str, &str)]) -> support::Answer {
    let body = json!({"email": "neo@example.com", "password": PASSWORD});
    send_json(platform, "POST", "/v1/account/sessions/email", headers, Some(&body)).await
}

#[utopia_async::test]
async fn listeners_run_in_order_and_a_failure_stops_neither_the_next_nor_the_route() {
    let pools = pools("bus_order").await;
    seed(&pools, r#"{"sessionAlerts": true}"#).await;
    let cache = Arc::new(CountingCache::default());
    let (seen, sent) = (Seen::default(), Arguments::default());
    let port = recording_redis(Commands::default(), sent.clone());
    let edition = || Arc::new(Edition(seen.clone()));
    let platform = platform_configured(&pools, cache.clone(), port, None, "cloud", edition(), |_| {})
        .await
        .module(&appwrite_account::Account);
    signed_up(&platform).await;
    take(&seen);

    let answer = sign_in(&platform, &[]).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    let ran = |mails: &str| {
        [
            "first starts",
            "first succeeds",
            "refusing starts",
            "refusing fails",
            "lacking starts",
            "lacking fails",
            "mails starts",
            mails,
            "last starts",
            "last succeeds",
        ]
        .map(str::to_owned)
    };
    assert_eq!(take(&seen), ran("mails succeeds"));
    settle().await;
    let mails = || messages(&sent, "LPUSH", "utopia-queue.queue.v1-mails").len();
    assert_eq!(mails(), 1);

    // A mail that cannot be queued is the listener's failure, and still not the route's.
    let port = recording_redis(Commands::default(), sent.clone());
    let unqueued = platform_configured(&pools, cache.clone(), port, None, "cloud", edition(), |config| {
        config.queue_mails = String::new();
    })
    .await
    .module(&appwrite_account::Account);
    let answer = sign_in(&unqueued, &[]).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert_eq!(take(&seen), ran("mails fails"));
    settle().await;
    assert_eq!(mails(), 1);

    // A dry run in shadow mode runs `Mails` alone, whose job it records and does not publish.
    let shadow = Some(Arc::new(Shadow::new("shadow-key")));
    let shadow_sent = Arguments::default();
    let port = recording_redis(Commands::default(), shadow_sent.clone());
    let shadowed = platform_configured(&pools, cache, port, shadow, "cloud", edition(), |_| {})
        .await
        .module(&appwrite_account::Account);
    let marked =
        [("x-appwrite-shadow", "1"), ("x-appwrite-shadow-key", "shadow-key"), ("x-appwrite-shadow-effects", "1")];
    let envelope = sign_in(&shadowed, &marked).await.body;
    assert_eq!(envelope["status"], 201, "{envelope}");
    assert_eq!(take(&seen), ["mails starts", "mails succeeds"]);
    let queued = envelope["effects"]["queues"].as_array().unwrap();
    assert_eq!(queued.iter().filter(|job| job["queue"] == "v1-mails").count(), 1, "{queued:?}");
    settle().await;
    assert!(messages(&shadow_sent, "LPUSH", "utopia-queue.queue.v1-mails").is_empty());
    remove_databases("bus_order");
}

#[utopia_async::test]
async fn the_first_request_to_a_platform_hostname_dispatches_its_rule_and_queues_its_certificate() {
    const HOST: &str = "cloud.appwrite.io";
    let pools = pools("bus_rule").await;
    let (console, _) = seed(&pools, "{}").await;
    let (seen, sent) = (Seen::default(), Arguments::default());
    let port = recording_redis(Commands::default(), sent.clone());
    let cache = Arc::new(CountingCache::default());
    let hooks = Arc::new(Edition(seen.clone()));
    let platform =
        platform_configured(&pools, cache, port, None, "cloud", hooks, |config| config.domain = HOST.to_owned())
            .await
            .module(&appwrite_account::Account);

    for _ in 0..2 {
        support::get(&platform, "/v1/account", &[("host", HOST), support::ADA]).await;
    }
    let ran = ["first starts", "first succeeds", "refusing starts", "refusing fails", "last starts", "last succeeds"];
    assert_eq!(take(&seen), ran);
    settle().await;
    let rule = console.find_one("rules", vec![Query::equal("domain", [HOST])]).await.unwrap();
    assert_eq!(rule.string("status").as_deref(), Some("verifying"));
    let jobs = messages(&sent, "LPUSH", "utopia-queue.queue.v1-certificates");
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    let job = &jobs[0]["payload"];
    assert_eq!(job["project"]["$id"], "console");
    assert_eq!((&job["domain"]["$id"], &job["domain"]["domain"]), (&json!(rule.id()), &json!(HOST)));
    let rest = ["skipRenewCheck", "validationDomain", "action", "skipDomainValidation"].map(|key| job[key].clone());
    assert_eq!(rest, [json!(true), json!(null), json!("generation"), json!(false)]);
    remove_databases("bus_rule");
}
