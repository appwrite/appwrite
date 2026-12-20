//! The `allowedHostnames` and `allowedSchemes` resources, and the `rule`
//! resource that adds a custom domain to them (PHP:
//! `app/init/resources/request.php`, `$context->set('allowedHostnames'`;
//! hooks.json `resource-hostnames`).

use http::Method;
use utopia_database::{Database, Document, Query};
use utopia_http::Request;

use crate::database::Project;
use crate::database::documents::Attributes;
use crate::platform::State;
use crate::{Result, network};

/// The custom domain rule the request comes from (the `rule` resource).
#[derive(Debug, Clone)]
pub struct Rule {
    pub domain: String,
    /// The rule belongs to a trusted console project
    /// (`_APP_CONSOLE_TRUSTED_PROJECTS`).
    pub trusted: bool,
}

/// The `allowedHostnames` resource. Admin mode carries the console session,
/// so only console hosts may use it: no platform hostnames, and a rule only
/// of a trusted console project.
pub(in crate::platform) fn allowed_hostnames(
    ctx_state: &State,
    project: &Project,
    project_found: bool,
    request: &Request,
    rule: Option<&Rule>,
    admin: bool,
) -> Vec<String> {
    let mut allowed = reserved(&ctx_state.platform_hostnames(), &ctx_state.config.internal_hosts);
    let console_host = network::url_host(&ctx_state.config.console_url);
    // The console session reaches loopback pages only when the console itself runs there.
    if project.is_console() || admin {
        let console_hosts = [ctx_state.config.console_domain.as_str(), console_host.as_deref().unwrap_or("")];
        allowed = network::console_hostnames(allowed, &console_hosts);
    }
    if let Some(host) = console_host {
        allowed.push(host);
    }
    if project_found && !project.is_console() && !project.id.is_empty() && !admin {
        allowed.extend(network::platform_hostnames(&project.platforms));
    }
    if request.method() == Method::OPTIONS {
        let origin = request.header("origin").filter(|o| !o.is_empty()).or_else(|| request.header("referer"));
        if let Some(host) = origin.and_then(network::url_host) {
            allowed.push(host);
        }
    }
    if let Some(rule) = rule.filter(|r| !r.domain.is_empty() && (!admin || r.trusted)) {
        allowed.push(rule.domain.clone());
    }
    let mut unique: Vec<String> = Vec::with_capacity(allowed.len());
    for h in allowed {
        if !unique.contains(&h) {
            unique.push(h);
        }
    }
    unique
}

/// PHP's `PlatformHosts::reserved()`: the platform's hostnames and its internal hosts, unique.
fn reserved(platform: &[String], internal_hosts: &[String]) -> Vec<String> {
    let mut hosts: Vec<String> = Vec::with_capacity(platform.len() + internal_hosts.len());
    for host in platform.iter().chain(internal_hosts) {
        if !hosts.contains(host) {
            hosts.push(host.clone());
        }
    }
    hosts
}

/// The `allowedSchemes` resource: the console's schemes, and for a project
/// outside admin mode `exp`, its callback scheme and its platforms' schemes.
pub(in crate::platform) fn allowed_schemes(
    state: &State,
    project: &Project,
    project_found: bool,
    admin: bool,
) -> Vec<String> {
    let mut schemes = state.config.console_schemas.clone();
    if project_found && !project.is_console() && !admin {
        schemes.push("exp".to_owned());
        schemes.push(state.hooks.project_names(project).callback_scheme);
        schemes.extend(network::platform_schemes(&project.platforms));
    }
    let mut unique: Vec<String> = Vec::with_capacity(schemes.len());
    for s in schemes {
        if !unique.contains(&s) {
            unique.push(s);
        }
    }
    unique
}

/// The host of the request's origin, else its referer: the domain [`rule_document`] looks up.
pub(in crate::platform) fn origin_domain(request: &Request) -> Option<String> {
    let source = request.header("origin").and_then(network::url_host).filter(|h| !h.is_empty());
    source.or_else(|| request.header("referer").and_then(network::url_host)).filter(|h| !h.is_empty())
}

/// The rule stored for `domain`, empty when there is none (or no domain). It needs no project,
/// so it may be read while the project is resolved.
pub(in crate::platform) async fn rule_document(
    state: &State,
    platform_db: &Database,
    domain: Option<&str>,
) -> Result<Document> {
    let Some(domain) = domain else {
        return Ok(Document::default());
    };
    let authorization = platform_db.authorization();
    Ok(if state.config.rules_md5 {
        use md5::{Digest, Md5};
        let id = hex::encode(Md5::digest(domain.as_bytes()));
        authorization.skip(platform_db.get_document("rules", &id, Vec::new(), false)).await?
    } else {
        authorization.skip(platform_db.find_one("rules", vec![Query::equal("domain", [domain])])).await?
    })
}

/// PHP's `rule` resource, of the rule [`rule_document`] read for the request's origin (or
/// referer): the custom domain rule when it serves `project` or a trusted project.
pub(in crate::platform) fn rule_for(state: &State, project: &Project, rule: &Document) -> Option<Rule> {
    if rule.is_empty() {
        return None;
    }
    // A project without a sequence (the console's) matches no rule.
    let permits = !project.sequence.is_empty() && rule.string_or_empty("projectInternalId") == project.sequence;
    let rule_project = rule.string_or_empty("projectId");
    let trusted = !rule_project.is_empty() && state.config.console_trusted_projects.contains(&rule_project);
    if !permits && !trusted {
        return None;
    }
    Some(Rule { domain: rule.string_or_empty("domain"), trusted })
}

#[cfg(test)]
mod tests {
    use super::reserved;

    #[test]
    fn the_internal_hosts_are_reserved() {
        let platform = ["appwrite.example.com".to_owned(), "localhost".to_owned()];
        let internal_hosts = ["appwrite".to_owned(), "appwrite-jobs".to_owned(), "localhost".to_owned()];
        assert_eq!(
            reserved(&platform, &internal_hosts),
            ["appwrite.example.com", "localhost", "appwrite", "appwrite-jobs"],
            "the migration and jobs hosts stay allowed origins and redirects, once each"
        );
    }
}
