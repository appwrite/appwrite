//! The execution log and usage messages an execution publishes, which other services read: their
//! order and every byte but the generated values, against `fixtures/execution_messages.json`.
//!
//! A file of its own, as the process keeps the first executor address it is given.
mod support;

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, OnceLock};

use appwrite_core::bus::events::ExecutionCompleted;
use appwrite_core::config::Config;
use appwrite_core::platform::{BootError, BoxFuture, Context, ExecutionStatus, Hooks, Measure};
use appwrite_core::queue::{Broker, PublishError};
use serde_json::{Value, json};
use support::{Commands, document, fake_redis, pools, remove_databases, seed, send_body};
use utopia_database::Attribute;
use utopia_telemetry::NoTelemetry;

/// The executor's answer to each path a test runs, as status and body.
const ANSWERS: [(&str, &str, &str); 3] = [
    (
        "/completed?a=1",
        "200 OK",
        r#"{"statusCode":201,"body":"hello","headers":{"content-type":"text/plain","x-private":"1"},"logs":"log","errors":"warned"}"#,
    ),
    ("/failed", "200 OK", r#"{"statusCode":500,"body":"","headers":{},"logs":"","errors":"thrown"}"#),
    ("/refused", "503 Service Unavailable", r#"{"message":"No runtime"}"#),
];

/// The one executor of this process. It never answers a path it does not know.
fn executor() -> String {
    static URL: OnceLock<String> = OnceLock::new();
    let start = || {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for socket in listener.incoming().flatten() {
                std::thread::spawn(move || answer(socket));
            }
        });
        url
    };
    URL.get_or_init(start).clone()
}

fn answer(mut socket: TcpStream) {
    let (mut request, mut chunk) = (Vec::new(), [0; 8192]);
    while let Ok(read @ 1..) = socket.read(&mut chunk) {
        request.extend_from_slice(&chunk[..read]);
        let text = String::from_utf8_lossy(&request);
        let path = |path: &str| text.contains(&format!("name=\"path\"\r\n\r\n{path}\r\n"));
        // The closing boundary ends the request.
        let Some((_, status, body)) = ANSWERS.iter().find(|(known, ..)| path(known) && text.ends_with("--\r\n")) else {
            continue;
        };
        let length = body.len();
        let head = format!("HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {length}");
        let _ = socket.write_all(format!("{head}\r\nconnection: close\r\n\r\n{body}").as_bytes());
        return;
    }
}

/// Keeps every job in the order it was published and how each request was measured, and marks the
/// usage an edition completes.
#[derive(Clone, Default)]
struct Recorder {
    jobs: Arc<Mutex<Vec<(String, Value)>>>,
    measured: Arc<Mutex<Vec<Value>>>,
}

impl Broker for Recorder {
    fn publish<'a>(&'a self, queue: &'a str, message: &'a Value) -> BoxFuture<'a, Result<(), PublishError>> {
        self.jobs.lock().unwrap().push((queue.to_owned(), message.clone()));
        Box::pin(async { Ok(()) })
    }
}

impl Hooks for Recorder {
    fn execution_usage<'a>(
        &'a self,
        context: &'a Context,
        _: &'a ExecutionCompleted,
        message: &'a mut Value,
    ) -> BoxFuture<'a, ()> {
        Box::pin(async move { message["edition"] = json!(context.project.id) })
    }

    fn measure(&self, context: &Context) -> Option<Measure> {
        let measured = self.measured.clone();
        let ended = context.extensions.get::<ExecutionStatus>().map(|status| status.0);
        Some(Arc::new(move |status, _| measured.lock().unwrap().push(json!([status, ended]))))
    }

    fn broker<'a>(&'a self, _: &'a Config) -> BoxFuture<'a, Result<Option<Arc<dyn Broker>>, BootError>> {
        Box::pin(async move { Ok(Some(Arc::new(self.clone()) as Arc<dyn Broker>)) })
    }
}

/// Runs `form` and compares the messages it published when it was answered `status` with the
/// fixture of `case`. The generated values are checked, then fixed. The request is measured once,
/// with how the execution `ended`.
async fn check(case: &str, form: Value, status: u16, ended: Option<&'static str>) {
    let test = format!("messages-{case}");
    let pools = pools(&test).await;
    let seeded = seed(&pools).await;
    seeded.project.create_attribute("functions", Attribute::string("version", 16)).await.unwrap();
    let function = document("fn1", &[], &[("version", "v5".into())]);
    seeded.project.update_document("functions", "fn1", function).await.unwrap();
    let recorder = Recorder::default();
    let hooks = Arc::new(recorder.clone());
    let redis = fake_redis(Commands::default());
    let api = support::configured_platform(&pools, None, redis, None, hooks, Arc::new(NoTelemetry), |config| {
        config.executor_host = executor();
        config.region = "fra".to_owned();
    })
    .await;
    let headers = [("content-type", "application/json"), ("accept", "application/json")];
    let answered = send_body(&api, "POST", "/v1/functions/fn1/executions", &headers, form.to_string().into()).await;
    assert_eq!(answered.status, status, "{case}: {} {}", answered.kind(), answered.body);

    assert_eq!(*recorder.measured.lock().unwrap(), [json!([status, ended])], "{case}");

    let jobs = recorder.jobs.lock().unwrap().clone();
    let mut published = Vec::new();
    let mut duration = 0.0;
    for (queue, mut message) in jobs {
        // The request's own usage is not the execution's: no edition completes it.
        if queue != "v1-executions" && message.get("edition").is_none() {
            continue;
        }
        if let Some(execution) = message.get_mut("execution") {
            assert_eq!(execution["$id"].as_str().map(str::len), Some(20), "{execution}");
            execution["$id"] = json!("execution");
            for date in ["$createdAt", "$updatedAt"] {
                assert!(execution[date].is_string(), "{execution}");
                execution[date] = json!("date");
            }
            if execution["status"] != "waiting" {
                duration = execution["duration"].as_f64().unwrap();
                assert!(duration > 0.0);
                execution["duration"] = json!("seconds");
            }
            assert!(message["project"]["$createdAt"].is_string());
            message["project"]["$createdAt"] = json!("date");
        }
        for metric in message.get_mut("metrics").and_then(Value::as_array_mut).into_iter().flatten() {
            // The default specification: 512 MB and one CPU.
            let (unit, amount) = match metric["key"].as_str().unwrap() {
                key if key.ends_with(".compute") => ("milliseconds", (duration * 1000.0) as i64),
                key if key.ends_with(".mbSeconds") => ("megabyte seconds", (duration * 512.0) as i64),
                _ => continue,
            };
            assert_eq!(metric["value"], json!(amount), "{metric}");
            metric["value"] = json!(unit);
        }
        published.push(json!({"queue": queue, "message": message}));
    }
    remove_databases(&test);

    let text = |value: &Value| serde_json::to_string_pretty(value).unwrap();
    let fixtures: Value = serde_json::from_str(include_str!("fixtures/execution_messages.json")).unwrap();
    assert_eq!(text(&json!(published)), text(&fixtures[case]), "{case}");
}

#[utopia_async::test]
async fn an_execution_publishes_its_log_and_then_its_usage() {
    let form =
        |path: &str| json!({"async": false, "body": "ping", "path": path, "method": "PUT", "headers": {"x-one": "1"}});
    check("completed", form("/completed?a=1"), 201, Some("completed")).await;
    check("failed", form("/failed"), 201, Some("failed")).await;
    check("refused", form("/refused"), 201, Some("failed")).await;
}

#[utopia_async::test]
async fn a_queued_execution_publishes_its_log_alone() {
    check("waiting", json!({"async": true, "body": "ping", "path": "/waiting"}), 202, None).await;
}

/// Takes the 30 seconds a synchronous execution may.
#[utopia_async::test]
async fn an_execution_that_times_out_publishes_both_before_it_is_refused() {
    check("timeout", json!({"async": false, "path": "/silent"}), 408, Some("failed")).await;
}
