#![cfg(feature = "registrar")]
mod support;
use support::Server;
use utopia_domains::registrar::*;

fn fixture() -> (OpenSrs, Server) {
    let s = Server::default();
    (OpenSrs::new("test-key", "test-user", "test-pass").with_client(s.clone()), s)
}
fn response(code: u16, success: u8, attrs: &str) -> String {
    format!(
        r#"<OPS_envelope><body><data_block><dt_assoc>
    <item key="response_code">{code}</item><item key="is_success">{success}</item>
    <item key="attributes"><dt_assoc>{attrs}</dt_assoc></item>
    </dt_assoc></data_block></body></OPS_envelope>"#
    )
}
#[tokio::test]
async fn php_registration_fixture() {
    let (a, s) = fixture();
    s.reply(200, &response(200, 1, "<item key='id'>123456</item>"));
    let c = Contact {
        firstname: "Test".into(),
        lastname: "Tester".into(),
        email: "testing@test.com".into(),
        phone: "+18031234567".into(),
        address1: "123 Main St".into(),
        city: "San Francisco".into(),
        state: "CA".into(),
        postalcode: "94105".into(),
        country: "US".into(),
        org: "Test Inc".into(),
        ..Default::default()
    };
    let p = Purchase { nameservers: &["ns1.systemdns.com".into(), "ns2.systemdns.com".into()], ..Purchase::new(&c) };
    assert_eq!(a.purchase("example.net", p).await.unwrap(), "123456");
    let requests = s.take();
    let r = &requests[0];
    assert_eq!(r.method(), "POST");
    assert_eq!(r.uri().authority().unwrap().as_str(), "horizon.opensrs.net:55443");
    assert_eq!(r.headers()["x-username"], "test-user");
    assert_eq!(r.headers()["content-type"], "text/xml");
    // OpenSRSTest::PLAIN_ENVELOPE and PHP's double MD5 for that envelope.
    assert_eq!(r.body().as_ref(), include_str!("support/register.xml").trim_end().as_bytes());
    assert_eq!(r.headers()["x-signature"], "62d07d1ca28605f80e93e4d226e2e939");
}

#[tokio::test]
async fn changes_need_complete_confirmation() {
    let (a, s) = fixture();
    let d = "example.net";
    for _ in 0..6 {
        s.timeout();
    }
    let c = Contact::default();
    for e in [
        a.purchase(d, Purchase::new(&c)).await.unwrap_err(),
        a.transfer(d, "test", None).await.unwrap_err(),
        a.renew(d, 2).await.unwrap_err(),
        a.update_domain(d, UpdateDetails { auto_renew: Some(true), privacy: None }).await.unwrap_err(),
        a.update_nameservers(d, &[]).await.unwrap_err(),
        a.cancel_purchase().await.unwrap_err(),
    ] {
        assert!(matches!(e, Error::Unconfirmed { .. }));
    }
    assert_eq!(s.take().len(), 6);
    let ok = response(200, 1, "<item key='order_id'>123</item>");
    for body in [
        ok.trim_end_matches("</OPS_envelope>").to_owned(),
        response(200, 0, "<item key='order_id'>123</item>"),
        response(200, 1, ""),
        response(200, 1, "<item key='order_id'>123</item><item key='order_id'>456</item>"),
        response(200, 1, "<item key='order_id'>123</item><item key='registration expiration date'>bad</item>"),
    ] {
        s.reply(200, &body);
        assert!(matches!(a.renew(d, 1).await, Err(Error::Unconfirmed { .. })));
        assert_eq!(s.take().len(), 1);
    }
    let incomplete = response(485, 0, "").replace(r#"<item key="is_success">0</item>"#, "");
    s.reply(200, &incomplete);
    assert!(matches!(a.transfer(d, "test", None).await, Err(Error::Unconfirmed { code: 485, .. })));
    assert_eq!(s.take().len(), 1);
    s.reply(200, &ok);
    assert_eq!(a.renew(d, 1).await.unwrap().order_id.as_deref(), Some("123"));
    s.reply(200, &response(485, 0, ""));
    assert!(matches!(
        a.transfer(d, "abc<&", None).await,
        Err(Error::Failed { kind: Kind::DomainTaken, code: 485, .. })
    ));
    let r = s.take();
    assert!(std::str::from_utf8(r[1].body()).unwrap().contains("<item key='auth_info'>abc&lt;&amp;</item>"));
}
#[tokio::test]
async fn update_and_read() {
    let (a, s) = fixture();
    let d = "example.net";
    assert!(a.update_domain(d, UpdateDetails { privacy: Some(true), auto_renew: None }).await.is_err());
    assert!(s.take().is_empty());
    let attrs = "<item key='details'><dt_assoc><item key='example.net'><dt_assoc><item key='is_success'>0</item></dt_assoc></item></dt_assoc></item>";
    s.reply(200, &response(200, 1, attrs));
    s.reply(200, &response(220, 0, ""));
    let details = UpdateDetails { auto_renew: Some(true), privacy: None };
    assert!(!a.update_domain(d, details).await.unwrap());
    assert!(a.update_domain(d, details).await.unwrap());
    s.reply(200, &response(200, 1, "<item key='domain_auth_info'>a&amp;b</item>"));
    assert_eq!(a.get_auth_code(d).await.unwrap(), "a&b");
    s.reply(200, &response(200, 1, "<item key='status'>pending_admin</item>"));
    assert_eq!(a.check_transfer_status(d).await.unwrap().status, Status::PendingAdmin);
    s.reply(200, &response(210, 1, ""));
    assert!(a.available(&[d.into(), d.into()]).await.unwrap()[d]);
}

#[tokio::test]
async fn quotes_are_isolated_by_term_and_order_type() {
    let (mut a, s) = fixture();
    a.cache = Cache::new(utopia_cache::Memory::new());
    let quotes = [(1, Registration::New, 10.), (5, Registration::New, 50.), (1, Registration::Renewal, 12.)];
    for (_, _, price) in quotes {
        s.reply(200, &response(200, 1, &format!("<item key='price'>{price}</item>")));
    }
    for _ in 0..2 {
        for (years, kind, expected) in quotes {
            assert_eq!(a.get_price("example.net", years, kind, 3600).await.unwrap().price, expected);
        }
    }
    assert_eq!(s.take().len(), 3);
}
