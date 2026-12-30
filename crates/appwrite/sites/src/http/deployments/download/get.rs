//! `GET /v1/sites/:siteId/deployments/:deploymentId/download`:
//! `Modules/Sites/Http/Deployments/Download/Get.php`.

use appwrite_compute::artifacts::{self, Artifact, Download};
use appwrite_compute::deployments::DownloadType;
use appwrite_core::auth::jwt;
use appwrite_core::database::documents::Attributes;
use appwrite_core::device::{self, Code};
use appwrite_core::platform::params::{ProjectUid, SdkOptions, Text};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Error, ErrorType, Result, params};
use utopia_http::{Method, Response};

use crate::unported::Unported;
use crate::{GROUPS, LABELS};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site ID."),
    deployment_id: param!("deploymentId", ProjectUid, "Deployment ID."),
    kind: param!("type", DownloadType, "Deployment file to download. Can be: \"source\", \"output\"."),
    token: param!("token", Text(2048, ""), "Presigned source-download token for accessing this deployment without a session (jobs-service)."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/sites/:siteId/deployments/:deploymentId/download",
    namespace: "sites",
    name: "getDeploymentDownload",
    sdk: "getDeploymentDownload",
    scopes: &["public", "sites.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..LABELS },
    summary: "Get deployment download",
    description: "Get a site deployment content by its unique ID. The endpoint response return with a 'Content-Disposition: attachment' header that tells the browser to start downloading the file to user downloads directory.",
    group: "deployments",
    auth: &["Admin", "Key", "JWT"],
    method_type: "location",
    content_type: "*/*",
    params: Params,
    responses: &[(200, "none")],
    sdk_options: SdkOptions::LocationAuth(&["Project", "Environment", "ImpersonateUserId"]),
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { site_id, deployment_id, kind, token } = params;

    // A key or the console reads any deployment, and the jobs service the one its token names.
    let is_allowed = context.is_privileged() || (context.is_key() && context.has_scope("sites.read"));
    if !is_allowed && !is_token(&context.config().signing_keys, &token, &deployment_id, &kind) {
        return Err(Error::new(ErrorType::UserUnauthorized));
    }

    // Access was decided above: a token's holder has no permission on the documents.
    let db = context.db()?;
    let deployment = db
        .authorization()
        .skip(async {
            let site = crate::http::site(&db, &site_id).await?;
            crate::http::deployment(&db, &site, &deployment_id).await
        })
        .await?;

    if !device::code_configured() {
        return Err(context.refuse(Unported::DeploymentAccess));
    }

    let is_source = kind == "source";
    let (folder, path) = if is_source { (Code::Sites, "sourcePath") } else { (Code::Builds, "buildPath") };
    let path = deployment.string_or_empty(path);
    let device = device::code(folder, &context.project().id).map_err(|error| Error::internal(error.to_string()))?;
    let Some(artifact) = Artifact::open(device, &path).await? else {
        // A file that is not here may be in storage only PHP was given access to.
        return Err(if path.is_empty() {
            Error::new(ErrorType::DeploymentNotFound)
        } else {
            context.refuse(Unported::DeploymentAccess)
        });
    };

    let is_tar = path.to_ascii_lowercase().ends_with(".tar");
    let (content_type, filename) = match (is_source, is_tar) {
        (true, true) => ("application/x-tar", format!("{deployment_id}-source.tar")),
        (true, false) => ("application/gzip", format!("{deployment_id}-source.tar.gz")),
        (false, _) => {
            let name = path.rsplit('/').next().unwrap_or_default();
            ("application/octet-stream", format!("{deployment_id}-output-{name}"))
        }
    };
    artifacts::download(context, artifact, Download { content_type, filename: &filename }).await
}

/// `Token::verify()`: a token signed for this file of this deployment.
fn is_token(keys: &[String], token: &str, deployment_id: &str, kind: &str) -> bool {
    !token.is_empty()
        && jwt::decode_accepted(keys, token, 3600, 0).is_ok_and(|claims| {
            let is = |claim: &str, value: &str| claims.get(claim).and_then(|claim| claim.as_str()) == Some(value);
            is("deploymentId", deployment_id) && is("type", kind)
        })
}
