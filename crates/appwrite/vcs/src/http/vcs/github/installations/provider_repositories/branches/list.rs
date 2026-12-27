use crate::http::vcs::*;
use crate::provider::Provider;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Reply};
use serde::Serialize;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/github/installations/:installationId/providerRepositories/:providerRepositoryId/branches",
    namespace: "vcs",
    name: "listRepositoryBranches", sdk: "listRepositoryBranches",
    scopes: &["vcs.read"], groups: GROUPS, labels: installations::LABELS,
    summary: "List repository branches",
    description: "/docs/references/vcs/list-repository-branches.md",
    group: "repositories", auth: &["Admin"],
    params: Branches, responses: &[ok!("branchList")],
    serve: Ready(action),
);

use appwrite_core::{Error, ErrorType};

#[derive(Serialize)]
struct Branch {
    name: String,
}

#[derive(Serialize)]
struct BranchList {
    total: usize,
    branches: Vec<Branch>,
}

async fn action(ctx: &mut ActionContext<'_>, params: Branches) -> Result<Reply> {
    let provider = Provider::load(ctx, &params.installation_id).await?;
    let (owner, name) = provider.repository(&params.provider_repository_id).await?;
    let rows = provider.branches(&owner, &name, &params.search).await?;
    let total = if params.total { rows.len() } else { 0 };
    let page = params.queries;
    let (start, length) = if let Some((cursor, after)) = page.cursor {
        let index = rows.iter().position(|row| row.to_json().as_str() == Some(cursor.as_str())).ok_or_else(|| {
            Error::with_message(
                ErrorType::GeneralCursorNotFound,
                format!("Branch '{cursor}' for the 'cursor' value not found."),
            )
        })?;
        if after {
            (page.offset.saturating_add(index + 1), page.limit)
        } else {
            let start = index.saturating_sub(page.limit);
            (start, index - start)
        }
    } else {
        (page.offset, page.limit)
    };
    let branches = rows
        .into_iter()
        .skip(start)
        .take(length)
        .map(|row| Branch { name: installations::text(&row.to_json()) })
        .collect();
    Ok(ctx.ok(&BranchList { total, branches }))
}
