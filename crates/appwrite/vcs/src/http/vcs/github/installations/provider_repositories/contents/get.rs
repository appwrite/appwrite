use crate::http::vcs::*;
use crate::provider::{Provider, failure};
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Reply};
use serde::Serialize;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/github/installations/:installationId/providerRepositories/:providerRepositoryId/contents",
    namespace: "vcs",
    name: "getRepositoryContents", sdk: "getRepositoryContents",
    scopes: &["vcs.read"], groups: GROUPS, labels: installations::LABELS,
    summary: "Get files and directories of a VCS repository",
    description: "/docs/references/vcs/get-repository-contents.md",
    group: "repositories", auth: &["Admin"],
    params: Contents, responses: &[ok!("vcsContentList")],
    serve: Ready(action),
);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Content {
    size: i64,
    is_directory: bool,
    name: String,
}

#[derive(Serialize)]
struct ContentList {
    total: i64,
    contents: Vec<Content>,
}

async fn action(ctx: &mut ActionContext<'_>, params: Contents) -> Result<Reply> {
    let provider = Provider::load(ctx, &params.installation_id).await?;
    let (owner, name) = provider.repository(&params.provider_repository_id).await?;
    let files = provider
        .git()
        .list_repository_contents(&owner, &name, &params.provider_root_directory, &params.provider_reference)
        .await
        .map_err(failure)?;
    let contents = files
        .iter()
        .map(|file| {
            let file = file.to_json();
            Content {
                size: file["size"].as_i64().unwrap_or_default(),
                is_directory: file["type"] == "dir",
                name: installations::text(&file["name"]),
            }
        })
        .collect();
    Ok(ctx.ok(&ContentList { total: 0, contents }))
}
