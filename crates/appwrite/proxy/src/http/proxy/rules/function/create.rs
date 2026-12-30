use super::target;
use crate::http::proxy::{AUTH, Branch, CREATE, GROUPS};
use crate::model::Rule;
use appwrite_core::bus::events::RuleCreated;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::params::{Input, Parameter, ProjectUid};
use appwrite_core::platform::{ActionContext, Audit, Context, Reply, Route};
use appwrite_core::unported::{self, Reason};
use appwrite_core::{Error, ErrorType, Result, params, route};
use serde_json::Value as Json;
use utopia_database::{Document, Kind, Query, Value};
use utopia_http::Method;

params! { Params {
    domain: param!("domain", OwnedDomain, "Domain name."),
    function_id: param!("functionId", ProjectUid, "ID of function to be executed."),
    branch: param!("branch", Branch, "Name of VCS branch to deploy changes automatically"),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/proxy/rules/function",
    namespace: "proxy", name: "createFunctionRule", sdk: "createFunctionRule",
    scopes: &["rules.write"], event: Some("rules.[ruleId].create"),
    audit: Some(Audit { event: "rule.create", resource: "rule/{response.$id}" }),
    groups: GROUPS, labels: CREATE,
    summary: "Create function rule",
    description: "Create a new proxy rule for executing Appwrite Function on custom domain.\n\nRule ID is automatically generated as MD5 hash of a rule domain for performance purposes.",
    group: "rules", auth: AUTH, params: Params, responses: &[(201, "proxyRule")],
    serve: Rust(action),
);

#[derive(Clone, Copy)]
struct Verification;

impl Reason for Verification {
    fn name(self) -> &'static str {
        "ruleVerification"
    }

    fn message(self) -> &'static str {
        "PHP handles domain verification, claims and certificates."
    }
}

/// A free name directly under one of Appwrite's own domains, which needs no DNS check. PHP
/// answers every other domain, the invalid ones included, so it is read before the other
/// parameters.
struct OwnedDomain;

impl Parameter for OwnedDomain {
    fn metadata(&self) -> Json {
        crate::http::proxy::Domain.metadata()
    }
}

impl Input for OwnedDomain {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let config = &context.state.config;
        let domain = context.request.params().get(name).and_then(Json::as_str).unwrap_or_default().to_owned();
        let served = directly_under(&domain, &config.appwrite_domains)
            && config.rule_domains.validate(&domain, &config.platform_hostnames()).is_ok();
        if served { Ok(domain) } else { Err(unported::refuse(context, Verification)) }
    }
}

/// Whether `domain` is one lowercase label below an owned domain, and not deeper below another.
/// The prefixes are reserved below the sites domains.
fn directly_under(domain: &str, owned: &[String]) -> bool {
    let mut labels =
        owned.iter().filter_map(|parent| domain.strip_suffix(parent.as_str())?.strip_suffix('.')).peekable();
    labels.peek().is_some()
        && labels.all(|label| {
            !label.is_empty()
                && label.bytes().all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-'))
                && !label.starts_with("commit-")
                && !label.starts_with("branch-")
        })
}

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { domain, function_id, branch } = params;
    // Self-hosted Appwrite issues a certificate for its own names too.
    if ctx.config().edition == "self-hosted" {
        return Err(ctx.refuse(Verification));
    }
    let db = ctx.db()?;
    let function = db.get_document("functions", &function_id, Vec::new(), false).await?;
    if function.is_empty() {
        return Err(Error::new(ErrorType::RuleResourceNotFound));
    }
    let deployment = target(&db, &function, &branch).await?;

    let platform = ctx.platform_db()?;
    let authorization = platform.authorization();
    // PHP decides whether a taken name is free for this project.
    if !authorization
        .skip(platform.find_one("rules", vec![Query::equal("domain", [domain.as_str()])]))
        .await?
        .is_empty()
    {
        return Err(ctx.refuse(Verification));
    }

    let id = if ctx.config().rules_md5 {
        String::from_utf8_lossy(&php_std::string::md5_hex(domain.as_bytes())).into_owned()
    } else {
        appwrite_core::database::unique_id()
    };
    let project = ctx.project();
    let mut rule = Document::empty();
    for (key, value) in [
        ("$id", id.as_str()),
        ("projectId", project.id.as_str()),
        ("projectInternalId", project.sequence.as_str()),
        ("domain", domain.as_str()),
        ("status", "verified"),
        ("type", "deployment"),
        ("trigger", "manual"),
        ("deploymentId", deployment.id()),
        ("deploymentInternalId", deployment.sequence_text().as_str()),
        ("deploymentResourceType", "function"),
        ("deploymentResourceId", function.id()),
        ("deploymentResourceInternalId", function.sequence_text().as_str()),
        ("deploymentVcsProviderBranch", branch.as_str()),
        ("certificateId", ""),
        ("search", format!("{id} {domain} {branch}").as_str()),
        ("owner", "Appwrite"),
        ("region", project.region.as_str()),
    ] {
        rule.put(key, Value::from(value));
    }

    ctx.commit();
    let rule = match authorization.skip(platform.create_document("rules", rule)).await {
        Ok(rule) => rule,
        Err(error) if error.is_a(Kind::Duplicate) => return Err(Error::new(ErrorType::RuleAlreadyExists)),
        Err(error) => return Err(error.into()),
    };
    ctx.dispatch(&RuleCreated { rule: rule.clone() }).await;
    ctx.event_param("ruleId", rule.id());
    let model = Rule::read(&rule, &Document::default(), ctx.rule_attributes())?;
    Ok(ctx.created(&model.render(ctx.render())))
}
