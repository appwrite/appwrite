//! Shared synthetic provider replies. Requests can only reach the loopback fixture.
use crate::{adapter::Fault, bench::Bench};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::hint::black_box;
use std::sync::{
    Arc, LazyLock, Mutex,
    atomic::{AtomicUsize, Ordering},
};
use std::time::Duration;
use utopia_client::{
    Adapter, Bytes, Client, Request, Response,
    adapter::{BoxFuture, ChunkSink, ResponseHook, TransportConfig},
};
use utopia_emails::{self as email, Mail, Recipient, Transport};
use utopia_messaging::{
    self as messaging, Push, Sms, chat, push,
    sms::{Provider, Sender},
};

type Fixture = (&'static str, usize, Vec<usize>, Vec<Option<(u16, Value)>>);
type Cases = indexmap::IndexMap<&'static str, Fixture>;
static SMS: LazyLock<Cases> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../../../tests/compat/messaging/replay.json")).unwrap());
static MAIL: LazyLock<Cases> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../../../tests/compat/emails/replay.json")).unwrap());

fn names(cases: &Cases) -> Vec<(&'static str, &'static str)> {
    cases.keys().map(|&name| (name, name)).collect()
}
pub static MESSAGING: LazyLock<Vec<(&str, &str)>> = LazyLock::new(|| names(&SMS));
pub static EMAILS: LazyLock<Vec<(&str, &str)>> = LazyLock::new(|| names(&MAIL));

struct Replay {
    replies: Vec<Option<(u16, Bytes)>>,
    next: AtomicUsize,
    capture: Option<Mutex<Vec<String>>>,
    telesign_ids: Mutex<Vec<String>>,
    local: Option<Client>,
    name: String,
}

impl std::fmt::Debug for Replay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Replay")
    }
}

impl Adapter for Replay {
    fn send(
        &self,
        req: Request<Bytes>,
        _: Option<Duration>,
    ) -> BoxFuture<'_, Result<Response<Bytes>, utopia_client::Error>> {
        Box::pin(async move {
            if req.uri().host() == Some("www.googleapis.com") {
                return Ok(Response::new(Bytes::from_static(br#"{"access_token":"fake","expires_in":3600}"#)));
            }
            if let Some(log) = &self.capture {
                let mut digest = Sha256::new();
                digest.update(req.method().as_str());
                digest.update(b"\n");
                digest.update(req.uri().to_string());
                digest.update(b"\n");
                let mut headers: Vec<_> = req.headers().iter().collect();
                headers.sort_by_key(|(name, _)| name.as_str());
                for (name, value) in headers {
                    if matches!(name.as_str(), "host" | "content-length" | "x-amz-date") {
                        continue;
                    }
                    let mut value = value.as_bytes();
                    if name == "authorization" && (self.name.starts_with("ses_") || self.name.starts_with("apns_")) {
                        value = value.split(|b| *b == b' ').next().unwrap();
                    }
                    digest.update(name.as_str());
                    digest.update(b":");
                    digest.update(value);
                    digest.update(b"\n");
                }
                if self.name.starts_with("telesign_") {
                    let body = std::str::from_utf8(req.body()).unwrap();
                    let mut ids = self.telesign_ids.lock().unwrap();
                    for part in body.split("%3A").skip(1) {
                        let id = part.split("%2C").next().unwrap();
                        assert!(id.len() == 13 && id.bytes().all(|b| b.is_ascii_hexdigit()));
                        ids.push(id.to_owned());
                    }
                }
                digest.update(req.body());
                log.lock().unwrap().push(hex::encode(digest.finalize()));
            }
            if let Some(client) = &self.local {
                return client.post(format!("http://127.0.0.1:18997/{}", self.name)).body(req.into_body()).send().await;
            }
            let i = self.next.fetch_add(1, Ordering::Relaxed) % self.replies.len();
            let (code, body) =
                self.replies[i].as_ref().ok_or_else(|| utopia_client::Error::Connection("reply lost".into()))?;
            Ok(Response::builder().status(*code).body(body.clone()).unwrap())
        })
    }
    fn stream<'a, 'b>(
        &'a self,
        _: Request<Bytes>,
        _: Option<Duration>,
        _: Option<ResponseHook<'b>>,
        _: ChunkSink<'b>,
    ) -> BoxFuture<'b, Result<Response<Bytes>, utopia_client::Error>>
    where
        'a: 'b,
    {
        unreachable!()
    }
    fn with_config(&self, _: TransportConfig) -> Arc<dyn Adapter> {
        unreachable!()
    }
}

fn sms(provider: &str, client: Client) -> Box<dyn messaging::Adapter<Sms>> {
    let key = String::from("sample");
    let config = match provider {
        "twilio" => Provider::Twilio { account_sid: "demo".into(), auth_token: key, from: None, service_sid: None },
        "telnyx" => Provider::Telnyx { key, from: None },
        "vonage" => Provider::Vonage { key, secret: "test".into(), from: None },
        "textmagic" => Provider::TextMagic { username: "demo".into(), key, from: None },
        "telesign" => Provider::Telesign { customer_id: "demo".into(), key },
        "inforu" => Provider::Inforu { sender_id: "Test".into(), token: key },
        "fast2sms" => Provider::Fast2Sms { key, dlt: None },
        "msg91" => Provider::Msg91 { sender_id: "Test".into(), auth_key: key, template_id: "template".into() },
        "bird_sms" => Provider::Bird { key: "bk_eu1_test".into(), from: None, category: Default::default() },
        "sms_mock" | "geosms" => {
            Provider::Mock { endpoint: "http://request-catcher:5000/mock-sms".into(), user: "demo".into(), secret: key }
        }
        _ => unreachable!(),
    };
    let sender = Sender::new(config).unwrap().with_client(client);
    if provider == "geosms" { Box::new(messaging::sms::GeoSms::new(Arc::new(sender))) } else { Box::new(sender) }
}

fn key(apple: bool) -> String {
    use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair};
    use rsa::pkcs8::{EncodePrivateKey, LineEnding};
    if apple {
        let der =
            EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &ring::rand::SystemRandom::new()).unwrap();
        STANDARD.encode(der.as_ref())
    } else {
        rsa::PrivateKey::new(&mut rand::rng(), 2048).unwrap().to_pkcs8_pem(LineEnding::LF).unwrap().to_string()
    }
}

fn signing(provider: &str) -> (Bench, Value) {
    if provider == "ses" {
        let signer = utopia_cdn::aws::Signature::new("demo", "test", None);
        let req = Request::post("https://email.us-east-1.amazonaws.com/v2/email/outbound-bulk-emails")
            .header("content-type", "application/json")
            .body(Bytes::from_static(b"{}"))
            .unwrap();
        let sign = move || signer.sign(req.clone(), "ses", "us-east-1", Some(1700000000)).unwrap();
        let proof = hex::encode(Sha256::digest(sign().headers()["authorization"].as_bytes()));
        return (
            Bench::sync(move || {
                black_box(sign());
            }),
            json!(proof),
        );
    }
    let apple = provider == "apns";
    let key = key(apple);
    let sign = move || {
        if apple {
            push::sign::apple(&key, "kid", "team", 1700000000)
        } else {
            push::sign::google(&key, "sample@example.org", 1700000000)
        }
    };
    let token = sign().unwrap();
    let proof = hex::encode(Sha256::digest(token.rsplit_once('.').unwrap().0));
    (
        Bench::sync(move || {
            black_box(sign().unwrap());
        }),
        json!(proof),
    )
}

enum Call {
    Email(Box<dyn Transport>, Mail),
    Sms(Box<dyn messaging::Adapter<Sms>>, Sms, Vec<String>),
    Push(Box<dyn messaging::Adapter<Push>>, Push, Vec<String>),
    Discord(chat::Discord, chat::Message),
}

impl Call {
    async fn run(&self) -> Vec<&'static str> {
        let result = match self {
            Self::Email(adapter, mail) => {
                return match adapter.send(mail).await {
                    Ok(response) => response
                        .results
                        .iter()
                        .map(|r| match r.status {
                            email::DeliveryStatus::Success => "success",
                            email::DeliveryStatus::Failed => "failure",
                            email::DeliveryStatus::Unconfirmed => "unconfirmed",
                        })
                        .collect(),
                    Err(email::TransportError::Unconfirmed(_)) => vec!["unconfirmed"; mail.to.len()],
                    Err(_) => vec!["failure"; mail.to.len()],
                };
            }
            Self::Sms(adapter, m, to) => messaging::send(adapter.as_ref(), m, to).await,
            Self::Push(adapter, m, to) => messaging::send(adapter.as_ref(), m, to).await,
            Self::Discord(adapter, m) => adapter.send(m).await,
        }
        .unwrap();
        result
            .results
            .into_iter()
            .map(|r| match r.status {
                messaging::Status::Success => "success",
                messaging::Status::Failure(_) => "failure",
                messaging::Status::Expired => "expired",
                messaging::Status::Unconfirmed(_) => "unconfirmed",
            })
            .collect()
    }
}

fn call(provider: &str, start: usize, n: usize, client: Client, attachments: bool) -> Call {
    let range = start..start + n;
    let text = "Sample";
    match provider {
        "discord" => Call::Discord(
            chat::Discord::new("https://discord.com/api/webhooks/42/test").unwrap().with_client(client),
            chat::Message { content: text.into(), ..Default::default() },
        ),
        "ses" | "bird_email" | "sendgrid" | "resend" | "mailgun" => {
            let adapter: Box<dyn Transport> = match provider {
                "ses" => {
                    Box::new(email::SesTransport::new("demo", "test", "us-east-1", None).unwrap().with_client(client))
                }
                "bird_email" => Box::new(email::BirdTransport::new("bk_eu1_test").unwrap().with_client(client)),
                "sendgrid" => {
                    Box::new(email::SendGridTransport::new(email::SendGridConfig::new("sample")).with_client(client))
                }
                "resend" => {
                    Box::new(email::ResendTransport::new(email::ResendConfig::new("sample")).with_client(client))
                }
                _ => Box::new(
                    email::MailgunTransport::new(email::MailgunConfig::new("sample", "example.org", false))
                        .with_client(client),
                ),
            };
            let sender = Recipient::new("from@example.org");
            let mut mail = Mail::single(sender.clone(), sender.clone(), "Hello", text).with_reply_to(Some(sender));
            mail.to = range.map(|i| Recipient::new(format!("user{i}@example.org"))).collect();
            if attachments {
                mail.attachments.push(email::Attachment::new("sample.txt", "text/plain", vec![b'x'; 4096]));
            }
            Call::Email(adapter, mail)
        }
        "apns" | "fcm" | "push_mock" => {
            let adapter: Box<dyn messaging::Adapter<Push>> = match provider {
                "apns" => Box::new(
                    push::Apns::new(key(true), "kid".into(), "team".into(), "example".into(), true).with_client(client),
                ),
                "fcm" => Box::new(
                    push::Fcm::new(
                        &json!({"project_id":"test","private_key":key(false),"client_email":"sample@example.org"})
                            .to_string(),
                    )
                    .unwrap()
                    .with_client(client),
                ),
                _ => Box::new(push::Mock { client, endpoint: "http://request-catcher:5000/mock-push".into() }),
            };
            Call::Push(
                adapter,
                Push { title: Some(text.into()), ..Default::default() },
                range.map(|i| format!("device{i}")).collect(),
            )
        }
        _ => Call::Sms(
            sms(provider, client),
            Sms { content: text.into(), from: Some("Test".into()), ..Default::default() },
            range.map(|i| format!("+155501{i:05}")).collect(),
        ),
    }
}

pub async fn setup(lib: &str, name: &str, check: bool) -> Result<(Bench, Value), Fault> {
    let cases = if lib == "emails" { &MAIL } else { &SMS };
    let (provider, count, batches, replies) = cases.get(name).ok_or_else(|| Fault::new("unknown replay"))?;
    if name.ends_with("_sign") {
        return Ok(signing(provider));
    }
    let replies = replies
        .iter()
        .map(|r| {
            r.as_ref().map(|(code, body)| {
                let mut body = body.clone();
                if name == "ses_build_full" {
                    body["BulkEmailEntryResults"] = json!(vec![json!({"Status":"SUCCESS"}); *count]);
                }
                (*code, if body.is_null() { Bytes::new() } else { Bytes::from(body.to_string()) })
            })
        })
        .collect();
    let replay = Arc::new(Replay {
        replies,
        next: AtomicUsize::new(0),
        capture: check.then(Mutex::default),
        telesign_ids: Mutex::default(),
        local: name
            .ends_with("_loopback")
            .then(|| Client::new().with_follow_redirects(false).with_connection_reuse(true)),
        name: name.into(),
    });
    let mut calls = Vec::new();
    let mut start = 0;
    for &n in batches {
        calls.push(call(provider, start, n, Client::from_arc(replay.clone()), name.ends_with("_attachments")));
        start += n;
    }
    let mut proof = Value::Null;
    if let Some(log) = &replay.capture {
        let mut statuses = Vec::new();
        for call in &calls {
            statuses.extend(call.run().await);
        }
        proof = json!({"requests":*log.lock().unwrap(),"statuses":statuses});
        if *provider == "telesign" {
            proof["ids"] = json!(*replay.telesign_ids.lock().unwrap());
        }
    }
    let calls = std::rc::Rc::new(calls);
    Ok((
        Bench::future(move || {
            let calls = calls.clone();
            async move {
                for call in calls.iter() {
                    black_box(call.run().await);
                }
            }
        }),
        proof,
    ))
}
