use crate::http::vcs::*;
use crate::provider::{Provider, failure};
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Reply};
use serde::Serialize;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/installations/:installationId/namespaces",
    namespace: "vcs",
    name: "listNamespaces", sdk: "listNamespaces",
    scopes: &["vcs.read"], groups: GROUPS, labels: installations::LABELS,
    summary: "List namespaces",
    description: "List provider namespaces available to a VCS installation. This can include the user personal namespace and any groups or organizations the installation can browse.",
    group: "namespaces", auth: &["Admin"],
    params: Namespaces, responses: &[ok!("vcsNamespaceList")],
    serve: Ready(action),
);

use appwrite_core::database::documents::Attributes;
use appwrite_core::{Error, ErrorType};

#[derive(Serialize)]
struct Namespace {
    #[serde(rename = "$id")]
    id: String,
    name: String,
    path: String,
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(rename = "avatarUrl")]
    avatar_url: String,
}

#[derive(Serialize)]
struct NamespaceList {
    total: i64,
    namespaces: Vec<Namespace>,
}

async fn action(ctx: &mut ActionContext<'_>, params: Namespaces) -> Result<Reply> {
    let provider = Provider::load(ctx, &params.installation_id).await?;
    let limit = params.queries.limit;
    let offset = params.queries.offset;
    if limit == 0 || !offset.is_multiple_of(limit) {
        return Err(Error::with_message(ErrorType::GeneralArgumentInvalid, "offset must be a multiple of the limit"));
    }
    let page = (offset / limit) as i64 + 1;
    let (namespaces, total) = match provider.git().list_namespaces(page, limit as i64, &params.search).await {
        Ok(response) => {
            let response = response.to_json();
            let namespaces = response["items"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|item| Namespace {
                    id: super::super::text(&item["id"]),
                    name: super::super::text(&item["name"]),
                    path: super::super::text(&item["path"]),
                    kind: if item["kind"] == "user" { "user" } else { "organization" },
                    avatar_url: super::super::text(&item["avatarUrl"]),
                })
                .collect();
            (namespaces, response["total"].as_i64().unwrap_or_default())
        }
        Err(_) => {
            let owner = provider.git().owner_name(&provider.id, None).await.map_err(failure)?;
            let matches =
                params.search == "0" || owner.to_ascii_lowercase().contains(&params.search.to_ascii_lowercase());
            let namespaces = if matches {
                vec![Namespace {
                    id: provider.id,
                    name: owner.clone(),
                    path: owner,
                    kind: if provider.row.boolean("personal").unwrap_or_default() { "user" } else { "organization" },
                    avatar_url: String::new(),
                }]
            } else {
                Vec::new()
            };
            (namespaces, i64::from(matches))
        }
    };
    Ok(ctx.ok(&NamespaceList { total: if params.total { total } else { 0 }, namespaces }))
}
