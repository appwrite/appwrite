//! Mirrors tests/compat/domains/Adapter.php. Verify each fixture outside the measured closure.
use std::hint::black_box;
use std::sync::Arc;
use utopia_domains::registrar::{Cache, Mock, Registrar, Registration};
use utopia_domains::validator::{public_domain, registrable_domain};

use crate::adapter::Fault;
use crate::bench::Bench;

pub const BENCHES: &[(&str, &str)] = &[
    ("opensrs_sign", "Sign one lookup envelope"),
    ("opensrs_one", "OpenSRS build and parse one lookup"),
    ("opensrs_full", "OpenSRS build and parse 50 sequential lookups"),
    ("opensrs_mixed", "OpenSRS build and parse two names, one unavailable"),
    ("opensrs_error", "OpenSRS build and parse a refusal"),
    ("opensrs_loopback", "OpenSRS build and parse one lookup over loopback"),
    ("namecom_one", "Name.com build and parse one available name"),
    ("namecom_full", "Name.com build and parse 50 available names"),
    ("namecom_mixed", "Name.com build and parse two names, one unavailable"),
    ("namecom_error", "Name.com build and parse rate limit refusal"),
    ("namecom_loopback", "Name.com build and parse one lookup over loopback HTTP"),
    ("public", "Check the host of a public URL"),
    ("registrable", "Check a subdomain under a multi-label suffix"),
    ("namecom_quote", "Check the purchase quote from availability"),
    ("price_cache", "Read a warm premium price from the memory cache"),
];

pub async fn bench(name: &str) -> Result<Bench, Fault> {
    match name {
        "public" | "registrable" => {
            let check: fn() -> bool = if name == "public" {
                || public_domain("https://shop.example.co.uk/path", &[])
            } else {
                || registrable_domain("shop.example.co.uk")
            };
            assert!(check());
            Ok(Bench::sync(move || {
                black_box(check());
            }))
        }
        "price_cache" => {
            let mut mock = Mock::default();
            mock.cache = Cache::new(utopia_cache::Memory::new());
            let mock = Arc::new(mock);
            let quote = || mock.get_price("premium.com", 1, Registration::New, 3600);
            quote().await.unwrap();
            let price = quote().await.unwrap();
            assert!(price.premium && price.price == 5000.0);
            Ok(Bench::future(move || {
                let mock = Arc::clone(&mock);
                async move {
                    black_box(mock.get_price("premium.com", 1, Registration::New, 3600).await.unwrap());
                }
            }))
        }
        n if n.starts_with("namecom_") || n.starts_with("opensrs_") => replay(n).await,
        _ => Err(Fault::new(format!("domains: unknown benchmark {name}"))),
    }
}

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use utopia_client::{
    Adapter, Bytes, HyperAdapter, Request, Response,
    adapter::{BoxFuture, ChunkSink, ResponseHook, TransportConfig},
};
use utopia_domains::registrar::{Error, NameCom, OpenSrs};

#[derive(Clone, Debug)]
struct Replay {
    case: Value,
    check: Arc<AtomicBool>,
    local: Option<(Arc<HyperAdapter>, utopia_client::Uri)>,
}
type Reply = Result<Response<Bytes>, utopia_client::Error>;
impl Adapter for Replay {
    fn send(&self, r: Request<Bytes>, timeout: Option<Duration>) -> BoxFuture<'_, Reply> {
        if self.check.load(Ordering::Relaxed) {
            let hash = hex::encode(Sha256::digest(r.body()));
            if let Some(requests) = self.case.get("requests") {
                assert_eq!(requests[hash].as_str().unwrap(), r.headers()["x-signature"]);
            } else {
                assert_eq!(hash, self.case["hash"]);
            }
        }
        if let Some((client, uri)) = &self.local {
            let request = Request::post(uri.clone()).body(r.into_body()).unwrap();
            return client.send(request, timeout);
        }
        let other =
            self.case.get("other").is_some() && std::str::from_utf8(r.body()).unwrap().contains("d2.example.org");
        let bytes =
            Bytes::copy_from_slice(self.case[if other { "other" } else { "reply" }].as_str().unwrap().as_bytes());
        let reply = Response::builder().status(self.case["status"].as_u64().unwrap() as u16).body(bytes).unwrap();
        Box::pin(async move { Ok(reply) })
    }
    fn stream<'a, 'b>(
        &'a self,
        _: Request<Bytes>,
        _: Option<Duration>,
        _: Option<ResponseHook<'b>>,
        _: ChunkSink<'b>,
    ) -> BoxFuture<'b, Reply>
    where
        'a: 'b,
    {
        panic!("unexpected streaming request")
    }
    fn with_config(&self, _: TransportConfig) -> Arc<dyn Adapter> {
        Arc::new(self.clone())
    }
}

async fn replay(name: &str) -> Result<Bench, Fault> {
    let cases: Value = serde_json::from_str(include_str!("../../../../../tests/compat/domains/fixtures.json")).unwrap();
    if name == "opensrs_sign" {
        let body = cases["opensrs_one"]["body"].as_str().unwrap().to_owned();
        let sign = move || OpenSrs::signature(body.as_bytes(), b"key");
        let expected = cases["opensrs_one"]["requests"].as_object().unwrap().values().next().unwrap();
        assert_eq!(std::str::from_utf8(&sign()).unwrap(), expected.as_str().unwrap());
        return Ok(Bench::sync(move || {
            black_box(sign());
        }));
    }
    let case = &cases[if name == "namecom_quote" { "namecom_one" } else { name }];
    let check = Arc::new(AtomicBool::new(true));
    let local = name
        .ends_with("_loopback")
        .then(|| (Arc::new(HyperAdapter::new()), format!("http://127.0.0.1:18996/{name}").parse().unwrap()));
    let client = Replay { case: case.clone(), check: check.clone(), local };
    if name == "namecom_quote" {
        let mut provider = NameCom::new("user", "test").with_client(client);
        provider.cache = Cache::new(utopia_cache::Memory::new());
        let provider = Arc::new(provider);
        let domain = "d1.example.org";
        provider.available(&[domain.into()]).await.unwrap();
        assert!(provider.has_purchase_quote(domain, 1).await.unwrap());
        return Ok(Bench::future(move || {
            let provider = Arc::clone(&provider);
            async move {
                black_box(provider.has_purchase_quote(domain, 1).await.unwrap());
            }
        }));
    }
    let provider: Box<dyn Registrar> = if name.starts_with("opensrs_") {
        Box::new(OpenSrs::new("key", "user", "pass").with_client(client))
    } else {
        Box::new(NameCom::new("user", "test").with_client(client))
    };
    let names: Vec<_> = (1..=case["count"].as_u64().unwrap()).map(|i| format!("d{i}.example.org")).collect();
    let actual = match provider.available(&names).await {
        Ok(results) => Value::Object(results.into_iter().map(|(k, v)| (k, v.into())).collect()),
        Err(Error::Failed { code, .. }) => code.into(),
        Err(e) => return Err(Fault::new(e.to_string())),
    };
    assert_eq!(actual, case["expected"], "{name}");
    check.store(false, Ordering::Relaxed);
    let state = Arc::new((provider, names));
    Ok(Bench::future(move || {
        let s = state.clone();
        async move {
            let _ = black_box(s.0.available(&s.1).await);
        }
    }))
}
