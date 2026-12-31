pub mod create;
pub mod update;

use appwrite_core::Result;
use appwrite_core::database::documents::{Attributes, resource_internal_id};
use utopia_database::{Database, Document, Query};

/// The deployment a rule of `function` serves: the active one, or the newest ready build of
/// `branch`. Template deployments reuse the branch field, so only builds of an installation count.
async fn target(db: &Database, function: &Document, branch: &str) -> Result<Document> {
    if branch.is_empty() {
        return Ok(db
            .get_document("deployments", &function.string_or_empty("deploymentId"), Vec::new(), false)
            .await?);
    }
    let queries = vec![
        Query::equal("resourceType", ["functions"]),
        resource_internal_id(function),
        Query::equal("providerBranch", [branch]),
        Query::equal("status", ["ready"]),
        Query::is_not_null("installationId"),
        Query::not_equal("installationId", ""),
        Query::order_desc("$createdAt", None),
        Query::order_desc("$sequence", None),
    ];
    Ok(db.find_one("deployments", queries).await?)
}
