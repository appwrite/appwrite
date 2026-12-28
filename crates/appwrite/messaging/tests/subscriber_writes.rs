//! `POST` and `DELETE /v1/messaging/topics/:topicId/subscribers[/:subscriberId]` against PHP's
//! `Modules/Messaging/Http/Topics/Subscribers`: the row, the topic's count of it, and the end of
//! the user's live subscription.

mod support;

use std::sync::{Arc, Mutex};

use appwrite_core::platform::{DefaultHooks, Platform};
use serde_json::{Value as Json, json};
use support::{
    ADA, Answer, Arguments, Commands, Seeded, document, key, platform_with, pools_of, recording_redis,
    remove_databases, seed, send, send_body, strings,
};
use utopia_database::{Document, Value};

const NEWS: &str = "/v1/messaging/topics/t1/subscribers";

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

struct Stack {
    test: &'static str,
    platform: Platform,
    seeded: Seeded,
    sent: Arguments,
    key: String,
}

impl Stack {
    async fn new(test: &'static str) -> Self {
        let pools = pools_of(test, 4).await;
        let seeded = seed(&pools).await;
        let sent = Arguments::default();
        let port = recording_redis(Commands::default(), sent.clone());
        let platform = platform_with(&pools, port, None, Arc::new(DefaultHooks)).await;
        Self { test, platform, seeded, sent, key: key(&["subscribers.write"]) }
    }

    async fn add(&self, topic: &str, id: &str, target: &str, caller: (&str, &str)) -> Answer {
        let headers = [("content-type", "application/json"), caller];
        let body = json!({"subscriberId": id, "targetId": target}).to_string();
        send_body(&self.platform, "POST", &format!("/v1/messaging/topics/{topic}/subscribers"), &headers, body.into())
            .await
    }

    async fn remove(&self, id: &str) -> Answer {
        self.remove_as(id, self.caller()).await
    }

    async fn remove_as(&self, id: &str, caller: (&str, &str)) -> Answer {
        send(&self.platform, "DELETE", &format!("{NEWS}/{id}"), &[caller]).await
    }

    fn caller(&self) -> (&str, &str) {
        ("x-appwrite-key", &self.key)
    }

    async fn total(&self, attribute: &str) -> Option<i64> {
        // The request purged its own cache, not this one's.
        self.seeded.project.purge_cached_document("topics", "t1").await.unwrap();
        let topic = self.seeded.project.get_document("topics", "t1", Vec::new(), false).await.unwrap();
        topic.get(attribute).map(utopia_database::value::to_long)
    }

    async fn row(&self, id: &str) -> Document {
        self.seeded.project.purge_cached_document("subscribers", id).await.unwrap();
        self.seeded.project.get_document("subscribers", id, Vec::new(), false).await.unwrap()
    }

    fn unsubscribed(&self) -> Vec<Json> {
        self.messages("PUBLISH", "mqtt")
    }

    /// Each audit queued, as `(event, resource)`.
    async fn audits(&self) -> Vec<(String, String)> {
        // The shutdown hooks queue it after the answer.
        utopia_async::sleep(std::time::Duration::from_millis(300)).await;
        let text = |value: &Json| value.as_str().unwrap_or_default().to_owned();
        let audits = self.messages("LPUSH", "utopia-queue.queue.v1-audits");
        audits
            .iter()
            .map(|job| &job["payload"])
            .map(|audit| (text(&audit["event"]), text(&audit["resource"])))
            .collect()
    }

    fn messages(&self, command: &str, key: &str) -> Vec<Json> {
        let sent = self.sent.lock().unwrap();
        sent.iter()
            .filter(|args| args.len() == 3 && args[0].eq_ignore_ascii_case(command) && args[1] == key)
            .map(|args| serde_json::from_str(&args[2]).unwrap())
            .collect()
    }
}

impl Drop for Stack {
    fn drop(&mut self) {
        remove_databases(self.test);
    }
}

#[utopia_async::test]
async fn a_subscriber_is_stored_and_counted_once() {
    let stack = Stack::new("add").await;
    let added = stack.add("t1", "new", "tg3", stack.caller()).await;
    assert_eq!(added.status, 201, "{}", added.body);
    assert_eq!(
        added.keys(),
        ["$id", "$createdAt", "$updatedAt", "targetId", "target", "userId", "userName", "topicId", "providerType"]
    );
    assert_eq!((&added.body["target"]["$id"], &added.body["userName"]), (&"tg3".into(), &"Ada".into()));
    let row = stack.row("new").await;
    assert_eq!(row.get("$permissions"), Some(&strings(&["read(\"user:u1\")", "delete(\"user:u1\")"])));
    assert_eq!(row.get("search"), Some(&Value::from("new tg3 u1 push")));
    assert_eq!(stack.total("pushTotal").await, Some(2));

    // The target again under another ID, then another target under the same ID.
    for (id, target) in [("other", "tg3"), ("new", "tg2")] {
        assert_eq!(
            stack.add("t1", id, target, stack.caller()).await.refusal(),
            (409, "subscriber_already_exists"),
            "{id} {target}"
        );
    }
    assert_eq!((stack.total("pushTotal").await, stack.total("smsTotal").await), (Some(2), Some(1)));
}

#[utopia_async::test]
async fn an_add_is_refused_as_php_refuses_it() {
    let stack = Stack::new("refusals").await;
    let staff = [("name", Value::from("Staff")), ("subscribe", strings(&["team:staff"]))];
    stack.seeded.project.create_document("topics", document("t3", &[], &staff)).await.unwrap();
    for (topic, target, caller, refusal) in [
        ("nope", "tg3", stack.caller(), (404, "topic_not_found")),
        ("t1", "nope", stack.caller(), (404, "user_target_not_found")),
        // Grace's target, by Ada.
        ("t1", "tg2", ADA, (404, "user_target_not_found")),
        ("t3", "tg3", ADA, (401, "user_unauthorized")),
        ("t1", "not/an/id", stack.caller(), (400, "general_argument_invalid")),
    ] {
        assert_eq!(stack.add(topic, "unique()", target, caller).await.refusal(), refusal, "{topic} {target}");
    }
    assert_eq!(stack.total("pushTotal").await, Some(1));
    let own = stack.add("t1", "unique()", "tg3", ADA).await;
    assert_eq!(own.status, 201, "{}", own.body);
    assert_ne!(own.body["$id"], "unique()");
}

#[utopia_async::test]
async fn a_refused_write_is_logged_by_its_type_alone() {
    let stack = Stack::new("logged").await;
    let reader = key(&["subscribers.read"]);
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _guard = tracing::subscriber::set_default(subscriber);

    assert_eq!(stack.add("t1", "new", "tg3", stack.caller()).await.status, 201);
    assert_eq!(stack.remove("new").await.status, 204);
    let (unscoped, broken) = (("x-appwrite-key", reader.as_str()), ("x-appwrite-jwt", "a.b.c"));
    let adds = [
        ("t1", "tg1", stack.caller(), 409, "subscriber_already_exists"),
        ("nope", "tg3", stack.caller(), 404, "topic_not_found"),
        ("t1", "not/an/id", stack.caller(), 400, "general_argument_invalid"),
        // Refused before the action.
        ("t1", "tg3", unscoped, 401, "general_unauthorized_scope"),
        ("t1", "tg3", broken, 401, "user_jwt_invalid"),
    ];
    let removals = [
        (stack.caller(), 404, "subscriber_not_found"),
        (unscoped, 401, "general_unauthorized_scope"),
        (broken, 401, "user_jwt_invalid"),
    ];
    let line = |method: &str, path: &str, status: u16, error: &str| {
        let route = format!("/v1/messaging/topics/:topicId/subscribers{path}");
        format!(
            "method=\"{method}\" route=\"{route}\" project=\"p1\" request_mode=\"default\" status={status} error=\"{error}\""
        )
    };
    let mut expected = Vec::new();
    for (topic, target, caller, status, error) in adds {
        assert_eq!(stack.add(topic, "again", target, caller).await.refusal(), (status, error));
        expected.push(line("POST", "", status, error));
    }
    for (caller, status, error) in removals {
        assert_eq!(stack.remove_as("gone", caller).await.refusal(), (status, error));
        expected.push(line("DELETE", "/:subscriberId", status, error));
    }

    let logged = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    let refused: Vec<_> =
        logged.lines().filter_map(|line| line.split_once("request refused ")).map(|(_, l)| l).collect();
    assert_eq!(refused, expected);
}

#[utopia_async::test]
async fn a_removed_subscriber_is_uncounted_and_its_live_subscription_ends() {
    let stack = Stack::new("remove").await;
    assert_eq!(stack.add("t1", "push", "tg3", stack.caller()).await.status, 201);
    // Ada stays subscribed through her email target.
    assert_eq!(stack.remove("push").await.status, 204);
    assert!(stack.row("push").await.is_empty());
    assert_eq!(stack.total("pushTotal").await, Some(1));
    assert_eq!(stack.unsubscribed(), Vec::<Json>::new());
    assert_eq!(stack.remove("push").await.refusal(), (404, "subscriber_not_found"));

    assert_eq!(stack.remove("sb1").await.status, 204);
    let ended = json!({"action": "unsubscribe", "project": "p1", "userId": "u1", "topic": "t1"});
    assert_eq!(stack.unsubscribed(), [ended]);
    assert_eq!(stack.total("emailTotal").await, Some(0));
    // Another topic's subscriber.
    assert_eq!(stack.remove("sb4").await.refusal(), (404, "subscriber_not_found"));
}

#[utopia_async::test]
async fn an_add_and_a_removal_are_each_audited_once() {
    let stack = Stack::new("audits").await;
    assert_eq!(stack.add("t1", "push", "tg3", stack.caller()).await.status, 201);
    assert_eq!(stack.remove("push").await.status, 204);
    assert_eq!(stack.remove("push").await.status, 404);
    let mut audits = stack.audits().await;
    audits.sort();
    let audit = |event: &str| (event.to_owned(), "subscriber/push".to_owned());
    assert_eq!(audits, [audit("subscriber.create"), audit("subscriber.delete")]);
}

#[utopia_async::test]
async fn a_subscriber_whose_target_is_gone_can_be_removed() {
    let stack = Stack::new("gone").await;
    let removed = stack.remove("sb3").await;
    assert_eq!(removed.status, 204, "{}", removed.body);
    assert_eq!(stack.total("pushTotal").await, Some(0));
}

#[utopia_async::test]
async fn a_subscriber_added_under_another_spelling_of_its_topic_is_read_and_removed() {
    let stack = Stack::new("spelling").await;
    let mut spelled = Document::default();
    spelled.put("topicId", Value::from("T1"));
    stack.seeded.project.update_document("subscribers", "sb1", spelled).await.unwrap();
    let reader = key(&["subscribers.read"]);
    let read = send(&stack.platform, "GET", &format!("{NEWS}/sb1"), &[("x-appwrite-key", &reader)]).await;
    assert_eq!((read.status, &read.body["topicId"]), (200, &"T1".into()), "{}", read.body);
    assert_eq!(stack.remove("sb1").await.status, 204);
    assert!(stack.row("sb1").await.is_empty());
    assert_eq!(stack.total("emailTotal").await, Some(0));
}

#[utopia_async::test]
async fn a_user_removes_only_their_own_subscriber() {
    let stack = Stack::new("own").await;
    let project = &stack.seeded.project;
    project.delete_document("subscribers", "sb2").await.unwrap();
    assert_eq!(stack.add("t1", "hers", "tg2", stack.caller()).await.status, 201);
    assert_eq!(stack.add("t1", "his", "tg3", ADA).await.status, 201);
    assert_eq!(stack.remove_as("hers", ADA).await.refusal(), (404, "subscriber_not_found"));
    assert_eq!(stack.remove_as("his", ADA).await.status, 204);
    assert!(!stack.row("hers").await.is_empty());
}

#[utopia_async::test]
async fn a_target_whose_user_is_gone_is_not_found() {
    let stack = Stack::new("orphan").await;
    stack.seeded.project.delete_document("users", "u2").await.unwrap();
    assert_eq!(stack.add("t2", "late", "tg2", stack.caller()).await.refusal(), (404, "user_target_not_found"));
}

#[utopia_async::test]
async fn a_count_already_at_zero_does_not_keep_the_subscriber() {
    let stack = Stack::new("drift").await;
    let mut drifted = Document::default();
    drifted.put("emailTotal", Value::Int(0));
    stack.seeded.project.update_document("topics", "t1", drifted).await.unwrap();
    assert_eq!(stack.remove("sb1").await.status, 204);
    assert!(stack.row("sb1").await.is_empty());
    assert_eq!(stack.total("emailTotal").await, Some(0));
}

#[utopia_async::test]
async fn repeats_at_the_same_time_count_once() {
    let stack = Stack::new("race").await;
    let adds = ["a", "b", "c", "d"].map(|id| stack.add("t1", id, "tg3", stack.caller()));
    let adds = futures_util::future::join_all(adds).await;
    let mut statuses: Vec<u16> = adds.iter().map(|answer| answer.status).collect();
    statuses.sort_unstable();
    assert_eq!(statuses, [201, 409, 409, 409]);
    assert_eq!(stack.total("pushTotal").await, Some(2));

    let added = adds.iter().find(|answer| answer.status == 201).unwrap();
    let id = added.body["$id"].as_str().unwrap();
    let removes = futures_util::future::join_all([(); 4].map(|()| stack.remove(id))).await;
    let mut statuses: Vec<u16> = removes.iter().map(|answer| answer.status).collect();
    statuses.sort_unstable();
    assert_eq!(statuses, [204, 404, 404, 404]);
    assert_eq!(stack.total("pushTotal").await, Some(1));
}
