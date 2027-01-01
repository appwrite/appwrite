use appwrite_core::Result;
use appwrite_core::database::Project;
use appwrite_core::database::documents::Attributes;
use futures_util::TryStreamExt;
use sha2::{Digest, Sha256};
use utopia_database::{Database, Document, Kind, PermissionType, Query};
use utopia_validators::domain;

use crate::state::resource_type;

pub struct Change {
    pub rule: Document,
    pub created: bool,
}

pub async fn point(
    platform: &Database,
    project: &Project,
    resource: &Document,
    deployment: &Document,
    branches: Vec<String>,
) -> Result<Vec<Change>> {
    let kind = if resource_type(deployment) == "sites" { "site" } else { "function" };
    let queries = vec![
        Query::equal("type", ["deployment"]),
        Query::equal("trigger", ["manual"]),
        Query::equal("projectInternalId", [project.sequence.as_str()]),
        Query::equal("deploymentResourceInternalId", [resource.sequence_text()]),
        Query::equal("deploymentResourceType", [kind]),
        Query::equal("deploymentVcsProviderBranch", branches),
    ];
    let mut rules = platform.cursor("rules", queries, 25, PermissionType::Read).await?;
    let mut changes = Vec::new();
    while let Some(rule) = rules.try_next().await? {
        changes.push(update(platform, rule.id(), deployment).await?);
    }
    Ok(changes)
}

pub async fn preview(
    platform: &Database,
    project: &Project,
    site: &Document,
    deployment: &Document,
    branch: &str,
    sites_domain: &str,
) -> Result<Option<Change>> {
    let prefix = branch_prefix(branch);
    let inputs = [
        (format!("{}{}", site.id(), project.id), 7),
        (format!("{}:{}", project.id, site.id()), 16),
        (format!("{}:{}:{branch}", project.id, site.id()), 16),
    ];
    let [old, previous, current] = inputs.map(|(key, length)| {
        let hash = format!("{:x}", Sha256::digest(key));
        format!("branch-{prefix}-{}.{sites_domain}", &hash[..length]).to_ascii_lowercase()
    });
    let candidates = [&old, &previous, &current];
    if candidates.iter().any(|candidate| !domain(candidate.as_bytes(), true)) {
        tracing::warn!("Skipping an invalid branch preview domain");
        return Ok(None);
    }
    for candidate in [&old, &previous] {
        let id = rule_id(candidate);
        let rule = platform.get_document("rules", &id, Vec::new(), false).await?;
        if owns(&rule, project, site, branch) {
            return Ok(Some(update(platform, &id, deployment).await?));
        }
    }

    let id = rule_id(&current);
    let search = format!("{id} {current}");
    let rule = Document::from_pairs([
        ("$id", id.as_str().into()),
        ("projectId", project.id.as_str().into()),
        ("projectInternalId", project.sequence.as_str().into()),
        ("domain", current.as_str().into()),
        ("type", "deployment".into()),
        ("trigger", "deployment".into()),
        ("deploymentId", deployment.id().into()),
        ("deploymentInternalId", deployment.sequence_text().as_str().into()),
        ("deploymentResourceType", "site".into()),
        ("deploymentResourceId", site.id().into()),
        ("deploymentResourceInternalId", site.sequence_text().as_str().into()),
        ("deploymentVcsProviderBranch", branch.into()),
        ("status", "verified".into()),
        ("certificateId", "".into()),
        ("search", search.as_str().into()),
        ("owner", "Appwrite".into()),
        ("region", project.region.as_str().into()),
    ])?;
    match platform.create_document("rules", rule).await {
        Ok(rule) => Ok(Some(Change { rule, created: true })),
        Err(error) if error.is_a(Kind::Duplicate) => {
            let rule = platform.get_document("rules", &id, Vec::new(), false).await?;
            if owns(&rule, project, site, branch) {
                Ok(Some(update(platform, &id, deployment).await?))
            } else {
                tracing::warn!("Skipping a branch preview domain owned by another resource");
                Ok(None)
            }
        }
        Err(error) => Err(error.into()),
    }
}

fn owns(rule: &Document, project: &Project, site: &Document, branch: &str) -> bool {
    !rule.is_empty()
        && text(rule, "projectInternalId") == project.sequence
        && rule.string_or_empty("deploymentResourceType") == "site"
        && text(rule, "deploymentResourceInternalId") == site.sequence_text()
        && rule.string_or_empty("deploymentVcsProviderBranch") == branch
}

fn text(rule: &Document, name: &str) -> String {
    rule.get(name).map(utopia_database::value::to_text).unwrap_or_default()
}

async fn update(platform: &Database, id: &str, deployment: &Document) -> Result<Change> {
    let fields = Document::from_pairs([
        ("deploymentId", deployment.id().into()),
        ("deploymentInternalId", deployment.sequence_text().as_str().into()),
    ])?;
    Ok(Change { rule: platform.update_document("rules", id, fields).await?, created: false })
}

fn rule_id(domain: &str) -> String {
    String::from_utf8_lossy(&php_std::string::md5_hex(domain.as_bytes())).into_owned()
}

fn branch_prefix(branch: &str) -> String {
    let (first, rest) = branch.as_bytes().split_at(branch.len().min(16));
    let mut prefix = String::new();
    for &byte in first {
        if byte.is_ascii_alphanumeric() || byte == b'-' {
            prefix.push(char::from(byte));
        } else if !prefix.is_empty() && !prefix.ends_with('-') {
            prefix.push('-');
        }
    }
    let mut prefix = prefix.trim_matches('-').to_owned();
    if !rest.is_empty() {
        let hash = format!("{:x}", Sha256::digest(rest));
        prefix.push('-');
        prefix.push_str(&hash[..7]);
    }
    prefix
}
