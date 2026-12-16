//! Run with tests/replay.php and the loopback catcher in a networkless container.
use appwrite_core::database::documents::Attributes;
use serde_json::{Value, json};
use std::{
    fs,
    sync::{Arc, Mutex},
};
use utopia_database::{
    Attribute, Authorization, Collection, Database, Document, Value as Field,
    adapter::sql::{Engine, Sql, driver::Config},
    value::Array,
};
use utopia_smtp::{PublicHostname, RecursiveLookup};
use worker_messaging::{Effects, Job, external};

use utopia_client::{
    Adapter as HttpAdapter, Bytes, Client, Request, Response,
    adapter::{BoxFuture, ChunkSink, ResponseHook, TransportConfig},
};

#[derive(Debug)]
struct Loopback;
impl HttpAdapter for Loopback {
    fn send(
        &self,
        mut req: Request<Bytes>,
        _: Option<std::time::Duration>,
    ) -> BoxFuture<'_, Result<Response<Bytes>, utopia_client::Error>> {
        assert!(matches!(
            req.uri().host(),
            Some("www.fast2sms.com" | "api.push.apple.com" | "fcm.googleapis.com" | "www.googleapis.com")
        ));
        *req.uri_mut() = format!("http://127.0.0.1:5000{}", req.uri().path()).parse().unwrap();
        Box::pin(async move { Client::new().with_follow_redirects(false).send(req).await })
    }
    fn stream<'a, 'b>(
        &'a self,
        _: Request<Bytes>,
        _: Option<std::time::Duration>,
        _: Option<ResponseHook<'b>>,
        _: ChunkSink<'b>,
    ) -> BoxFuture<'b, Result<Response<Bytes>, utopia_client::Error>>
    where
        'a: 'b,
    {
        panic!("unexpected stream")
    }
    fn with_config(&self, _: TransportConfig) -> Arc<dyn HttpAdapter> {
        Arc::new(Self)
    }
}

struct Recorder {
    project: Value,
    events: Mutex<Vec<Value>>,
    broker: Mutex<Vec<Value>>,
}
impl Effects for Recorder {
    fn push(
        &self,
        name: &str,
        c: &Value,
        o: &Value,
    ) -> Result<Arc<dyn utopia_messaging::Adapter<utopia_messaging::Push>>, utopia_messaging::Error> {
        if name == "fcm" {
            let account = fs::read_to_string("/tmp/account.json").unwrap();
            let google = utopia_messaging::push::Fcm::new(&account).unwrap();
            return Ok(Arc::new(google.with_client(Client::with_adapter(Loopback))));
        }
        if name == "apns" {
            let key = fs::read_to_string("/tmp/fixture.pem").unwrap();
            let apple = utopia_messaging::push::Apns::new(key, "kid".into(), "team".into(), "example".into(), false);
            return Ok(Arc::new(apple.with_client(Client::with_adapter(Loopback))));
        }
        assert!(name == "mock");
        worker_messaging::providers::push(name, c, o)
    }
    async fn email(
        &self,
        name: &str,
        c: &Value,
        o: &Value,
        dns: &PublicHostname,
    ) -> Result<worker_messaging::email::Email, &'static str> {
        assert!(name == "resend");
        let mut email = worker_messaging::email::Email::new(name, c, o, dns).await?;
        let config = utopia_emails::ResendConfig::new("fixture").with_base_url("http://127.0.0.1:5000");
        email.transport = Arc::new(utopia_emails::ResendTransport::new(config).with_batch_api());
        Ok(email)
    }
    fn project(&self) -> &Value {
        &self.project
    }
    async fn usage(&self, usage: Value) -> Result<(), &'static str> {
        self.events.lock().unwrap().push(usage);
        Ok(())
    }
    async fn mqtt(&self, mut event: Value) -> Result<(), &'static str> {
        assert!(event["publishedAt"].as_f64().unwrap() > 0.0);
        event.as_object_mut().unwrap().remove("publishedAt");
        self.broker.lock().unwrap().push(event);
        Ok(())
    }
}

async fn connect(path: &str) -> (Database, Arc<Sql>) {
    let sql = Arc::new(Sql::connect(Engine::Sqlite, Config::sqlite(path)).await.unwrap());
    let db = Database::new(sql.clone(), Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))));
    db.set_authorization(Arc::new(Authorization::new(false)));
    db.set_database("fixture").set_namespace("fixture");
    (db, sql)
}

async fn populate(db: &Database, schema: &Value, rows: &Value) {
    db.create(None).await.unwrap();
    for (table, fields) in schema.as_object().unwrap() {
        let attributes = fields
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, kind)| match kind.as_str().unwrap() {
                "bool" => Attribute::boolean(key),
                "int" => Attribute::integer(key),
                "list" => Attribute::string(key, 512).array(true),
                "json" => Attribute::string(key, 65535).filters(["json"]),
                _ => Attribute::string(key, 512),
            })
            .collect();
        db.create_collection(Collection::create(table, table, attributes, vec![], None, false, Array::new()).unwrap())
            .await
            .unwrap();
        for row in rows[table].as_array().into_iter().flatten() {
            let doc =
                Document::from_pairs(row.as_object().unwrap().iter().map(|(k, v)| (k.as_str(), Field::from_json(v))))
                    .unwrap();
            db.create_document(table, doc).await.unwrap();
        }
    }
}

// Never format either operand. Request bodies include reversible encoded payloads.
fn compare(name: &str, field: &str, actual: &Value, expected: &Value) -> Result<(), String> {
    if actual == expected {
        return Ok(());
    }
    if let (Some(a), Some(b)) = (actual.as_array(), expected.as_array())
        && let Some(i) = a.iter().zip(b).position(|(x, y)| x != y)
    {
        return Err(format!("{name} {field}[{i}]"));
    }
    Err(format!("{name} {field}"))
}

#[tokio::test]
#[ignore = "run with the PHP recorder and isolated fake provider"]
async fn replay() -> Result<(), String> {
    // A panic from a dependency may also include payloads in its message.
    std::panic::set_hook(Box::new(|info| {
        if let Some(location) = info.location() {
            eprintln!("replay failed at {location}");
        }
    }));
    // Exercise the same mismatch path without emitting the deliberately different values.
    let diagnostic = compare("redaction", "request", &json!(["c2VudGluZWw="]), &json!(["other"]));
    assert!(diagnostic == Err("redaction request[0]".to_owned()));
    let php: Value = serde_json::from_slice(&fs::read("/tmp/recording.json").unwrap()).unwrap();
    let dns = PublicHostname::new(utopia_client::PublicInternet::new(), RecursiveLookup::new(&["127.0.0.1"]).unwrap());
    let fixtures = php["fixtures"].as_object().unwrap();
    assert_eq!(fixtures.len(), 39, "incomplete PHP recording");
    for (name, fixture) in fixtures {
        eprintln!("replaying {name}");
        let rows = &fixture["rows"];
        let path = format!("/tmp/{name}.sqlite");
        let (db, sql) = connect(&path).await;
        populate(&db, &php["schema"], rows).await;
        let (other, _) = connect(&path).await;
        if name == "failed-write" {
            sql.driver_connection().lock().await.batch(
                "CREATE TRIGGER reject_result BEFORE UPDATE ON fixture_messages WHEN NEW.status = 'sent' BEGIN SELECT RAISE(ABORT, 'fixture'); END;"
            ).await.unwrap();
        }
        let payload = &fixture["job"]["payload"];

        let recorder =
            Recorder { project: payload["project"].clone(), events: Mutex::default(), broker: Mutex::default() };
        fs::write("/tmp/requests.jsonl", "").unwrap();
        let message_id = match serde_json::from_value(payload.clone()).unwrap() {
            Job::External { message_id, .. } => {
                let (first, second) = tokio::join!(
                    external(&db, &message_id, &recorder, &dns, ""),
                    external(&other, &message_id, &recorder, &dns, "")
                );
                if name == "failed-write" {
                    use utopia_queue::Failure::Permanent;
                    assert!(matches!((first, second), (Err(Permanent), Ok(())) | (Ok(()), Err(Permanent))));
                    sql.driver_connection().lock().await.batch("DROP TRIGGER reject_result").await.unwrap();
                } else {
                    assert!(first.is_ok() && second.is_ok(), "{name} workers");
                }
                external(&other, &message_id, &recorder, &dns, "").await.unwrap();
                message_id
            }
            Job::Internal { message, recipients, project } => {
                let adapter: worker_messaging::providers::SmsRoute = if name.starts_with("fast-") {
                    let query = if name == "fast-quick" { "&useDLT=0" } else { "" };
                    let dsn = utopia_dsn::Dsn::parse(&format!("sms://sender:key@fast2sms?messageId=template{query}"))
                        .unwrap();
                    let sender = worker_messaging::providers::internal_sender(&dsn, "Example").unwrap();
                    Arc::new(sender.with_client(Client::with_adapter(Loopback)))
                } else {
                    worker_messaging::providers::internal("sms://mock", "Example").unwrap()
                };
                let send = async |db: &Database, message: &Value| {
                    worker_messaging::internal(db, 2592000, &adapter, &project.id, "Example", message, &recipients)
                        .await
                };
                let redrive = &fixture["redrive"];
                let next = &redrive["payload"]["message"];
                if name == "redis-requeue" {
                    assert!(
                        redrive["pid"] != fixture["job"]["pid"] && redrive["timestamp"] != fixture["job"]["timestamp"]
                    );
                }
                if name == "expired-requeue" {
                    assert!(matches!(send(&db, next).await, Err(utopia_queue::Failure::Permanent)));
                } else {
                    let (a, b) = tokio::join!(send(&db, &message), send(&other, next));
                    assert!(a.is_ok() && b.is_ok());
                    send(&other, next).await.unwrap();
                    if name == "nats-redrive" {
                        assert!(redrive["attempts"] == 0);
                        let receipts = db.find("cache", vec![], utopia_database::PermissionType::Read).await.unwrap();
                        assert!(receipts.len() == 1 && receipts[0].id() == fixture["receipt"]);
                        // The shell passes this actual Rust receipt back to PHP.
                        fs::write(
                            "/tmp/rust-receipt.json",
                            json!({"receipt":receipts[0].id(),"job":redrive}).to_string(),
                        )
                        .unwrap();
                    }
                    if name == "redis-requeue" {
                        // Switch from PHP after acceptance and replay Redis's replacement.
                        let (switched, _) = connect("/tmp/switched.sqlite").await;
                        populate(&switched, &php["schema"], &json!({"cache":[{"$id":fixture["receipt"]}]})).await;
                        send(&switched, next).await.unwrap();
                    }
                }
                "msg".into()
            }
        };
        compare(name, "broker", &json!(recorder.broker.into_inner().unwrap()), &fixture["broker"])?;
        let mut ledger = vec![];
        for row in db.find("pushLedger", vec![], utopia_database::PermissionType::Read).await.unwrap() {
            let mut entry = json!({});
            for key in php["schema"]["pushLedger"].as_object().unwrap().keys() {
                entry[key] = row.json(key).unwrap_or_default();
            }
            ledger.push(entry);
        }
        compare(name, "ledger", &json!(ledger), &fixture["ledger"])?;
        let requests: Vec<Value> = fs::read_to_string("/tmp/requests.jsonl")
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let mut expected = fixture["requests"].clone();
        let mut usage = fixture["events"].clone();
        if matches!(name.as_str(), "claimed" | "internal-claimed" | "expired-requeue") {
            assert!(requests.is_empty() && usage.as_array().unwrap().is_empty());
        }
        if matches!(name.as_str(), "failed-write" | "independent" | "scheduled-race") {
            assert!(requests.len() == 1 && usage.as_array().unwrap().len() == 1);
        }
        if matches!(
            name.as_str(),
            "redis-requeue"
                | "nats-redrive"
                | "internal"
                | "fast-default"
                | "fast-quick"
                | "legacy-gzip"
                | "legacy-zstd"
        ) {
            assert!(requests.len() == 1);
        }
        if name == "distinct-sms" {
            assert!(requests.len() == 2);
        }
        if matches!(name.as_str(), "copies" | "copy-overlap") {
            use base64::{Engine as _, engine::general_purpose::STANDARD};
            // PHP puts identical copy lists on every personalization. Retain the
            // primary bytes and scope the two unique copies to the first one.
            let mut isolated = vec![];
            for request in expected.as_array().unwrap() {
                let body = STANDARD.decode(request[3].as_str().unwrap()).unwrap();
                let messages: Vec<Value> = serde_json::from_slice(&body).unwrap();
                for mut item in messages {
                    assert!(item["cc"].is_array() && item["bcc"].is_array());
                    if isolated.is_empty() {
                        item["cc"] = json!(["cc@example.org"]);
                        item["bcc"] = json!(["blind@example.org"]);
                    } else {
                        let map = item.as_object_mut().unwrap();
                        map.shift_remove("cc");
                        map.shift_remove("bcc");
                    }
                    let mut post = request.clone();
                    post[3] =
                        json!(STANDARD.encode(php_std::json::to_vec(&[item], php_std::json::Flags::NONE).unwrap()));
                    isolated.push(post);
                }
            }
            assert!(isolated.len() == if name == "copies" { 2 } else { 3 });
            expected = Value::Array(isolated);
        }
        if name == "overlap" {
            assert!(expected.as_array().unwrap().len() == 4 && usage.as_array().unwrap().len() == 4);
            expected = json!([expected[0]]);
            usage = json!([usage[0]]);
        }
        if matches!(name.as_str(), "token" | "oversize" | "partial" | "uncertain" | "batch-error") {
            assert_eq!(expected.as_array().unwrap().len(), 1);
        }
        if name == "token" {
            // PHP stops at the refusal. Rust refreshes exactly once.
            expected = json!([expected[0], expected[0]]);
        }
        compare(name, "provider request", &json!(requests), &expected)?;
        let row = db.get_document("messages", &message_id, vec![], false).await.unwrap();
        let mut state = json!({"dated":!row.string_or_empty("deliveredAt").is_empty()});
        for key in ["status", "search", "deliveredTotal", "deliveryErrors"] {
            state[key] = row.json(key).unwrap_or_default();
        }
        let mut expected = fixture["state"].clone();
        if matches!(name.as_str(), "token" | "oversize" | "partial" | "uncertain" | "batch-error") {
            // Never store the recipient or provider text in a Rust error.
            assert_eq!(expected["deliveryErrors"].as_array().unwrap().len(), 1);
            let failure = match name.as_str() {
                "partial" | "batch-error" => "Email delivery failed",
                "token" => "Push authorization rejected",
                "uncertain" => "Unconfirmed delivery",
                _ => "APNS rejected message",
            };
            expected["deliveryErrors"] = json!([failure]);
        }
        if name == "overlap" {
            assert!(expected["deliveredTotal"] == 4);
            expected["deliveredTotal"] = json!(1);
        }
        if name == "failed-write" {
            expected = json!({"status":"processing","search":"msg","dated":false,"deliveredTotal":null,"deliveryErrors":[worker_messaging::claim::PENDING]});
        }
        compare(name, "message", &state, &expected)?;
        let mut expired = vec![];
        for target in rows["targets"].as_array().unwrap() {
            let row = db.get_document("targets", target["$id"].as_str().unwrap(), vec![], false).await.unwrap();
            expired.push(row.boolean("expired"));
        }
        compare(name, "target expiry", &json!(expired), &fixture["expired"])?;
        compare(name, "usage", &json!(recorder.events.into_inner().unwrap()), &usage)?;
    }
    Ok(())
}
