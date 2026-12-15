use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use utopia_balancer::{Balancer as Options, First};
use utopia_cdn::aws::Signature;
use utopia_cdn::cache::{
    Adapter as CacheAdapter, Balancer, Cache, CloudFront as CacheCloudFront, Cloudflare as CacheCloudflare,
    Fastly as CacheFastly,
};
use utopia_cdn::certificates::{
    Certificates, CloudFront as CertCloudFront, Cloudflare as CertCloudflare, Fastly as CertFastly, FastlyTls,
    Provider as CertProvider, Proxy, Status, ValidationToken,
};
use utopia_cdn::{CdnOption, Error, domain};
use utopia_client::adapter::{BoxFuture, ChunkSink, ResponseHook, TransportConfig};
use utopia_client::{Adapter as HttpAdapter, Bytes, HeaderMap, Request, Response, StatusCode};

#[derive(Debug, Clone)]
struct RecordedRequest {
    method: String,
    uri: String,
    headers: HeaderMap,
    body: String,
}

type MockResponse = Result<Response<Bytes>, utopia_client::Error>;

#[derive(Debug, Clone)]
struct MockClient {
    recorded: Arc<Mutex<Vec<RecordedRequest>>>,
    responses: Arc<Mutex<VecDeque<MockResponse>>>,
}

impl MockClient {
    fn new(responses: Vec<MockResponse>) -> Self {
        Self { recorded: Arc::new(Mutex::new(Vec::new())), responses: Arc::new(Mutex::new(responses.into())) }
    }

    fn json(status: u16, body: &str) -> MockResponse {
        Ok(Response::builder()
            .status(StatusCode::from_u16(status).unwrap())
            .header("content-type", "application/json")
            .body(Bytes::copy_from_slice(body.as_bytes()))
            .unwrap())
    }

    fn xml(status: u16, body: &str, etag: Option<&str>) -> MockResponse {
        let mut builder =
            Response::builder().status(StatusCode::from_u16(status).unwrap()).header("content-type", "application/xml");
        if let Some(etag) = etag {
            builder = builder.header("etag", etag);
        }
        Ok(builder.body(Bytes::copy_from_slice(body.as_bytes())).unwrap())
    }

    fn empty(status: u16) -> MockResponse {
        Ok(Response::builder().status(StatusCode::from_u16(status).unwrap()).body(Bytes::new()).unwrap())
    }

    fn requests(&self) -> Vec<RecordedRequest> {
        self.recorded.lock().unwrap().clone()
    }
}

impl HttpAdapter for MockClient {
    fn send(
        &self,
        request: Request<Bytes>,
        _timeout: Option<Duration>,
    ) -> BoxFuture<'_, Result<Response<Bytes>, utopia_client::Error>> {
        self.recorded.lock().unwrap().push(RecordedRequest {
            method: request.method().as_str().to_owned(),
            uri: request.uri().to_string(),
            headers: request.headers().clone(),
            body: String::from_utf8_lossy(request.body()).into_owned(),
        });
        let next = self
            .responses
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Err(utopia_client::Error::Connection("unexpected request in MockClient".into())));
        Box::pin(async move { next })
    }

    fn stream<'a, 'b>(
        &'a self,
        _request: Request<Bytes>,
        _timeout: Option<Duration>,
        _on_response: Option<ResponseHook<'b>>,
        _sink: ChunkSink<'b>,
    ) -> BoxFuture<'b, Result<Response<Bytes>, utopia_client::Error>>
    where
        'a: 'b,
    {
        Box::pin(async { Err(utopia_client::Error::InvalidRequest("streaming unused in tests".into())) })
    }

    fn with_config(&self, _config: TransportConfig) -> Arc<dyn HttpAdapter> {
        Arc::new(self.clone())
    }
}

#[test]
fn domain_validation_folds_case_and_rejects_non_hostnames() {
    assert_eq!(domain::validate("Shop.Example.COM").unwrap(), "shop.example.com");
    assert!(matches!(domain::validate("already.lower.com").unwrap(), std::borrow::Cow::Borrowed("already.lower.com")));

    for bad in [
        "",
        "https://example.com",
        "example.com:443",
        "example.com/path",
        "example.com/",
        "branch/feat.appwrite.network",
        "bad host.com",
    ] {
        assert!(matches!(domain::validate(bad), Err(Error::InvalidArgument(_))), "expected error for {bad:?}");
    }
}

#[test]
fn path_validation_rejects_missing_slash_and_dot_segments() {
    assert!(domain::validate_paths(&["/", "/index.html", "/assets/app.js?v=.."]).is_ok());
    assert!(domain::validate_paths(&["/a/b#../c"]).is_ok());

    for bad in ["index.html", "", "/.", "/..", "/a/./b", "/a/../b", "/a/%2e/b", "/a/%2E%2e/b"] {
        assert!(matches!(domain::validate_paths(&[bad]), Err(Error::InvalidArgument(_))), "expected error for {bad:?}");
    }
}

#[test]
fn aws_sigv4_uses_the_utc_day_and_folds_header_whitespace() {
    let signer = Signature::new("example", "fixture", None);
    let sign = |at, value: &str| {
        let request = Request::post("https://example.amazonaws.com/")
            .header("x-amz-meta-name", value)
            .body(Bytes::new())
            .unwrap();
        signer.sign(request, "ses", "us-east-1", Some(at)).unwrap()
    };
    for (time, date) in [(1_704_067_199, "20231231"), (1_704_067_200, "20240101")] {
        let signed = sign(time, "one two");
        let auth = &signed.headers()["authorization"];
        assert!(auth.to_str().unwrap().contains(&format!("/{date}/us-east-1/")));
        assert_eq!(auth, sign(time, " one  \ttwo ").headers().get("authorization").unwrap());
    }
}

#[test]
fn aws_sigv4_signs_canonical_vector_and_handles_default_port_and_session_token() {
    let signer = Signature::new("AKIDEXAMPLE", "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY", None);

    let req = Request::get("https://example.amazonaws.com/").body(Bytes::new()).unwrap();
    let signed = signer.sign(req, "service", "us-east-1", Some(1_440_938_160)).unwrap();
    assert_eq!(signed.headers()["x-amz-date"], "20150830T123600Z");
    assert_eq!(
        signed.headers()["authorization"],
        "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/service/aws4_request, SignedHeaders=host;x-amz-date, Signature=5fa00fa31553b73ebf1942676e86291e8372ff2a2260956d9b8aae1d763fbf31"
    );

    // Explicit default port :443 on https must produce the identical signature.
    let req_default_port = Request::get("https://example.amazonaws.com:443/").body(Bytes::new()).unwrap();
    let signed_default_port = signer.sign(req_default_port, "service", "us-east-1", Some(1_440_938_160)).unwrap();
    assert_eq!(signed_default_port.headers()["authorization"], signed.headers()["authorization"]);

    // Session token adds and signs x-amz-security-token and replaces prior Authorization.
    let signer_tok = Signature::new("AKIDEXAMPLE", "secret", Some("tok-123"));
    let req_tok = Request::post("https://example.amazonaws.com:8443/v1?b=2&a=1")
        .header("authorization", "stale")
        .header("content-type", "application/xml")
        .body(Bytes::from_static(b"<root/>"))
        .unwrap();
    let signed_tok = signer_tok.sign(req_tok, "cloudfront", "us-east-1", Some(1_440_938_160)).unwrap();
    assert_eq!(signed_tok.headers()["x-amz-security-token"], "tok-123");
    let auth = signed_tok.headers()["authorization"].to_str().unwrap();
    assert!(auth.contains("SignedHeaders=content-type;host;x-amz-date;x-amz-security-token"));
}

#[tokio::test]
async fn fastly_cache_purges_paths_domain_keys_and_zone() {
    let client = MockClient::new(vec![
        MockClient::json(200, r#"{"status":"ok"}"#),
        MockClient::json(200, r#"{"status":"ok"}"#),
        MockClient::json(200, r#"{"status":"ok"}"#),
        MockClient::json(200, r#"{"status":"ok"}"#),
    ]);
    let adapter = CacheFastly::new("tok", "domain-")
        .with_service_id("svc-1")
        .with_soft_purge(true)
        .with_api_base("https://fastly.test")
        .with_client(client.clone());

    adapter.purge_paths("Example.COM", &["/a b".into()]).await.unwrap();
    adapter.purge_domain("Example.COM").await.unwrap();
    adapter.purge_keys(&["k1".into(), "k2".into()]).await.unwrap();
    adapter.purge_zone().await.unwrap();

    let reqs = client.requests();
    assert_eq!(reqs.len(), 4);
    assert_eq!(reqs[0].method, "POST");
    assert_eq!(reqs[0].uri, "https://fastly.test/purge/example.com/a%20b");
    assert_eq!(reqs[0].headers["fastly-key"], "tok");
    assert_eq!(reqs[0].headers["fastly-soft-purge"], "1");

    assert_eq!(reqs[1].uri, "https://fastly.test/service/svc-1/purge");
    assert_eq!(reqs[1].body, r#"{"surrogate_keys":["domain-example.com"]}"#);

    assert_eq!(reqs[2].uri, "https://fastly.test/service/svc-1/purge");
    assert_eq!(reqs[2].body, r#"{"surrogate_keys":["k1","k2"]}"#);

    assert_eq!(reqs[3].uri, "https://fastly.test/service/svc-1/purge_all");
}

#[tokio::test]
async fn fastly_cache_without_service_id_reports_unsupported_except_paths() {
    let client = MockClient::new(vec![MockClient::json(200, r#"{"status":"ok"}"#)]);
    let adapter = CacheFastly::new("tok", "domain-").with_client(client.clone());

    adapter.purge_paths("example.com", &["/ok".into()]).await.unwrap();
    assert!(matches!(adapter.purge_domain("example.com").await, Err(Error::UnsupportedOperation(_))));
    assert!(matches!(adapter.purge_keys(&["k1".into()]).await, Err(Error::UnsupportedOperation(_))));
    assert!(matches!(adapter.purge_zone().await, Err(Error::UnsupportedOperation(_))));
    // Empty keys succeeds without checking service_id or sending a request.
    adapter.purge_keys(&[]).await.unwrap();
    assert_eq!(client.requests().len(), 1);
}

#[tokio::test]
async fn cloudflare_cache_batches_and_checks_success_envelope() {
    let client = MockClient::new(vec![
        MockClient::json(200, r#"{"success":true}"#),
        MockClient::json(200, r#"{"success":true}"#),
        MockClient::json(200, r#"{"success":false,"errors":[{"message":"zone locked"}]}"#),
    ]);
    let adapter = CacheCloudflare::new("zone-1", "cf-tok").with_api_base("https://cf.test").with_client(client.clone());

    let paths: Vec<String> = (0..31).map(|i| format!("/p/{i}")).collect();
    adapter.purge_paths("Example.COM", &paths).await.unwrap();
    assert_eq!(client.requests().len(), 2);
    assert_eq!(client.requests()[0].uri, "https://cf.test/zones/zone-1/purge_cache");
    assert_eq!(client.requests()[0].headers["authorization"], "Bearer cf-tok");
    // Content-Type must be replaced, not duplicated.
    assert_eq!(client.requests()[0].headers.get_all("content-type").iter().count(), 1);

    let err = adapter.purge_domain("example.com").await.unwrap_err();
    assert!(matches!(err, Error::Runtime(ref msg) if msg.contains("zone locked")));
}

#[tokio::test]
async fn cloudfront_cache_purges_domain_and_retries_throttles_with_same_caller_reference() {
    let tenant_xml = r#"<?xml version="1.0"?><DistributionTenant><Id>dt_123</Id></DistributionTenant>"#;
    let throttle_xml = r#"<?xml version="1.0"?><ErrorResponse><Error><Code>Throttling</Code><Message>slow down</Message></Error></ErrorResponse>"#;
    let created_xml = r#"<?xml version="1.0"?><Invalidation><Id>inv_1</Id></Invalidation>"#;

    let client = MockClient::new(vec![
        MockClient::xml(200, tenant_xml, None),
        MockClient::xml(429, throttle_xml, None),
        MockClient::xml(201, created_xml, None),
    ]);
    let adapter = CacheCloudFront::new(
        "AKID",
        "SECRET",
        "domain-",
        None,
        None,
        client.clone(),
        Some("https://cf-aws.test"),
        Some(0),
    );

    adapter.purge_domain("Example.COM").await.unwrap();
    let reqs = client.requests();
    assert_eq!(reqs.len(), 3);
    assert_eq!(reqs[0].method, "GET");
    assert_eq!(reqs[0].uri, "https://cf-aws.test/2020-05-31/distribution-tenant?domain=example.com");
    assert!(reqs[0].headers["authorization"].to_str().unwrap().starts_with("AWS4-HMAC-SHA256 "));

    assert_eq!(reqs[1].method, "POST");
    assert_eq!(reqs[1].uri, "https://cf-aws.test/2020-05-31/distribution-tenant/dt_123/invalidation");
    assert!(reqs[1].body.contains("<Path>#domain-example.com</Path>"));
    // Retried batch must reuse the exact same CallerReference / body.
    assert_eq!(reqs[1].body, reqs[2].body);
}

#[tokio::test]
async fn cloudfront_cache_missing_tenant_is_noop_and_invalid_tag_is_rejected() {
    let not_found_xml =
        r#"<?xml version="1.0"?><ErrorResponse><Error><Code>EntityNotFound</Code></Error></ErrorResponse>"#;
    let client = MockClient::new(vec![MockClient::xml(404, not_found_xml, None)]);
    let adapter = CacheCloudFront::new("AKID", "SECRET", "domain-", Some("dt_1"), None, client.clone(), None, Some(0));

    adapter.purge_domain("missing.example.com").await.unwrap();
    assert_eq!(client.requests().len(), 1);

    assert!(matches!(adapter.purge_keys(&["bad,tag".into()]).await, Err(Error::InvalidArgument(_))));
}

#[tokio::test]
async fn balancer_fans_out_skips_unsupported_and_collects_failures() {
    let ok_client = MockClient::new(vec![MockClient::json(200, r#"{"success":true}"#)]);
    let fail_client = MockClient::new(vec![Err(utopia_client::Error::Timeout("timed out".into()))]);

    let mut options = Options::new(First);
    options
        // Edge option filtered out.
        .add_option(CdnOption::new(
            Arc::new(CacheFastly::new("tok", "d-").with_service_id("edge")),
            CdnOption::PROVIDER_FASTLY,
            true,
        ))
        // Fastly without service_id -> UnsupportedOperation on purge_domain, should be skipped.
        .add_option(CdnOption::new(Arc::new(CacheFastly::new("tok", "d-")), CdnOption::PROVIDER_FASTLY, false))
        // Cloudflare fails with timeout -> collected into Error::Purge without stopping next option.
        .add_option(CdnOption::new(
            Arc::new(CacheCloudflare::new("z1", "t1").with_client(fail_client)),
            CdnOption::PROVIDER_CLOUDFLARE,
            false,
        ))
        // Second Cloudflare still gets purged.
        .add_option(CdnOption::new(
            Arc::new(CacheCloudflare::new("z2", "t2").with_client(ok_client.clone())),
            CdnOption::PROVIDER_CLOUDFLARE,
            false,
        ))
        .add_filter(|o: &CdnOption| !o.is_edge());

    let cache = Cache::new(Balancer::new(options));
    let err = cache.purge_domain("example.com").await.unwrap_err();
    match err {
        Error::Purge { message, errors } => {
            assert!(message.contains("cloudflare"));
            assert_eq!(errors.len(), 1);
            assert!(errors[0].message().contains("timed out"));
        }
        other => panic!("expected Error::Purge, got {other:?}"),
    }
    assert_eq!(ok_client.requests().len(), 1);
}

#[tokio::test]
async fn cloudflare_certificates_issue_duplicate_and_delete() {
    let client = MockClient::new(vec![
        MockClient::json(409, r#"{"success":false,"errors":[{"code":1406,"message":"Duplicate custom hostname"}]}"#),
        MockClient::json(200, r#"{"success":true,"result":[{"id":"ch-1","hostname":"shop.example.com"}]}"#),
        MockClient::json(200, r#"{"success":true,"result":{"id":"ch-1"}}"#),
    ]);
    let provider = CertCloudflare::new("zone-1", "tok").with_api_base("https://cf.test").with_client(client.clone());

    assert_eq!(provider.issue_certificate("shop", "Shop.Example.com", None).await.unwrap(), None);
    assert!(provider.is_instant_generation("shop.example.com", None).await.unwrap());
    assert!(matches!(provider.certificate_status("shop.example.com", None).await, Err(Error::UnsupportedOperation(_))));
    provider.delete_certificate("shop.example.com", None).await.unwrap();

    let reqs = client.requests();
    assert_eq!(reqs.len(), 3);
    assert_eq!(reqs[0].method, "POST");
    assert_eq!(reqs[1].method, "GET");
    assert_eq!(reqs[1].uri, "https://cf.test/zones/zone-1/custom_hostnames?hostname=shop.example.com");
    assert_eq!(reqs[2].method, "DELETE");
    assert_eq!(reqs[2].uri, "https://cf.test/zones/zone-1/custom_hostnames/ch-1");
}

#[tokio::test]
async fn fastly_tls_sets_jsonapi_headers_and_returns_challenges_when_blocked() {
    let sub_response = r#"{
        "data": [{
            "id": "sub-1",
            "type": "tls_subscription",
            "attributes": {
                "state": "pending",
                "created_at": "2026-01-01T00:00:00Z"
            },
            "relationships": {
                "tls_domains": { "data": [{ "id": "shop.example.com", "type": "tls_domain" }] },
                "tls_authorizations": { "data": [{ "id": "auth-1", "type": "tls_authorization" }] }
            }
        }],
        "included": [{
            "id": "auth-1",
            "type": "tls_authorization",
            "attributes": {
                "state": "blocked",
                "challenges": [{
                    "type": "managed-dns",
                    "record_type": "CNAME",
                    "record_name": "_acme-challenge.shop.example.com",
                    "values": ["abc.fastly-validations.com"]
                }],
                "warnings": [{ "instructions": "existing TXT record" }]
            }
        }]
    }"#;

    let client = MockClient::new(vec![MockClient::json(200, sub_response)]);
    let tls = FastlyTls::new("tok", "cfg-1").with_api_base("https://fastly.test").with_client(client.clone());

    let err = tls.certificate_status("shop.example.com", None).await.unwrap_err();
    match err {
        Error::Certificate(blocked) => {
            assert!(blocked.is_blocked());
            assert_eq!(blocked.status, Status::Blocked);
            assert_eq!(blocked.challenges.len(), 1);
            assert_eq!(blocked.challenges[0].record_type, "CNAME");
            assert_eq!(blocked.challenges[0].record_name, "_acme-challenge.shop.example.com");
            assert_eq!(blocked.challenges[0].values, vec!["abc.fastly-validations.com"]);
            assert_eq!(blocked.warnings, vec!["existing TXT record"]);
        }
        other => panic!("expected Error::Certificate, got {other:?}"),
    }

    let req = &client.requests()[0];
    assert_eq!(req.headers.get_all("accept").iter().count(), 1);
    assert_eq!(req.headers["accept"], "application/vnd.api+json");
    assert_eq!(req.headers["content-type"], "application/vnd.api+json");
}

#[tokio::test]
async fn fastly_versionless_delete_removes_tls_subscription_before_domain() {
    // Regression test for commit eb6d87356c: Fastly refuses to delete a versionless
    // domain while a Fastly-managed TLS subscription still covers it.
    let domain_list = r#"{"data":[{"id":"dom-1","fqdn":"shop.example.com","service_id":"svc-1"}]}"#;
    let sub_list = r#"{"data":[{"id":"sub-1","type":"tls_subscription","attributes":{"state":"issued"},"relationships":{"tls_domains":{"data":[{"id":"shop.example.com","type":"tls_domain"}]}}}]}"#;

    let client = MockClient::new(vec![
        MockClient::json(200, domain_list),
        MockClient::json(200, sub_list),
        MockClient::empty(204), // DELETE /tls/subscriptions/sub-1
        MockClient::empty(204), // DELETE /domain-management/v1/domains/dom-1
    ]);
    let provider = CertFastly::new("tok", "svc-1").with_api_base("https://fastly.test").with_client(client.clone());

    provider.delete_certificate("shop.example.com", None).await.unwrap();

    let reqs = client.requests();
    assert_eq!(reqs.len(), 4);
    assert_eq!(reqs[2].method, "DELETE");
    assert_eq!(reqs[2].uri, "https://fastly.test/tls/subscriptions/sub-1?force=true");
    assert_eq!(reqs[3].method, "DELETE");
    assert_eq!(reqs[3].uri, "https://fastly.test/domain-management/v1/domains/dom-1");
}

#[tokio::test]
async fn fastly_versionless_delete_aborts_if_tls_delete_fails() {
    let domain_list = r#"{"data":[{"id":"dom-1","fqdn":"shop.example.com","service_id":"svc-1"}]}"#;
    let sub_list = r#"{"data":[{"id":"sub-1","type":"tls_subscription","attributes":{"state":"issued"},"relationships":{"tls_domains":{"data":[{"id":"shop.example.com","type":"tls_domain"}]}}}]}"#;

    let client = MockClient::new(vec![
        MockClient::json(200, domain_list),
        MockClient::json(200, sub_list),
        MockClient::json(500, r#"{"errors":[{"detail":"tls delete failed"}]}"#),
    ]);
    let provider = CertFastly::new("tok", "svc-1").with_api_base("https://fastly.test").with_client(client.clone());

    let err = provider.delete_certificate("shop.example.com", None).await.unwrap_err();
    assert!(matches!(err, Error::Runtime(_)));
    // Must not attempt DELETE /domain-management/v1/domains/dom-1 when TLS delete failed.
    assert_eq!(client.requests().len(), 3);
}

#[tokio::test]
async fn cloudfront_certificates_validation_tokens_and_disable_then_delete() {
    let tenant_enabled = r#"<?xml version="1.0"?>
        <DistributionTenant>
            <Id>dt_1</Id>
            <Name>shop.example.com</Name>
            <DistributionId>EDIST1</DistributionId>
            <Enabled>true</Enabled>
            <Domains><DomainResult><Domain>shop.example.com</Domain></DomainResult></Domains>
        </DistributionTenant>"#;
    let tenant_disabled = r#"<?xml version="1.0"?>
        <DistributionTenant>
            <Id>dt_1</Id>
            <Name>shop.example.com</Name>
            <DistributionId>EDIST1</DistributionId>
            <Enabled>false</Enabled>
            <Domains><DomainResult><Domain>shop.example.com</Domain></DomainResult></Domains>
        </DistributionTenant>"#;
    let managed_cert = r#"<?xml version="1.0"?>
        <ManagedCertificateDetails>
            <CertificateStatus>pending-validation</CertificateStatus>
            <ValidationTokenDetails>
                <ValidationTokenDetail>
                    <Domain>Shop.Example.com</Domain>
                    <RedirectFrom>http://shop.example.com/.well-known/a</RedirectFrom>
                    <RedirectTo>https://validation.aws/a</RedirectTo>
                </ValidationTokenDetail>
            </ValidationTokenDetails>
        </ManagedCertificateDetails>"#;

    let client = MockClient::new(vec![
        // validation_tokens()
        MockClient::xml(200, tenant_enabled, Some("ETAG1")),
        MockClient::xml(200, managed_cert, None),
        // delete_certificate()
        MockClient::xml(200, tenant_enabled, Some("ETAG1")),
        MockClient::xml(200, tenant_disabled, Some("ETAG2")),
        MockClient::empty(204),
    ]);
    let provider = CertCloudFront::new(
        "AKID",
        "SECRET",
        "EDIST1",
        None,
        None,
        &[],
        None,
        client.clone(),
        Some("https://cf-aws.test"),
    )
    .unwrap();

    let tokens = provider.validation_tokens("shop.example.com").await.unwrap();
    assert_eq!(
        tokens,
        vec![ValidationToken {
            domain: "shop.example.com".into(),
            from: "http://shop.example.com/.well-known/a".into(),
            to: "https://validation.aws/a".into(),
        }]
    );

    provider.delete_certificate("shop.example.com", None).await.unwrap();
    let reqs = client.requests();
    assert_eq!(reqs.len(), 5);
    assert_eq!(reqs[3].method, "PUT");
    assert_eq!(reqs[3].headers["if-match"], "ETAG1");
    assert!(reqs[3].body.contains("<Enabled>false</Enabled>"));
    assert_eq!(reqs[4].method, "DELETE");
    assert_eq!(reqs[4].headers["if-match"], "ETAG2");
}

#[tokio::test]
async fn proxy_routes_by_domain_and_domain_type() {
    let app_client = MockClient::new(vec![MockClient::json(201, r#"{"success":true}"#)]);
    let net_client = MockClient::new(vec![MockClient::json(201, r#"{"success":true}"#)]);
    let custom_client = MockClient::new(vec![MockClient::json(201, r#"{"success":true}"#)]);

    let proxy = Proxy::new(
        "App.Example.COM",
        Arc::new(CertCloudflare::new("z-app", "t").with_client(app_client.clone())),
        Arc::new(CertCloudflare::new("z-net", "t").with_client(net_client.clone())),
        vec![Arc::new(CertCloudflare::new("z-custom", "t").with_client(custom_client.clone()))],
    )
    .unwrap();

    let certs = Certificates::new(proxy);
    certs.issue_certificate("app", "app.example.com", None).await.unwrap();
    certs.issue_certificate("site", "my.sites.example.com", Some("site")).await.unwrap();
    certs.issue_certificate("custom", "shop.customer.com", None).await.unwrap();

    assert_eq!(app_client.requests().len(), 1);
    assert_eq!(net_client.requests().len(), 1);
    assert_eq!(custom_client.requests().len(), 1);
}

#[tokio::test]
async fn fastly_tls_validates_and_lowercases_domains_across_provider_methods() {
    let client = MockClient::new(vec![
        MockClient::json(200, r#"{"data":[]}"#),
        MockClient::json(201, r#"{"data":{"id":"sub-1","type":"tls_subscription","attributes":{"state":"pending"}}}"#),
        MockClient::json(200, r#"{"data":[]}"#),
        MockClient::json(200, r#"{"data":[]}"#),
        MockClient::json(200, r#"{"data":[]}"#),
        MockClient::json(200, r#"{"data":[]}"#),
    ]);
    let tls = FastlyTls::new("tok", "cfg-1").with_api_base("https://fastly.test").with_client(client.clone());

    for bad in ["https://shop.example.com", "shop.example.com/path", "shop.example.com:443", ""] {
        assert!(matches!(tls.issue_certificate("c", bad, None).await, Err(Error::InvalidArgument(_))));
        assert!(matches!(tls.is_instant_generation(bad, None).await, Err(Error::InvalidArgument(_))));
        assert!(matches!(tls.certificate_status(bad, None).await, Err(Error::InvalidArgument(_))));
        assert!(matches!(tls.certificate_expiry(bad, None).await, Err(Error::InvalidArgument(_))));
        assert!(matches!(tls.is_renew_required(bad, None).await, Err(Error::InvalidArgument(_))));
        assert!(matches!(tls.delete_certificate(bad, None).await, Err(Error::InvalidArgument(_))));
    }
    assert!(client.requests().is_empty(), "invalid domains must be rejected before any HTTP call");

    assert_eq!(tls.issue_certificate("c", "Shop.Example.COM", None).await.unwrap(), None);
    assert!(!tls.is_instant_generation("Shop.Example.COM", None).await.unwrap());
    assert_eq!(tls.certificate_status("Shop.Example.COM", None).await.unwrap(), Status::Unknown);
    assert_eq!(tls.certificate_expiry("Shop.Example.COM", None).await.unwrap(), None);
    assert!(tls.is_renew_required("Shop.Example.COM", None).await.unwrap());
    tls.delete_certificate("Shop.Example.COM", None).await.unwrap();

    let reqs = client.requests();
    assert_eq!(reqs.len(), 6);
    assert!(reqs[0].uri.contains("shop.example.com") && !reqs[0].uri.contains("Shop"));
    assert!(reqs[1].body.contains(r#""id":"shop.example.com""#));
    for req in &reqs[2..] {
        assert!(req.uri.contains("shop.example.com") && !req.uri.contains("Shop"));
    }
}

#[tokio::test]
async fn fastly_classic_delete_clones_removes_activates_polls_then_deletes_tls() {
    let client = MockClient::new(vec![
        // Domain record has no service_id -> classic path.
        MockClient::json(200, r#"{"data":[{"id":"domain_1","fqdn":"example.com"}]}"#),
        // Service details: active version 3 holds example.com.
        MockClient::json(200, r#"{"active_version":{"number":3,"domains":[{"name":"example.com"}]}}"#),
        // Clone version 3 -> 4.
        MockClient::json(200, r#"{"number":4}"#),
        // Delete domain from version 4.
        MockClient::json(200, r#"{}"#),
        // Activate version 4.
        MockClient::json(200, r#"{}"#),
        // Poll deployment: first inactive, second active.
        MockClient::json(200, r#"{"active":false}"#),
        MockClient::json(200, r#"{"active":true}"#),
        // Find TLS subscription, then force-delete it.
        MockClient::json(200, r#"{"data":[{"id":"sub_1","attributes":{"state":"issued"}}]}"#),
        MockClient::empty(204),
    ]);

    let provider = CertFastly::new("tok", "service_1")
        .with_api_base("https://fastly.test")
        .with_deployment_polling(2, 0)
        .unwrap()
        .with_client(client.clone());

    provider.delete_certificate("Example.COM", None).await.unwrap();

    let reqs = client.requests();
    assert_eq!(reqs.len(), 9);
    assert_eq!(reqs[1].method, "GET");
    assert_eq!(reqs[1].uri, "https://fastly.test/service/service_1/details");
    assert_eq!(reqs[2].method, "PUT");
    assert_eq!(reqs[2].uri, "https://fastly.test/service/service_1/version/3/clone");
    assert_eq!(reqs[3].method, "DELETE");
    assert_eq!(reqs[3].uri, "https://fastly.test/service/service_1/version/4/domain/example.com");
    assert_eq!(reqs[4].method, "PUT");
    assert_eq!(reqs[4].uri, "https://fastly.test/service/service_1/version/4/activate");
    assert_eq!(reqs[5].method, "GET");
    assert_eq!(reqs[5].uri, "https://fastly.test/service/service_1/version/4");
    assert_eq!(reqs[6].method, "GET");
    assert_eq!(reqs[6].uri, "https://fastly.test/service/service_1/version/4");
    assert_eq!(reqs[8].method, "DELETE");
    assert_eq!(reqs[8].uri, "https://fastly.test/tls/subscriptions/sub_1?force=true");
}

#[tokio::test]
async fn fastly_classic_delete_conflict_stops_before_activation_and_tls_deletion() {
    let client = MockClient::new(vec![
        MockClient::json(200, r#"{"data":[{"id":"domain_1","fqdn":"example.com"}]}"#),
        MockClient::json(200, r#"{"active_version":{"number":3,"domains":[{"name":"example.com"}]}}"#),
        MockClient::json(200, r#"{"number":4}"#),
        MockClient::json(409, r#"{"msg":"version is locked"}"#),
    ]);

    let provider = CertFastly::new("tok", "service_1")
        .with_api_base("https://fastly.test")
        .with_deployment_polling(2, 0)
        .unwrap()
        .with_client(client.clone());

    let err = provider.delete_certificate("example.com", None).await.unwrap_err();
    assert!(matches!(err, Error::Runtime(ref msg) if msg.contains("remove classic Fastly domain")));
    assert_eq!(client.requests().len(), 4);
}

#[tokio::test]
async fn fastly_classic_delete_owned_by_another_service_leaves_tls_untouched() {
    let client = MockClient::new(vec![
        MockClient::json(200, r#"{"data":[{"id":"domain_1","fqdn":"example.com"}]}"#),
        MockClient::json(200, r#"{"active_version":{"number":3,"domains":[{"name":"other.example.com"}]}}"#),
    ]);

    let provider = CertFastly::new("tok", "service_1").with_api_base("https://fastly.test").with_client(client.clone());

    provider.delete_certificate("example.com", None).await.unwrap();
    assert_eq!(client.requests().len(), 2);
}
