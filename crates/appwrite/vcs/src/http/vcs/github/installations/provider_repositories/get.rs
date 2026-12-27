use crate::http::vcs::*;
use crate::provider::{Provider, failure};
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Reply};
use serde::Serialize;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/github/installations/:installationId/providerRepositories/:providerRepositoryId",
    namespace: "vcs",
    name: "getRepository", sdk: "getRepository",
    scopes: &["vcs.read"], groups: GROUPS, labels: installations::LABELS,
    summary: "Get repository",
    description: "/docs/references/vcs/get-repository.md",
    group: "repositories", auth: &["Admin"],
    params: Repository, responses: &[ok!("providerRepository")],
    serve: Ready(action),
);

use appwrite_core::database::documents::Attributes;
use installations::text;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProviderRepository {
    id: String,
    name: String,
    organization: String,
    provider: String,
    private: bool,
    default_branch: String,
    provider_installation_id: String,
    authorized: bool,
    pushed_at: String,
    variables: Vec<String>,
}

async fn action(ctx: &mut ActionContext<'_>, params: Repository) -> Result<Reply> {
    let provider = Provider::load(ctx, &params.installation_id).await?;
    let (owner, name) = provider.repository(&params.provider_repository_id).await?;
    let git = provider.git();
    let repository = git.repository(&owner, &name).await.map_err(failure)?.to_json();
    let authorized = if git.has_access_to_all_repositories().await.map_err(failure)? {
        true
    } else {
        match git.installation_repository(&name).await {
            Ok(row) => row.truthy(),
            Err(utopia_vcs::Error::RepositoryNotFound(_)) => false,
            Err(error) => return Err(failure(error)),
        }
    };
    let organization = repository["organization"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| provider.row.string_or_empty("organization"));
    Ok(ctx.ok(&ProviderRepository {
        id: text(&repository["id"]),
        name: text(&repository["name"]),
        organization,
        provider: provider.row.string_or_empty("provider"),
        private: repository["private"].as_bool().unwrap_or_default(),
        default_branch: text(&repository["default_branch"]),
        provider_installation_id: provider.id,
        authorized,
        pushed_at: text(&repository["pushed_at"]),
        variables: Vec::new(),
    }))
}
