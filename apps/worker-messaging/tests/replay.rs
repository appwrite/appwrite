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
        assert!(matches!(req.uri().host(), Some("api.push.apple.com" | "fcm.googleapis.com" | "www.googleapis.com")));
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
        assert_eq!(name, "mock");
        worker_messaging::providers::push(name, c, o)
    }
    async fn email(
        &self,
        name: &str,
        c: &Value,
        o: &Value,
        dns: &PublicHostname,
    ) -> Result<worker_messaging::email::Email, &'static str> {
        assert_eq!(name, "resend");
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

async fn database(schema: &Value, rows: &Value) -> Database {
    let sql = Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap();
    let db = Database::new(Arc::new(sql), Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))));
    db.set_authorization(Arc::new(Authorization::new(false)));
    db.set_database("fixture").set_namespace("fixture");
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
    db
}

#[tokio::test]
#[ignore = "run with the PHP recorder and isolated fake provider"]
async fn replay() {
    let php: Value = serde_json::from_slice(&fs::read("/tmp/recording.json").unwrap()).unwrap();
    let dns = PublicHostname::new(utopia_client::PublicInternet::new(), RecursiveLookup::new(&["127.0.0.1"]).unwrap());
    let fixtures = php["fixtures"].as_object().unwrap();
    assert_eq!(fixtures.len(), 22, "incomplete PHP recording");
    for (name, fixture) in fixtures {
        eprintln!("replaying {name}");
        let rows = &fixture["rows"];
        let db = database(&php["schema"], rows).await;
        let payload = &fixture["job"]["payload"];

        let recorder =
            Recorder { project: payload["project"].clone(), events: Mutex::default(), broker: Mutex::default() };
        fs::write("/tmp/requests.jsonl", "").unwrap();
        let message_id = match serde_json::from_value(payload.clone()).unwrap() {
            Job::External { message_id, project } => {
                let claims = worker_messaging::claim::Claims::default();
                let attempt = || claims.run(&project.id, &message_id, external(&db, &message_id, &recorder, &dns, ""));
                // Deliver overlapping copies, then redeliver after the commit.
                let (first, second) = tokio::join!(attempt(), attempt());
                first.unwrap();
                second.unwrap();
                attempt().await.unwrap();
                message_id
            }
            Job::Internal { message, recipients, project } => {
                let adapter = worker_messaging::providers::internal("sms://mock", "Example").unwrap();
                worker_messaging::internal(&adapter, &project.id, "Example", &message, &recipients).await.unwrap();
                "msg".into()
            }
        };
        assert_eq!(json!(recorder.broker.into_inner().unwrap()), fixture["broker"], "{name} broker");
        let mut ledger = vec![];
        for row in db.find("pushLedger", vec![], utopia_database::PermissionType::Read).await.unwrap() {
            let mut entry = json!({});
            for key in php["schema"]["pushLedger"].as_object().unwrap().keys() {
                entry[key] = row.json(key).unwrap_or_default();
            }
            ledger.push(entry);
        }
        assert_eq!(json!(ledger), fixture["ledger"], "{name} ledger");
        let requests: Vec<Value> = fs::read_to_string("/tmp/requests.jsonl")
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let mut expected = fixture["requests"].clone();
        if matches!(name.as_str(), "token" | "oversize" | "partial" | "uncertain") {
            assert_eq!(expected.as_array().unwrap().len(), 1);
        }
        if name == "token" {
            // PHP stops at the refusal. Rust refreshes exactly once.
            expected = json!([expected[0], expected[0]]);
        }
        assert_eq!(json!(requests), expected, "{name} provider request");
        let row = db.get_document("messages", &message_id, vec![], false).await.unwrap();
        let mut state = json!({"dated":!row.string_or_empty("deliveredAt").is_empty()});
        for key in ["status", "search", "deliveredTotal", "deliveryErrors"] {
            state[key] = row.json(key).unwrap_or_default();
        }
        let mut expected = fixture["state"].clone();
        if matches!(name.as_str(), "token" | "oversize" | "partial" | "uncertain") {
            // Never store the recipient or provider text in a Rust error.
            assert_eq!(expected["deliveryErrors"].as_array().unwrap().len(), 1);
            let failure = match name.as_str() {
                "partial" => "Email delivery failed",
                "token" => "Push authorization rejected",
                "uncertain" => "Unconfirmed delivery",
                _ => "APNS rejected message",
            };
            expected["deliveryErrors"] = json!([failure]);
        }
        assert_eq!(state, expected, "{name} message");
        let mut expired = vec![];
        for target in rows["targets"].as_array().unwrap() {
            let row = db.get_document("targets", target["$id"].as_str().unwrap(), vec![], false).await.unwrap();
            expired.push(row.boolean("expired"));
        }
        assert_eq!(json!(expired), fixture["expired"], "{name} target expiry");
        assert_eq!(json!(recorder.events.into_inner().unwrap()), fixture["events"], "{name} usage");
    }
}
