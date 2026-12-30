//! What making a deployment the active one changes outside its function or site.

use appwrite_core::Result;
use appwrite_core::bus::events::RuleUpdated;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ActionContext;
use futures_util::TryStreamExt;
use utopia_database::{Document, PermissionType, Query, Value};

/// Points the domains that follow the active deployment of `resource` at `deployment`, then
/// announces each. `kind` is `function` or `site`.
pub async fn point_rules(
    context: &mut ActionContext<'_>,
    kind: &str,
    resource: &Document,
    deployment: &Document,
) -> Result<()> {
    // A template's deployment keeps its resolved ref, tags included, in `providerBranch`: that
    // must not repoint a rule pinned to a real branch.
    let branch = deployment.string_or_empty("providerBranch");
    let mut branches = vec![String::new()];
    if !branch.is_empty() && !matches!(deployment.string_or_empty("installationId").as_str(), "" | "0") {
        branches.push(branch);
    }

    let db = context.platform_db()?;
    let mut queries = vec![
        Query::equal("trigger", ["manual"]),
        Query::equal("type", ["deployment"]),
        Query::equal("deploymentResourceType", [kind]),
        Query::equal("deploymentResourceInternalId", [resource.sequence_text()]),
        Query::equal("deploymentVcsProviderBranch", branches),
        Query::equal("projectInternalId", [context.project().sequence.as_str()]),
    ];
    if kind == "function" {
        queries.push(Query::select(["$id", "$sequence"]));
    }
    let update = async {
        let mut updated = Vec::new();
        let mut rules = db.cursor("rules", queries, 25, PermissionType::Read).await?;
        while let Some(rule) = rules.try_next().await? {
            let mut fields = Document::empty();
            fields.put("deploymentId", Value::from(deployment.id()));
            fields.put("deploymentInternalId", Value::from(deployment.sequence_text().as_str()));
            updated.push(db.update_document("rules", rule.id(), fields).await?);
        }
        Ok::<_, utopia_database::Error>(updated)
    };
    let updated = db.authorization().skip(update).await?;

    for rule in updated {
        context.dispatch(&RuleUpdated { rule }).await;
    }
    Ok(())
}
