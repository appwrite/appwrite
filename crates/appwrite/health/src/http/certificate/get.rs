use std::net::IpAddr;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, Context, Group, Labels, Reply, Route};
use appwrite_core::unported::Reason;
use appwrite_core::{Error, ErrorType, Result, ok, params, route, shadow};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, RootCertStore};
use serde::Serialize;
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use utopia_client::{IpRange, PublicInternet};
use utopia_http::Method;
use utopia_smtp::{PublicHostname, RecursiveLookup};
use utopia_system::{env, env_or};
use utopia_validators::object::{AnyOf, Domain, Multiple, Type, Url, Validator};
use x509_parser::certificate::X509Certificate;
use x509_parser::prelude::FromDer;
use x509_parser::x509::X509Name;

/// PHP's `stream_socket_client()` timeout, for the connection and the handshake together.
const TIMEOUT: Duration = Duration::from_secs(30);

/// The domains PHP allows beside the public ones outside production (`registers.php`).
const DEVELOPMENT_DOMAINS: [&str; 2] = ["request-catcher-sms", "request-catcher-webhook"];

/// OpenSSL's short names of the attributes of a name, by object identifier.
const ATTRIBUTES: [(&str, &str); 18] = [
    ("2.5.4.3", "CN"),
    ("2.5.4.4", "SN"),
    ("2.5.4.5", "serialNumber"),
    ("2.5.4.6", "C"),
    ("2.5.4.7", "L"),
    ("2.5.4.8", "ST"),
    ("2.5.4.9", "street"),
    ("2.5.4.10", "O"),
    ("2.5.4.11", "OU"),
    ("2.5.4.12", "title"),
    ("2.5.4.15", "businessCategory"),
    ("2.5.4.17", "postalCode"),
    ("2.5.4.42", "GN"),
    ("1.2.840.113549.1.9.1", "emailAddress"),
    ("0.9.2342.19200300.100.1.25", "DC"),
    ("1.3.6.1.4.1.311.60.2.1.1", "jurisdictionL"),
    ("1.3.6.1.4.1.311.60.2.1.2", "jurisdictionST"),
    ("1.3.6.1.4.1.311.60.2.1.3", "jurisdictionC"),
];

/// OpenSSL's short names of the signature algorithms, by object identifier.
const SIGNATURES: [(&str, &str); 10] = [
    ("1.2.840.113549.1.1.5", "RSA-SHA1"),
    ("1.2.840.113549.1.1.10", "RSASSA-PSS"),
    ("1.2.840.113549.1.1.11", "RSA-SHA256"),
    ("1.2.840.113549.1.1.12", "RSA-SHA384"),
    ("1.2.840.113549.1.1.13", "RSA-SHA512"),
    ("1.2.840.10045.4.3.2", "ecdsa-with-SHA256"),
    ("1.2.840.10045.4.3.3", "ecdsa-with-SHA384"),
    ("1.2.840.10045.4.3.4", "ecdsa-with-SHA512"),
    ("1.3.101.112", "ED25519"),
    ("1.3.101.113", "ED448"),
];

const COMMON_NAME: &str = "CN";
const ORGANIZATION: &str = "O";

/// `Utopia\Domains\Validator\PublicDomain`.
struct PublicDomain {
    development: bool,
}

impl Validator for PublicDomain {
    fn description(&self) -> String {
        "Value must be a public domain".to_owned()
    }

    fn is_valid(&self, value: &Value) -> bool {
        let allowed: &[&str] = if self.development { &DEVELOPMENT_DOMAINS } else { &[] };
        value.as_str().is_some_and(|value| utopia_domains::validator::public_domain(value, allowed))
    }
}

/// `new Multiple([new AnyOf([new URL(), new Domain()]), new PublicDomain()], Multiple::TYPE_STRING)`.
struct Target;

impl Input for Target {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let address = AnyOf::new(vec![Box::new(Url::default()), Box::new(Domain::default())]);
        let public = PublicDomain { development: context.state.config.development };
        let validator = Multiple::with_type(vec![Box::new(address), Box::new(public)], Type::String);
        context.required_str(name, &validator)
    }
}

impl Parameter for Target {
    fn metadata(&self) -> Value {
        json!({"default": "", "validator": "Multiple", "example": "example.com"})
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HealthCertificate {
    name: String,
    #[serde(rename = "subjectSN")]
    subject_sn: String,
    issuer_organisation: String,
    valid_from: i64,
    valid_to: i64,
    #[serde(rename = "signatureTypeSN")]
    signature_type_sn: &'static str,
}

#[derive(Clone, Copy)]
struct ShadowCertificateProbe;

impl Reason for ShadowCertificateProbe {
    fn name(self) -> &'static str {
        "health-certificate-shadow"
    }

    fn message(self) -> &'static str {
        "Shadow requests cannot contact the named host."
    }
}

params! { Params {
    domain: param!("domain", Target, "Domain name"),
} }

pub(crate) const ROUTE: Route = route!(
    Method::GET, "/v1/health/certificate", namespace: "", name: "getCertificate", sdk: "",
    scopes: &["health.read"], groups: &[Group::Api, Group::Health], labels: Labels::NONE,
    summary: "Get the SSL certificate for a domain",
    description: "",
    group: "",
    auth: &[],
    params: Params, responses: &[ok!("healthCertificate")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    if ctx.is_shadow() || shadow::dry_run().is_some() {
        return Err(ctx.refuse(ShadowCertificateProbe));
    }

    let domain = host(params.domain);
    // The connection goes to the address just checked, so DNS cannot answer differently.
    let address = hostname()?
        .address(&domain)
        .await
        .map_err(|reason| Error::with_message(ErrorType::GeneralArgumentInvalid, reason))?;
    let unreachable =
        || Error::with_message(ErrorType::HealthInvalidHost, format!("Failed to connect to host {domain}."));
    let certificate = timeout(TIMEOUT, peer(address, &domain)).await.ok().flatten().ok_or_else(unreachable)?;
    let (_, certificate) = X509Certificate::from_der(&certificate).map_err(|_| {
        Error::with_message(ErrorType::HealthInvalidHost, format!("Failed to parse peer certificate for {domain}"))
    })?;

    let valid_to = certificate.validity().not_after.timestamp();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs() as i64);
    if valid_to < now {
        return Err(Error::new(ErrorType::HealthCertificateExpired));
    }

    Ok(ctx.ok(&HealthCertificate {
        name: line(certificate.subject()),
        subject_sn: attribute(certificate.subject(), COMMON_NAME),
        issuer_organisation: attribute(certificate.issuer(), ORGANIZATION),
        valid_from: certificate.validity().not_before.timestamp(),
        valid_to,
        signature_type_sn: short(&SIGNATURES, &certificate.signature_algorithm.algorithm.to_id_string())
            .unwrap_or("UNDEF"),
    }))
}

/// The host of a URL, or the value itself (`parse_url($domain, PHP_URL_HOST)` after
/// `FILTER_VALIDATE_URL`).
fn host(domain: String) -> String {
    if !php_std::filter::validate_url(domain.as_bytes(), 0, None).unwrap_or(false) {
        return domain;
    }
    php_std::url::parse_url(domain.as_bytes())
        .and_then(|url| url.host())
        .map(|host| String::from_utf8_lossy(&host).into_owned())
        .unwrap_or_default()
}

/// The `publicHostname` resource: public addresses, plus the ranges
/// `_APP_ALLOWED_INTERNAL_ADDRESSES` lists, looked up through `_APP_DNS_EXTERNAL` or `_APP_DNS`.
fn hostname() -> Result<&'static PublicHostname> {
    static HOSTNAME: OnceLock<std::result::Result<PublicHostname, String>> = OnceLock::new();
    let hostname = HOSTNAME.get_or_init(|| {
        let ranges = env_or("_APP_ALLOWED_INTERNAL_ADDRESSES", "");
        let allowed = list(&ranges)
            .map(|range| IpRange::parse(range).map_err(|error| error.to_string()))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let servers = env("_APP_DNS_EXTERNAL").or_else(|| env("_APP_DNS")).unwrap_or_else(|| "8.8.8.8".to_owned());
        let servers: Vec<&str> = list(&servers).collect();
        let lookup = RecursiveLookup::new(&servers).map_err(|error| error.to_string())?;
        Ok(PublicHostname::new(PublicInternet::with_allowed(allowed), lookup))
    });
    hostname.as_ref().map_err(|error| Error::internal(error.clone()))
}

fn list(value: &str) -> impl Iterator<Item = &str> {
    value.split(',').map(str::trim).filter(|entry| !entry.is_empty())
}

/// The certificate `domain` presents on port 443 of `address`, once its chain and name are
/// verified against the public roots, as PHP's stream verifies them. `None` when the host cannot
/// be reached or the verification fails.
async fn peer(address: IpAddr, domain: &str) -> Option<Vec<u8>> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .ok()?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(domain.to_owned()).ok()?;
    let stream = TcpStream::connect((address, 443)).await.ok()?;
    let stream = TlsConnector::from(Arc::new(config)).connect(name, stream).await.ok()?;
    let (_, connection) = stream.get_ref();
    connection.peer_certificates()?.first().map(|certificate| certificate.as_ref().to_vec())
}

fn short(names: &[(&str, &'static str)], identifier: &str) -> Option<&'static str> {
    names.iter().find(|(known, _)| *known == identifier).map(|(_, name)| *name)
}

/// OpenSSL's one-line form of a name: `/C=US/O=Example/CN=example.com`.
fn line(name: &X509Name<'_>) -> String {
    let mut line = String::new();
    for attribute in name.iter_attributes() {
        let identifier = attribute.attr_type().to_id_string();
        let key = short(&ATTRIBUTES, &identifier).map_or(identifier.clone(), str::to_owned);
        line.push('/');
        line.push_str(&key);
        line.push('=');
        line.push_str(attribute.as_str().unwrap_or_default());
    }
    line
}

/// The value of the attribute OpenSSL names `key`, or an empty string.
fn attribute(name: &X509Name<'_>, key: &str) -> String {
    name.iter_attributes()
        .find(|attribute| short(&ATTRIBUTES, &attribute.attr_type().to_id_string()) == Some(key))
        .and_then(|attribute| attribute.as_str().ok())
        .unwrap_or_default()
        .to_owned()
}
