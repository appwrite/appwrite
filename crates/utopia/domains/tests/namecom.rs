#![cfg(feature = "registrar")]
mod support;
use serde_json::{Value, json};
use support::Server;
use utopia_domains::registrar::*;

fn fixture() -> (NameCom, Server) {
    let server = Server::default();
    let adapter = NameCom::new("user", "test").with_client(server.clone());
    (adapter, server)
}

#[tokio::test]
async fn changing_calls_never_retry() {
    let (a, s) = fixture();
    for _ in 0..6 {
        s.timeout();
    }
    let owner = Contact::default();
    let p = Purchase::new(&owner);
    let d = UpdateDetails { privacy: Some(true), ..Default::default() };
    let name = "example.org";
    for e in [
        a.purchase(name, p).await.unwrap_err(),
        a.renew(name, 1).await.unwrap_err(),
        a.transfer(name, "test", None, None).await.unwrap_err(),
        a.update_domain(name, d).await.unwrap_err(),
        a.update_nameservers(name, &[]).await.unwrap_err(),
        a.resend_verification("12").await.unwrap_err(),
    ] {
        assert!(matches!(e, Error::Unconfirmed { code: 0, .. }));
    }
    assert_eq!(s.take().len(), 6);
    for (code, body) in [
        (200, "{"),
        (200, "null"),
        (200, ""),
        (200, r#"{"order":[]}"#),
        (408, r#"{"message":"timeout"}"#),
        (502, r#"{"message":"bad gateway"}"#),
        (400, "{}"),
        (302, "{}"),
    ] {
        s.reply(code, body);
        assert!(matches!(a.renew(name, 1).await, Err(Error::Unconfirmed { .. })));
        assert_eq!(s.take().len(), 1);
    }
    s.reply(200, "{}");
    assert!(
        matches!(a.transfer(name,"test",None,None).await,Err(Error::Unconfirmed{order_id:Some(id),..}) if id.is_empty())
    );
    s.reply(400, r#"{"message":"Invalid value for email","details":"personal@example.org"}"#);
    let contact = Contact::default();
    let e = a.purchase(name, Purchase::new(&contact)).await.unwrap_err();
    assert!(matches!(e, Error::Failed { kind: Kind::InvalidContact, .. }));
    assert!(!format!("{e:?}").contains("personal"));
    s.reply(429, r#"{"message":"Rate limit exceeded"}"#);
    assert!(matches!(a.renew(name, 1).await, Err(Error::Failed { kind: Kind::RateLimit, .. })));
}

#[tokio::test]
async fn orders_and_privacy() {
    let (mut a, s) = fixture();
    a.default_nameservers = vec!["ns.example.org".into()];
    let contact = Contact { firstname: "A/B".into(), ..Default::default() };
    s.reply(201, r#"{"order":42}"#);
    s.reply(200, r#"{"order":"43"}"#);
    s.reply(200, r#"{"order":44,"domain":{"expireDate":"2030-01-02T03:04:05Z"}}"#);
    s.reply(200, r#"{"domainName":"example.org","privacyEnabled":false}"#);
    let domain = "example.org";
    assert_eq!(a.purchase(domain, Purchase::new(&contact)).await.unwrap(), "42");
    assert_eq!(a.transfer(domain, "test", Some(12.5), Some(&contact)).await.unwrap(), "43");
    // Refused before a request, so no reply is queued.
    let american = Contact { country: "US".into(), ..Default::default() };
    for registrant in [None, Some(&american)] {
        assert!(matches!(
            a.transfer("example.EU", "test", None, registrant).await,
            Err(Error::Failed { kind: Kind::InvalidContact, .. })
        ));
    }
    let austrian = Contact { country: "at".into(), ..Default::default() };
    a.validate_registrant("example.eu", Some(&austrian)).unwrap();
    assert_eq!(a.renew(domain, 2).await.unwrap().expires_at.unwrap().year(), 2030);
    assert!(a.update_domain(domain, UpdateDetails { privacy: Some(false), auto_renew: None }).await.unwrap());
    let r = s.take();
    assert_eq!(r[0].method(), "POST");
    assert_eq!(r[0].uri(), "https://api.name.com/core/v1/domains");
    assert_eq!(r[0].headers()["authorization"], "Basic dXNlcjp0ZXN0");
    assert_eq!(r[0].headers()["content-type"], "application/json");
    let body: Value = serde_json::from_slice(r[0].body()).unwrap();
    assert_eq!(body["domain"]["contacts"]["tech"]["firstName"], "A/B");
    assert_eq!(body["domain"]["nameservers"], json!(["ns.example.org"]));
    assert_eq!(body["domain"]["privacyEnabled"], true);
    let body: Value = serde_json::from_slice(r[1].body()).unwrap();
    assert_eq!(body["authCode"], "test");
    assert_eq!(body["purchasePrice"], 12.5);
    for role in ["registrant", "admin", "tech", "billing"] {
        assert_eq!(body["contacts"][role]["firstName"], "A/B");
    }
    assert_eq!(r[2].uri().path(), "/core/v1/domains/example.org:renew");
    assert_eq!(r[3].method(), "PATCH");
    assert_eq!(r[3].body().as_ref(), br#"{"privacyEnabled":false}"#);

    let records = r#"{"dnssec":[{"domainName":"example.org","keyTag":1,"algorithm":13,"digestType":2,"digest":"ab12"},{"domainName":"example.org","keyTag":2,"algorithm":8,"digestType":2,"digest":"CD34"}]}"#;
    let signer = DelegationSigner::new(1, 13, 2, "ab12");
    s.reply(200, records);
    assert_eq!(
        a.get_delegation_signers(domain).await.unwrap(),
        [signer.clone(), DelegationSigner::new(2, 8, 2, "CD34")]
    );
    s.reply(200, "{}");
    a.add_delegation_signer(domain, &signer).await.unwrap();
    let r = s.take();
    assert_eq!(format!("{} {}", r[1].method(), r[1].uri().path()), "POST /core/v1/domains/example.org/dnssec");
    assert_eq!(r[1].body().as_ref(), br#"{"keyTag":1,"algorithm":13,"digestType":2,"digest":"AB12"}"#);

    s.reply(200, records);
    s.reply(204, "");
    s.reply(204, "");
    a.remove_dnssec(domain).await.unwrap();
    let calls: Vec<_> = s.take().iter().map(|r| format!("{} {}", r.method(), r.uri().path())).collect();
    assert_eq!(
        calls,
        [
            "GET /core/v1/domains/example.org/dnssec",
            "DELETE /core/v1/domains/example.org/dnssec/AB12",
            "DELETE /core/v1/domains/example.org/dnssec/CD34",
        ]
    );
    s.timeout();
    assert!(matches!(
        a.remove_delegation_signer(domain, &signer).await,
        Err(Error::Unconfirmed { operation: "removeDelegationSigner", .. })
    ));
    s.reply(200, records);
    s.timeout();
    assert!(matches!(a.remove_dnssec(domain).await, Err(Error::Unconfirmed { operation: "removeDnssec", .. })));
}
#[tokio::test]
async fn verification_pages_and_resend() {
    let (a, s) = fixture();
    s.reply(200, r#"{"nextPage":2,"unverifiedContacts":[{},{"verificationId":5,"domains":["example.org",null]}]}"#);
    s.reply(200, r#"{"unverifiedContacts":[{"verificationId":"a/b"}]}"#);
    s.reply(200, r#"{"sent":true}"#);
    let v = a.get_unverified_contacts().await.unwrap();
    assert_eq!(v[0].id, "5");
    assert_eq!(v[0].domains, ["example.org"]);
    assert!(a.resend_verification(&v[1].id).await.unwrap());
    let r = s.take();
    assert_eq!(r[1].uri().query(), Some("perPage=1000&page=2"));
    assert_eq!(r[2].uri().path(), "/core/v1/contacts/verify/a%2Fb:resend");
    assert_eq!(r[2].body().as_ref(), b"{}");
}
#[tokio::test]
async fn availability_primes_minimum_term() {
    let (mut a, s) = fixture();
    a.cache = Cache::new(utopia_cache::Memory::new());
    s.reply(200,r#"{"results":[{"domainName":"example.ai","purchasable":true,"purchasePrice":100,"purchaseType":"aftermarket"}]}"#);
    s.reply(200, "{}");
    let mut names: Vec<_> = (0..50).map(|i| format!("d{i}.com")).collect();
    names.extend(["example.ai".into(), "example.ai".into()]);
    names.swap(0, 50);
    assert_eq!(a.available(&names).await.unwrap().len(), 51);
    assert!(a.has_purchase_quote("example.ai", 2).await.unwrap());
    assert!(!a.has_purchase_quote("example.ai", 1).await.unwrap());
    assert_eq!(
        a.get_price("example.ai", 2, Registration::New, 3600).await.unwrap(),
        Price { price: 100., premium: true }
    );
    assert_eq!(s.take().len(), 2);
}

#[tokio::test]
async fn purchase_quotes_are_checked_without_a_second_request() {
    let (mut a, s) = fixture();
    a.cache = Cache::new(utopia_cache::Memory::new());
    let amounts = [json!("12.50"), json!(""), json!(null), json!(0), json!(-1), json!("NaN"), json!("inf")];
    let names: Vec<_> = (0..amounts.len()).map(|i| format!("d{i}.com")).collect();
    let results: Vec<_> = names.iter().zip(amounts).map(|(name, amount)| {
        json!({"domainName": name, "purchasable": true, "purchasePrice": amount, "renewalPrice": 15})
    }).collect();
    s.reply(200, &json!({"results": results}).to_string());
    a.available(&names).await.unwrap();
    for (i, name) in names.iter().enumerate() {
        assert_eq!(a.has_purchase_quote(name, 1).await.unwrap(), i == 0);
    }
    assert_eq!(s.take().len(), 1);
}

#[tokio::test]
async fn php_availability_batches() {
    let (a, s) = fixture();
    for count in [1, 50] {
        let domains: Vec<_> = (1..=count).map(|i| format!("d{i}.example.org")).collect();
        s.reply(200, r#"{"results":[{"domainName":"d1.example.org","purchasable":true}]}"#);
        let result = a.available(&domains).await.unwrap();
        assert_eq!(result.len(), count);
        assert!(result["d1.example.org"]);
        assert_eq!(result.values().filter(|v| **v).count(), 1);
        let requests = s.take();
        assert_eq!(requests.len(), 1);
        let r = &requests[0];
        assert_eq!(r.method(), "POST");
        assert_eq!(r.uri(), "https://api.name.com/core/v1/domains:checkAvailability");
        let body = format!(r#"{{"domainNames":["{}"]}}"#, domains.join("\",\""));
        assert_eq!(r.body().as_ref(), body.as_bytes());
        assert_eq!(body.len(), if count == 1 { 34 } else { 908 });
    }
}

#[tokio::test]
async fn unsupported_cancellation_and_term_specific_prices() {
    let (mut a, s) = fixture();
    assert!(!a.cancel_purchase().await.unwrap());
    assert!(s.take().is_empty());
    a.cache = Cache::new(utopia_cache::Memory::new());
    s.reply(200, r#"{"purchasePrice":10,"renewalPrice":12,"transferPrice":8}"#);
    s.reply(200, r#"{"results":[{"domainName":"example.net","purchasable":true}]}"#);
    s.reply(200, r#"{"purchasePrice":50}"#);
    s.reply(200, r#"{"results":[{"domainName":"example.net","purchasable":true}]}"#);
    for (years, kind, expected) in [
        (1, Registration::New, 10.),
        (1, Registration::Renewal, 12.),
        (1, Registration::Transfer, 8.),
        (5, Registration::New, 50.),
        (1, Registration::New, 10.),
    ] {
        assert_eq!(a.get_price("example.net", years, kind, 3600).await.unwrap().price, expected);
        assert!(!a.has_purchase_quote("example.net", years).await.unwrap());
    }
    assert_eq!(s.take().len(), 4);
}
