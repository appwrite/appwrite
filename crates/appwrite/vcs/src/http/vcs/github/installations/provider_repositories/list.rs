use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/github/installations/:installationId/providerRepositories",
    namespace: "vcs",
    name: "listRepositories", sdk: "listRepositories",
    scopes: &["vcs.read"], groups: GROUPS, labels: installations::LABELS,
    summary: "List repositories",
    description: "/docs/references/vcs/list-repositories.md",
    group: "repositories", auth: &["Admin"],
    params: Repositories, responses: &[ok!("providerRepositoryRuntimeList"), ok!("providerRepositoryFrameworkList")],
    serve: Rust(action),
);

use crate::provider::{Provider, failure};
use crate::unported::Unported;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{ActionContext, Reply};
use appwrite_core::{Error, ErrorType, Result};
use installations::text;

async fn action(ctx: &mut ActionContext<'_>, params: Repositories) -> Result<Reply> {
    let framework = params.kind == "framework";
    if (framework && ctx.site_frameworks().is_none()) || (!framework && ctx.compute().is_none()) {
        return Err(ctx.refuse(Unported::Provider));
    }
    let provider = Provider::load(ctx, &params.installation_id).await?;
    let inputs::RepositoryPage { limit, offset, namespace } = params.queries;
    if limit <= 0 || offset % limit != 0 {
        return Err(Error::with_message(ErrorType::GeneralArgumentInvalid, "offset must be a multiple of the limit"));
    }
    let git = provider.git();
    let owner = if namespace.is_empty() || namespace == "0" {
        git.owner_name(&provider.id, None).await.map_err(failure)?
    } else {
        namespace
    };
    let search = if params.search == "0" { "" } else { &params.search };
    let result = git
        .search_repositories(&owner, (offset / limit).saturating_add(1), limit, search)
        .await
        .map_err(failure)?
        .to_json();
    let total = if params.total { result["total"].as_i64().unwrap_or_default() } else { 0 };
    let mut repositories = Vec::new();
    for item in result["items"].as_array().into_iter().flatten() {
        let name = text(&item["name"]);
        let organization = item["organization"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| provider.row.string_or_empty("organization"));
        let scan = detection::scan(ctx, git, &organization, &name, "").await?;
        let detected = if framework {
            let Some(catalog) = ctx.site_frameworks() else {
                return Err(ctx.refuse(Unported::Provider));
            };
            scan.framework(catalog, git, &organization, &name, "package.json").await?.name
        } else {
            scan.runtime(git, &organization, &name)
                .await?
                .and_then(|detected| ctx.compute()?.detected_runtime(&detected.name, &ctx.config().functions_runtimes))
                .unwrap_or_default()
        };
        let default_branch =
            item["default_branch"].as_str().or_else(|| item["defaultBranch"].as_str()).unwrap_or_default();
        repositories.push(json!({
            "id":text(&item["id"]),"name":name,"organization":organization,
            "provider":provider.row.string_or_empty("provider"),
            "private":item["private"].as_bool().unwrap_or_default(),
            "defaultBranch":default_branch,
            "providerInstallationId":provider.id,"authorized":true,
            "pushedAt":text(&item["pushed_at"]),"variables":[],(params.kind.as_str()):detected
        }));
    }
    let key = if framework { "frameworkProviderRepositories" } else { "runtimeProviderRepositories" };
    Ok(ctx.ok(&json!({"type":params.kind,(key):repositories,"total":total})))
}
