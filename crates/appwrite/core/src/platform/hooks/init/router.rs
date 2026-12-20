//! The router (PHP: `app/controllers/general.php`, `router()`, which the `api` and `web` groups'
//! init hook and `Http::options()` call for a host that is not one of the platform's): a custom
//! domain's rule decides whether the request is the API's.
//!
//! A platform hostname, or an [`internal`] request (straight from a container on the Docker network
//! to `_APP_MIGRATION_HOST` or the `_APP_JOBS_ENDPOINT` host), is the platform's: no router
//! ([`serves`]). The same host through the proxy is routed as any other.
//!
//! [`lookup`] reads the rule of the request's host as PHP does (`rules` by the MD5 of the domain
//! with `_APP_RULES_FORMAT=md5`, a cached `getDocument` both processes share; else by `domain`)
//! and drops a contested one. A rule of any type but `api` (a function or site's `deployment`, a
//! `redirect`, or one PHP fails on) is PHP's to serve, as is a request that overrides its host
//! (`appwrite-hostname`, `X-Appwrite-Hostname`): [`declined`] names it, and the request is sent
//! to PHP whole ([`crate::fallback`]) before any hook could refuse it differently.
//!
//! [`route`] runs where PHP's hook runs `router()`, once the project, user and key are resolved:
//! the refusals of a reserved domain, a fallback domain more than one level deep, an unknown host
//! (router protection) and a project whose `proxy` service is off, each with PHP's error page,
//! and the rule's project's access time.

use std::sync::Arc;

use serde_json::Value;
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document};
use utopia_http::Request;

use crate::database::Project;
use crate::database::documents::{Attributes, sequence_text};
use crate::platform::State;
use crate::platform::context::Context;
use crate::platform::hooks::error::Cta;
use crate::platform::hooks::init::auth::access::stamp_project;
use crate::platform::hooks::init::request::internal;
use crate::platform::hooks::resources::hostnames;
use crate::unported::Reason;
use crate::{Error, ErrorType, Result};

/// `RULE_STATUS_VERIFIED`.
const VERIFIED: &str = "verified";
/// `RULE_OWNER_APPWRITE`.
const OWNER_APPWRITE: &str = "Appwrite";
/// `ProxyAction::OWNERSHIP_TYPE`.
const OWNERSHIP_TYPE: &str = "TXT";

const RULE_NOT_FOUND: &str = "This domain is not connected to any Appwrite resources. Visit domains tab under function/site settings to configure it.";

/// The host a request came in on, as the router sees it.
#[derive(Debug, Clone)]
pub(in crate::platform) enum Host {
    /// One of the platform's hostnames: no router.
    Platform,
    /// Any other host, with its rule: empty when there is none or it is contested.
    Custom { host: String, rule: Document },
}

/// Why the router has PHP serve a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Declined {
    /// A function or site domain (`deployment`): PHP executes it.
    Deployment,
    /// A `redirect` domain.
    Redirect,
    /// A rule of a type the router does not know, which PHP fails on.
    RuleType,
    /// The request overrides its host (`previewHostname`), which only PHP resolves.
    PreviewHostname,
}

impl Declined {
    const ALL: [Declined; 4] =
        [Declined::Deployment, Declined::Redirect, Declined::RuleType, Declined::PreviewHostname];

    /// Whether `reason` is the name of one of these.
    pub fn names(reason: &str) -> bool {
        Self::ALL.into_iter().any(|declined| declined.name() == reason)
    }
}

impl Reason for Declined {
    fn name(self) -> &'static str {
        match self {
            Declined::Deployment => "domainDeployment",
            Declined::Redirect => "domainRedirect",
            Declined::RuleType => "domainRuleType",
            Declined::PreviewHostname => "previewHostname",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Declined::Deployment => "Function and site domains are served by the PHP API.",
            Declined::Redirect => "Redirect domains are served by the PHP API.",
            Declined::RuleType => "This domain's rule is served by the PHP API.",
            Declined::PreviewHostname => "A hostname override is served by the PHP API.",
        }
    }
}

/// Whether the request may be served as another host (`previewHostname`): it names one (the
/// `appwrite-hostname` query parameter, else `X-Appwrite-Hostname`, `empty()` values aside) and
/// PHP may grant it, in development or to an API key issued for that host. Whether the key's
/// grant holds is PHP's to decide: a request that carries a key is PHP's whole.
pub(in crate::platform) fn overrides_host(request: &Request, development: bool) -> bool {
    let named = match request.query_value("appwrite-hostname") {
        Some(host) => host.to_owned(),
        None => request.header_line("x-appwrite-hostname").unwrap_or_default(),
    };
    if named.is_empty() || named == "0" {
        return false;
    }
    development || request.header_line("x-appwrite-key").is_some_and(|key| !key.is_empty())
}

/// Whether the platform serves `request` to `hostname` ([`serves`]) with the edition's hostnames
/// ([`State::platform_hostnames`]): the router leaves it alone.
pub(in crate::platform) fn is_platform(state: &State, request: &Request, hostname: &str) -> bool {
    serves(&state.platform_hostnames(), &state.config.internal_hosts, request, hostname)
}

/// Whether `hostname` is one of `platform`, or `request` is [`internal`] to one of `internal_hosts`.
fn serves(platform: &[String], internal_hosts: &[String], request: &Request, hostname: &str) -> bool {
    platform.iter().any(|platform| platform == hostname) || internal(request, internal_hosts)
}

/// The rule of the request's `host` (`router()`'s lookup), dropped when contested: none for a
/// request the platform serves (`platform`, [`is_platform`]).
pub(in crate::platform) async fn lookup(
    state: &State,
    platform_db: &Database,
    host: String,
    platform: bool,
) -> Result<Host> {
    if platform {
        return Ok(Host::Platform);
    }
    let rule = hostnames::rule_document(state, platform_db, Some(&host)).await?;
    let rule = if contested(&rule) { Document::default() } else { rule };
    Ok(Host::Custom { host, rule })
}

/// A rule not verified, not Appwrite's, that another project contested (`ProxyAction::isContested`:
/// one of its DNS records is a required `TXT` ownership proof). The router serves it as no rule.
fn contested(rule: &Document) -> bool {
    if rule.string_or_empty("status") == VERIFIED || rule.string_or_empty("owner") == OWNER_APPWRITE {
        return false;
    }
    let sequence = sequence_text(rule);
    if sequence.is_empty() || sequence == "0" {
        return false;
    }
    rule.documents("records").unwrap_or_default().iter().any(|record| {
        record.string("type").as_deref() == Some(OWNERSHIP_TYPE) && record.boolean("required") == Some(true)
    })
}

/// Why PHP serves the request, if it does: a host override PHP may grant, or a rule of any type
/// but `api`.
pub(in crate::platform) fn declined(request: &Request, host: &Host, development: bool) -> Option<Declined> {
    if overrides_host(request, development) {
        return Some(Declined::PreviewHostname);
    }
    let Host::Custom { rule, .. } = host else { return None };
    rule_declined(rule)
}

/// Why PHP serves a host whose rule is `rule`, if it does: any type but `api`.
fn rule_declined(rule: &Document) -> Option<Declined> {
    if rule.is_empty() {
        return None;
    }
    match rule.string_or_empty("type").as_str() {
        "api" => None,
        "deployment" => Some(Declined::Deployment),
        "redirect" => Some(Declined::Redirect),
        _ => Some(Declined::RuleType),
    }
}

/// `router()` for a host Rust serves as the API: its refusals, each with the error page
/// whatever the client (`view: $errorView`), and the rule's project's access time. `Ok` when
/// the request goes on as the API.
pub(in crate::platform) async fn route(context: &mut Context, platform_db: &Database, host: &Host) -> Result<()> {
    let Host::Custom { host, rule } = host else { return Ok(()) };
    let state = context.state.clone();
    let config = &state.config;
    let platform = state.platform_hostnames();
    let domains = Domains {
        appwrite: &config.appwrite_domains,
        functions_fallback: &config.functions_fallback_domains,
        platform: &platform,
        protection: config.router_protection,
        console_url: config.platform.get("consoleUrl").and_then(Value::as_str).unwrap_or_default(),
    };
    if let Some(Refusal { error, ctas }) = domains.refusal(host, rule) {
        context.error_view = Some(ctas);
        return Err(error);
    }
    if rule.is_empty() {
        // Act as the API.
        return Ok(());
    }

    let project = rule_project(&state, platform_db, &rule.string_or_empty("projectId")).await?;
    if let Some(project) = &project {
        stamp_project(&state, project, Timestamp::now(), context.scope());
        if proxy_disabled(&project.services) {
            context.error_view = Some(Vec::new());
            return Err(Error::new(ErrorType::GeneralServiceDisabled));
        }
    }

    // Only `api` rules get here ([`declined`]); the ACME challenge path is served as the API for
    // any rule, which an `api` one is anyway.
    match rule_declined(rule) {
        None => Ok(()),
        Some(reason) => Err(crate::unported::refuse(context, reason)),
    }
}

/// What the router's refusals read of the configuration.
struct Domains<'a> {
    /// `_APP_DOMAIN_FUNCTIONS_FALLBACK`, `_APP_DOMAIN_FUNCTIONS` and `_APP_DOMAIN_SITES`: the deny list.
    appwrite: &'a [String],
    /// `_APP_DOMAIN_FUNCTIONS_FALLBACK`.
    functions_fallback: &'a [String],
    /// `$platform['hostnames']`.
    platform: &'a [String],
    /// `_APP_OPTIONS_ROUTER_PROTECTION=enabled`.
    protection: bool,
    /// `$platform['consoleUrl']`.
    console_url: &'a str,
}

/// A refusal of the router: the error, on the error page with its calls to action.
#[derive(Debug)]
struct Refusal {
    error: Error,
    ctas: Vec<Cta>,
}

impl Domains<'_> {
    /// The refusal of `host`, whose rule is `rule` (empty when none), that needs no project, in
    /// `router()`'s order.
    fn refusal(&self, host: &str, rule: &Document) -> Option<Refusal> {
        let refused =
            |kind, message: &'static str, ctas| Some(Refusal { error: Error::with_message(kind, message), ctas });
        // Reserved base domains are never served, even by a rule that claims one.
        if self.appwrite.iter().any(|domain| domain == host) {
            let message = "This domain cannot be used for security reasons. Please use any subdomain instead.";
            return refused(ErrorType::GeneralAccessForbidden, message, Vec::new());
        }
        // Fallback hosts are one level deep, so a rule saved before that limit cannot serve a
        // deeper one.
        if !rule.is_empty() && self.functions_fallback.iter().any(|fallback| deeper(host, fallback)) {
            return refused(ErrorType::RuleNotFound, RULE_NOT_FOUND, Vec::new());
        }
        if !rule.is_empty() {
            return None;
        }
        // `str_ends_with()`, without a dot: `xappwrite.global` is refused too.
        if self.appwrite.iter().any(|domain| host.ends_with(domain.as_str())) {
            let cta = Cta { label: "Start with this domain".to_owned(), url: self.console_url.to_owned() };
            return refused(ErrorType::RuleNotFound, RULE_NOT_FOUND, vec![cta]);
        }
        if self.protection && !self.platform.iter().any(|platform| platform == host) {
            let message = "Router protection does not allow accessing Appwrite over this domain. Please add it as custom domain to your project or disable _APP_OPTIONS_ROUTER_PROTECTION environment variable.";
            return refused(ErrorType::GeneralAccessForbidden, message, Vec::new());
        }
        None
    }
}

/// The project a rule belongs to, as `getDocument('projects', $projectId)` reads it: none for an
/// empty ID or the console's, which has no document.
async fn rule_project(state: &State, platform_db: &Database, id: &str) -> Result<Option<Arc<Project>>> {
    if id.is_empty() || id == Project::CONSOLE {
        return Ok(None);
    }
    state.projects.get(platform_db, id).await
}

/// `$host` is more than one level below the fallback domain `fallback`.
fn deeper(host: &str, fallback: &str) -> bool {
    host.strip_suffix(fallback).and_then(|rest| rest.strip_suffix('.')).is_some_and(|label| label.contains('.'))
}

/// The project's `proxy` service is set, and off (`array_key_exists('proxy', $services)` and
/// `!$status`: PHP's falsy values).
fn proxy_disabled(services: &Value) -> bool {
    let Some(status) = services.as_object().and_then(|services| services.get("proxy")) else { return false };
    match status {
        Value::Null => true,
        Value::Bool(on) => !on,
        Value::Number(number) => number.as_f64() == Some(0.0),
        Value::String(text) => text.is_empty() || text == "0",
        Value::Array(items) => items.is_empty(),
        Value::Object(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use utopia_database::Document;

    use super::*;

    /// A document as PHP decodes `attributes`' JSON (nested objects as arrays).
    fn rule(attributes: serde_json::Value) -> Document {
        let json = serde_json::to_vec(&attributes).expect("JSON");
        let decoded = php_std::json::decode_ext::<utopia_database::value::Ext>(
            &json,
            Some(true),
            php_std::json::DEFAULT_DEPTH,
            php_std::json::Flags::NONE,
        );
        let Ok(utopia_database::Value::Array(data)) = decoded else { panic!("an object") };
        Document::new(data).expect("a rule")
    }

    #[test]
    fn only_a_required_ownership_record_contests_an_unverified_rule() {
        let record = json!({"$id": "r1", "type": "TXT", "required": true});
        let base = |status: &str, owner: &str, records: serde_json::Value| {
            rule(json!({"$id": "a", "$sequence": "7", "status": status, "owner": owner, "records": records}))
        };
        assert!(contested(&base("verifying", "", json!([record.clone()]))));
        assert!(!contested(&base("verified", "", json!([record.clone()]))));
        assert!(!contested(&base("verifying", "Appwrite", json!([record.clone()]))));
        assert!(!contested(&base("verifying", "", json!([{"$id": "r2", "type": "TXT", "required": false}]))));
        assert!(!contested(&base("verifying", "", json!([{"$id": "r3", "type": "CNAME", "required": true}]))));
        assert!(!contested(&base("verifying", "", json!([]))));
        // A rule never stored (no sequence) is never contested.
        assert!(!contested(&rule(json!({"$id": "b", "status": "verifying", "records": [record]}))));
    }

    #[test]
    fn a_fallback_domain_serves_one_level_only() {
        assert!(!deeper("abc.appwrite.global", "appwrite.global"));
        assert!(deeper("a.b.appwrite.global", "appwrite.global"));
        assert!(!deeper("appwrite.global", "appwrite.global"));
        assert!(!deeper("xappwrite.global", "appwrite.global"));
        assert!(!deeper("api.example.com", "appwrite.global"));
    }

    #[test]
    fn proxy_is_disabled_only_when_set_and_falsy() {
        assert!(!proxy_disabled(&json!({})));
        assert!(!proxy_disabled(&json!([])));
        assert!(!proxy_disabled(&json!({"proxy": true})));
        assert!(!proxy_disabled(&json!({"account": false})));
        assert!(proxy_disabled(&json!({"proxy": false})));
        assert!(proxy_disabled(&json!({"proxy": null})));
        assert!(proxy_disabled(&json!({"proxy": 0})));
        assert!(proxy_disabled(&json!({"proxy": "0"})));
    }

    fn domains<'a>(platform: &'a [String], protection: bool) -> Domains<'a> {
        static APPWRITE: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
            ["appwrite.global", "fra.appwrite.run", "appwrite.network"].map(str::to_owned).to_vec()
        });
        static FALLBACK: std::sync::LazyLock<Vec<String>> =
            std::sync::LazyLock::new(|| vec!["appwrite.global".to_owned()]);
        Domains {
            appwrite: APPWRITE.as_slice(),
            functions_fallback: FALLBACK.as_slice(),
            platform,
            protection,
            console_url: "https://cloud.appwrite.io/console",
        }
    }

    fn api_rule() -> Document {
        rule(json!({"$id": "a", "$sequence": "7", "domain": "api.example.com", "type": "api", "status": "verified"}))
    }

    /// The refusal's type, status, message and calls to action.
    fn refused(refusal: Option<Refusal>) -> Option<(&'static str, u16, String, Vec<String>)> {
        refusal.map(|Refusal { error, ctas }| {
            (error.kind.name(), error.status(), error.message.into_owned(), ctas.into_iter().map(|c| c.url).collect())
        })
    }

    #[test]
    fn a_reserved_base_domain_is_refused_even_with_a_rule() {
        let platform = vec!["cloud.appwrite.io".to_owned()];
        let expected = Some((
            "general_access_forbidden",
            401,
            "This domain cannot be used for security reasons. Please use any subdomain instead.".to_owned(),
            Vec::new(),
        ));
        assert_eq!(refused(domains(&platform, false).refusal("appwrite.global", &Document::default())), expected);
        assert_eq!(refused(domains(&platform, false).refusal("appwrite.global", &api_rule())), expected);
    }

    #[test]
    fn a_rule_deeper_than_a_fallback_domain_is_not_found() {
        let platform = Vec::new();
        let refusal = refused(domains(&platform, false).refusal("a.b.appwrite.global", &api_rule()));
        assert_eq!(refusal, Some(("rule_not_found", 404, RULE_NOT_FOUND.to_owned(), Vec::new())));
        assert!(domains(&platform, false).refusal("b.appwrite.global", &api_rule()).is_none());
    }

    #[test]
    fn an_appwrite_domain_without_a_rule_offers_the_console() {
        let platform = Vec::new();
        for host in ["missing.appwrite.global", "site.appwrite.network", "xappwrite.network"] {
            let refusal = refused(domains(&platform, false).refusal(host, &Document::default()));
            let cta = vec!["https://cloud.appwrite.io/console".to_owned()];
            assert_eq!(refusal, Some(("rule_not_found", 404, RULE_NOT_FOUND.to_owned(), cta)), "{host}");
        }
    }

    #[test]
    fn router_protection_refuses_a_host_without_a_rule() {
        let platform = vec!["cloud.appwrite.io".to_owned()];
        let refusal = refused(domains(&platform, true).refusal("unknown.example.com", &Document::default()));
        let (kind, status, message, ctas) = refusal.expect("refused");
        assert_eq!((kind, status, ctas.len()), ("general_access_forbidden", 401, 0));
        assert!(message.starts_with("Router protection does not allow accessing Appwrite over this domain."));
        // Off, the host is served as the API; on, a rule's or a platform host still is.
        assert!(domains(&platform, false).refusal("unknown.example.com", &Document::default()).is_none());
        assert!(domains(&platform, true).refusal("api.example.com", &api_rule()).is_none());
        assert!(domains(&platform, true).refusal("cloud.appwrite.io", &Document::default()).is_none());
    }

    /// The platform's hostnames with `_APP_MIGRATION_HOST=appwrite`, as CE configures them.
    fn platform_with_migration_host() -> Vec<String> {
        let env = |name: &str| match name {
            "_APP_DOMAIN" => Some("cloud.appwrite.io".to_owned()),
            "_APP_MIGRATION_HOST" => Some("appwrite".to_owned()),
            _ => None,
        };
        crate::config::hostnames(&env)
    }

    fn sent_to(host: &str, headers: &[(&str, &str)]) -> Request {
        let headers: Vec<(&str, &str)> = [("host", host)].into_iter().chain(headers.iter().copied()).collect();
        Request::new("POST", "/v1/jobs/event", headers, bytes::Bytes::new())
    }

    const PROXIED: (&str, &str) = ("x-forwarded-proto", "http");

    #[test]
    fn a_proxied_request_to_an_internal_host_is_refused() {
        let platform = platform_with_migration_host();
        let internal_hosts = ["appwrite".to_owned()];
        assert!(serves(&platform, &internal_hosts, &sent_to("appwrite", &[]), "appwrite"));
        assert!(serves(&platform, &internal_hosts, &sent_to("cloud.appwrite.io", &[PROXIED]), "cloud.appwrite.io"));
        assert!(
            !serves(&platform, &internal_hosts, &sent_to("appwrite", &[PROXIED]), "appwrite"),
            "through the proxy, the migration host is not the platform's"
        );
        let (kind, status, _, _) =
            refused(domains(&platform, true).refusal("appwrite", &Document::default())).expect("refused");
        assert_eq!((kind, status), ("general_access_forbidden", 401));
        assert!(
            domains(&platform, true).refusal("appwrite.global", &Document::default()).is_some(),
            "a reserved domain is refused"
        );
    }

    #[test]
    fn a_proxied_request_to_the_jobs_endpoint_host_is_refused() {
        let platform = platform_with_migration_host();
        let internal_hosts = ["appwrite".to_owned(), "jobs".to_owned()];
        assert!(serves(&platform, &internal_hosts, &sent_to("jobs:8080", &[]), "jobs"));
        assert!(!serves(&platform, &internal_hosts, &sent_to("jobs:8080", &[PROXIED]), "jobs"));
        let (kind, status, _, _) =
            refused(domains(&platform, true).refusal("jobs", &Document::default())).expect("refused");
        assert_eq!((kind, status), ("general_access_forbidden", 401));
    }

    fn request(target: &str, headers: &[(&str, &str)]) -> Request {
        let headers: Vec<(&str, &str)> =
            [("host", "api.example.com")].into_iter().chain(headers.iter().copied()).collect();
        Request::new("POST", target, headers, bytes::Bytes::new())
    }

    fn custom(rule: Document) -> Host {
        Host::Custom { host: "api.example.com".to_owned(), rule }
    }

    #[test]
    fn php_serves_every_rule_but_an_api_one() {
        let typed =
            |kind: &str| custom(rule(json!({"$id": "a", "$sequence": "7", "domain": "api.example.com", "type": kind})));
        let plain = request("/v1/users", &[]);
        assert_eq!(declined_in(&plain, &typed("api")), None);
        assert_eq!(declined_in(&plain, &custom(Document::default())), None);
        assert_eq!(declined_in(&plain, &Host::Platform), None);
        assert_eq!(declined_in(&plain, &typed("deployment")), Some(Declined::Deployment));
        assert_eq!(declined_in(&plain, &typed("redirect")), Some(Declined::Redirect));
        assert_eq!(declined_in(&plain, &typed("")), Some(Declined::RuleType));
        assert_eq!(declined_in(&plain, &typed("proxy")), Some(Declined::RuleType));
    }

    fn declined_in(request: &Request, host: &Host) -> Option<Declined> {
        declined(request, host, false)
    }

    #[test]
    fn php_serves_a_request_that_overrides_its_host_when_it_may_be_granted() {
        let key = ("x-appwrite-key", "standard_abc");
        let overriding = request("/v1/users", &[("x-appwrite-hostname", "site.appwrite.network"), key]);
        assert_eq!(declined(&overriding, &Host::Platform, false), Some(Declined::PreviewHostname));
        let queried = request("/v1/users?appwrite-hostname=site.appwrite.network", &[key]);
        assert_eq!(declined(&queried, &Host::Platform, false), Some(Declined::PreviewHostname));
        // Without a key, only development grants it.
        let keyless = request("/v1/users", &[("x-appwrite-hostname", "site.appwrite.network")]);
        assert_eq!(declined(&keyless, &Host::Platform, false), None);
        assert_eq!(declined(&keyless, &Host::Platform, true), Some(Declined::PreviewHostname));
        // The query wins over the header, as `getQuery($key, $default)` reads it; `empty()` values
        // name no host.
        let emptied = request("/v1/users?appwrite-hostname=", &[("x-appwrite-hostname", "site.appwrite.network"), key]);
        assert_eq!(declined(&emptied, &Host::Platform, true), None);
        for value in ["", "0"] {
            let named = request("/v1/users", &[("x-appwrite-hostname", value), key]);
            assert_eq!(declined(&named, &Host::Platform, true), None, "{value:?}");
        }
    }
}
