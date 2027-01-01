use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/vcs/github/installations/:installationId/detections",
    namespace: "vcs", aliases: &["/v1/vcs/github/installations/:installationId/providerRepositories/:providerRepositoryId/detection"],
    name: "createRepositoryDetection", sdk: "createRepositoryDetection",
    scopes: &["vcs.write"], groups: GROUPS, labels: installations::LABELS,
    summary: "Create repository detection",
    description: "/docs/references/vcs/create-repository-detection.md",
    group: "repositories", auth: &["Admin"],
    params: Detection, responses: &[ok!("detectionRuntime"), ok!("detectionFramework")],
    serve: Ready(action),
);

use crate::provider::Provider;
use crate::unported::Unported;
use appwrite_core::platform::{ActionContext, Reply};
use appwrite_core::{Error, ErrorType, Result};

async fn action(ctx: &mut ActionContext<'_>, params: Detection) -> Result<Reply> {
    let framework = params.kind == "framework";
    if (framework && ctx.site_frameworks().is_none()) || (!framework && ctx.compute().is_none()) {
        return Err(ctx.refuse(Unported::Provider));
    }
    let provider = Provider::load(ctx, &params.installation_id).await?;
    let (owner, name) = provider.repository(&params.provider_repository_id).await?;
    let directory = &params.provider_root_directory;
    let git = provider.git();
    let scan = detection::scan(ctx, git, &owner, &name, directory).await?;
    if framework {
        let Some(catalog) = ctx.site_frameworks() else {
            return Err(ctx.refuse(Unported::Provider));
        };
        let path = format!("{}/package.json", directory.trim_end_matches('/'));
        let detected = scan.framework(catalog, git, &owner, &name, &path).await?;
        return Ok(ctx.ok(&json!({
            "framework":detected.name, "installCommand":detected.install, "buildCommand":detected.build,
            "outputDirectory":detected.output, "type":"framework", "variables":[]
        })));
    }
    let missing = || Error::new(ErrorType::FunctionRuntimeNotDetected);
    let detected = scan.runtime(git, &owner, &name).await?.ok_or_else(missing)?;
    let catalog = ctx.compute().ok_or_else(missing)?;
    let runtime = catalog.detected_runtime(&detected.name, &ctx.config().functions_runtimes).ok_or_else(missing)?;
    let mut framework =
        detection::function_framework(git, &owner, &name, directory, &scan.files, &scan.packager).await?;
    if !catalog.supports_framework(&framework, &runtime) {
        framework.clear();
    }
    Ok(ctx.ok(&json!({
        "runtime":runtime,"commands":detected.commands,"entrypoint":detected.entrypoint,
        "framework":framework,"type":"runtime","variables":[]
    })))
}
