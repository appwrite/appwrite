use appwrite_core::Result;
use appwrite_core::bus::events::{RuleCreated, RuleUpdated};
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::{Project, unique_id};
use appwrite_core::platform::ActionContext;
use futures_util::TryStreamExt;
use sha2::{Digest, Sha256};
use utopia_database::{Database, Document, Kind, PermissionType, Query, value};
use utopia_validators::domain;

use super::Resource;

pub async fn backfill(
    context: &mut ActionContext<'_>,
    kind: Resource,
    resource: &Document,
    deployment: &Document,
) -> Result<()> {
    let platform = context.platform_db()?;
    let queries = vec![
        Query::equal("type", ["deployment"]),
        Query::equal("trigger", ["manual"]),
        Query::equal("projectInternalId", [context.project().sequence.as_str()]),
        Query::equal("deploymentResourceType", [kind.singular()]),
        Query::equal("deploymentResourceInternalId", [resource.sequence_text()]),
        Query::equal("deploymentVcsProviderBranch", [""]),
        Query::equal("deploymentId", [""]),
    ];
    let update = async {
        let mut rows = platform.cursor("rules", queries, 25, PermissionType::Read).await?;
        let mut changed = Vec::new();
        while let Some(rule) = rows.try_next().await? {
            let fields = Document::from_pairs([
                ("deploymentId", deployment.id().into()),
                ("deploymentInternalId", deployment.sequence_text().as_str().into()),
            ])?;
            changed.push(platform.update_document("rules", rule.id(), fields).await?);
        }
        Ok::<_, utopia_database::Error>(changed)
    };
    for rule in platform.authorization().skip(update).await? {
        context.dispatch(&RuleUpdated { rule }).await;
    }
    Ok(())
}

pub async fn connected_preview(context: &mut ActionContext<'_>, site: &Document, deployment: &Document) -> Result<()> {
    let platform = context.platform_db()?;
    let suffix = context.config().platform["sitesDomain"].as_str().unwrap_or_default().to_owned();
    let branch = deployment.string_or_empty("providerBranch");
    let mut random = format!("{}.{suffix}", unique_id());
    let id = if context.config().rules_md5 { rule_id(&random) } else { unique_id() };
    create(context, site, deployment, &id, &random, &branch, false).await?;

    let commit = deployment.string_or_empty("providerCommitHash");
    if !commit.is_empty() {
        let owner = format!("{}:{}", context.project().id, site.id());
        let hash = format!("{:x}", Sha256::digest(owner));
        let short = String::from_utf8_lossy(&commit.as_bytes()[..commit.len().min(16)]);
        random = format!("commit-{short}-{}.{suffix}", &hash[..16]).to_ascii_lowercase();
        let id = rule_id(&random);
        create(context, site, deployment, &id, &random, &branch, true).await?;
    }
    if !branch.is_empty()
        && let Some(domain) = branch_domain(&platform, context.project(), site, &branch, &suffix).await?
    {
        let id = rule_id(&domain);
        create(context, site, deployment, &id, &domain, &branch, true).await?;
    }
    Ok(())
}

async fn create(
    context: &mut ActionContext<'_>,
    site: &Document,
    deployment: &Document,
    id: &str,
    domain: &str,
    branch: &str,
    ignore_duplicate: bool,
) -> Result<()> {
    let project = context.project();
    let rule = Document::from_pairs([
        ("$id", id.into()),
        ("projectId", project.id.as_str().into()),
        ("projectInternalId", project.sequence.as_str().into()),
        ("domain", domain.into()),
        ("trigger", "deployment".into()),
        ("type", "deployment".into()),
        ("deploymentId", deployment.id().into()),
        ("deploymentInternalId", deployment.sequence_text().as_str().into()),
        ("deploymentResourceType", "site".into()),
        ("deploymentResourceId", site.id().into()),
        ("deploymentResourceInternalId", site.sequence_text().as_str().into()),
        ("deploymentVcsProviderBranch", branch.into()),
        ("status", "verified".into()),
        ("certificateId", "".into()),
        ("search", format!("{id} {domain}").as_str().into()),
        ("owner", "Appwrite".into()),
        ("region", project.region.as_str().into()),
    ])?;
    let platform = context.platform_db()?;
    match platform.authorization().skip(platform.create_document("rules", rule)).await {
        Ok(rule) => context.dispatch(&RuleCreated { rule }).await,
        Err(error) if ignore_duplicate && error.is_a(Kind::Duplicate) => {}
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

async fn branch_domain(
    platform: &Database,
    project: &Project,
    site: &Document,
    branch: &str,
    suffix: &str,
) -> Result<Option<String>> {
    let bytes = branch.as_bytes();
    let (prefix, rest) = bytes.split_at(bytes.len().min(16));
    let mut sanitized = String::new();
    for &byte in prefix {
        if byte.is_ascii_alphanumeric() || byte == b'-' {
            sanitized.push(char::from(byte));
        } else if !sanitized.is_empty() && !sanitized.ends_with('-') {
            sanitized.push('-');
        }
    }
    let mut prefix = sanitized.trim_matches('-').to_owned();
    if !rest.is_empty() {
        let hash = format!("{:x}", Sha256::digest(rest));
        prefix.push('-');
        prefix.push_str(&hash[..7]);
    }
    let inputs = [
        (format!("{}{}", site.id(), project.id), 7),
        (format!("{}:{}", project.id, site.id()), 16),
        (format!("{}:{}:{branch}", project.id, site.id()), 16),
    ];
    let [old, previous, current] = inputs.map(|(key, length)| {
        let hash = format!("{:x}", Sha256::digest(key));
        format!("branch-{prefix}-{}.{suffix}", &hash[..length]).to_ascii_lowercase()
    });
    if [&old, &previous, &current].iter().any(|name| !domain(name.as_bytes(), true)) {
        tracing::warn!("Skipping an invalid branch preview domain");
        return Ok(None);
    }
    for candidate in [old, previous] {
        let rule = platform
            .authorization()
            .skip(platform.get_document("rules", &rule_id(&candidate), Vec::new(), false))
            .await?;
        if !rule.is_empty()
            && rule.get("projectInternalId").map(value::to_text).as_deref() == Some(project.sequence.as_str())
            && rule.get("deploymentResourceInternalId").map(value::to_text).as_deref()
                == Some(site.sequence_text().as_str())
            && rule.string_or_empty("deploymentResourceType") == "site"
            && rule.string_or_empty("deploymentVcsProviderBranch") == branch
        {
            return Ok(Some(candidate));
        }
    }
    Ok(Some(current))
}

fn rule_id(domain: &str) -> String {
    String::from_utf8_lossy(&php_std::string::md5_hex(domain.as_bytes())).into_owned()
}
