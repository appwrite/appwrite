//! Source selection and build submission for duplicate, template and VCS deployments.

mod rules;

use appwrite_core::database::documents::Attributes;
use appwrite_core::database::unique_id;
use appwrite_core::device::{self, Code};
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, Context};
use appwrite_core::unported::Reason;
use appwrite_core::{Error, ErrorType, Result};
use serde_json::{Value as Json, json};
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Query, Value, value};
use utopia_http::{Response, StatusCode};
use utopia_storage::COPY_CHUNK_SIZE;
use utopia_validators::object::{Text, WhiteList};
use utopia_vcs::{Adapter, Git, GitHub};

use crate::deployments::{self, Field};
use crate::model::{DEPLOYMENT, render_one};
use crate::vcs;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Resource {
    Function,
    Site,
}

impl Resource {
    pub fn collection(self) -> &'static str {
        match self {
            Self::Function => "functions",
            Self::Site => "sites",
        }
    }

    fn singular(self) -> &'static str {
        match self {
            Self::Function => "function",
            Self::Site => "site",
        }
    }

    fn settings(self, resource: &Document, deployment: &mut Document) {
        deployment.put("startCommand", resource.string_or_empty("startCommand").as_str().into());
        match self {
            Self::Function => {
                deployment.put("entrypoint", resource.string_or_empty("entrypoint").as_str().into());
                deployment.put("buildCommands", resource.string_or_empty("commands").as_str().into());
            }
            Self::Site => {
                let commands = ["installCommand", "buildCommand"]
                    .map(|name| resource.string_or_empty(name))
                    .into_iter()
                    .filter(|command| filled(command))
                    .collect::<Vec<_>>()
                    .join(" && ");
                for (field, setting) in
                    [("buildOutput", "outputDirectory"), ("adapter", "adapter"), ("fallbackFile", "fallbackFile")]
                {
                    deployment.put(field, resource.string_or_empty(setting).as_str().into());
                }
                deployment.put("buildCommands", commands.as_str().into());
            }
        }
    }
}

pub struct ReferenceType(pub &'static str, pub &'static [&'static str]);

impl Parameter for ReferenceType {
    fn metadata(&self) -> Json {
        Field::ReferenceType(self.0, self.1).metadata()
    }
}

impl Input for ReferenceType {
    type Output = String;

    fn read(&self, context: &mut Context, key: &str) -> Result<String> {
        context.required_str(key, &WhiteList::new(self.1))
    }
}

pub struct TemplateText;

impl Parameter for TemplateText {
    fn metadata(&self) -> Json {
        Field::TemplateText.metadata()
    }
}

impl Input for TemplateText {
    type Output = String;

    fn read(&self, context: &mut Context, key: &str) -> Result<String> {
        context.required_str(key, &Text::with_min(128, 0))
    }
}

pub struct VcsReference;

impl Parameter for VcsReference {
    fn metadata(&self) -> Json {
        Field::VcsReference.metadata()
    }
}

impl Input for VcsReference {
    type Output = String;

    fn read(&self, context: &mut Context, key: &str) -> Result<String> {
        context.required_str(key, &Text::new(255))
    }
}

pub struct TemplateDirectory;

impl Parameter for TemplateDirectory {
    fn metadata(&self) -> Json {
        Field::RootDirectory.metadata()
    }
}

impl Input for TemplateDirectory {
    type Output = String;

    fn read(&self, context: &mut Context, key: &str) -> Result<String> {
        context.required_str(key, &crate::inputs::DirectoryRule)
    }
}

pub struct Activate;

impl Parameter for Activate {
    fn metadata(&self) -> Json {
        Field::Activate.metadata()
    }
}

impl Input for Activate {
    type Output = bool;

    fn read(&self, context: &mut Context, key: &str) -> Result<bool> {
        context.optional_bool(key, false)
    }
}

pub struct Template {
    pub owner: String,
    pub repository: String,
    pub directory: String,
    pub kind: String,
    pub reference: String,
}

struct Repository<'a> {
    owner: &'a str,
    name: &'a str,
}

fn accepted(
    context: &mut ActionContext<'_>,
    kind: Resource,
    resource: &Document,
    deployment: &Document,
) -> Result<Response> {
    let parameter = if kind == Resource::Site { "siteId" } else { "functionId" };
    context.event_param(parameter, resource.id());
    context.event_param("deploymentId", deployment.id());
    let mut response = render_one(context.render(), &DEPLOYMENT, deployment, &[])?;
    response.set_status(StatusCode::ACCEPTED);
    Ok(response)
}

fn filled(text: &str) -> bool {
    !matches!(text, "" | "0")
}

fn new(kind: Resource, resource: &Document, activate: bool) -> Result<Document> {
    let mut deployment = Document::from_pairs([
        ("$id", unique_id().as_str().into()),
        ("resourceId", resource.id().into()),
        ("resourceInternalId", resource.sequence_text().as_str().into()),
        ("resourceType", kind.collection().into()),
        ("type", "vcs".into()),
        ("activate", activate.into()),
    ])?;
    kind.settings(resource, &mut deployment);
    Ok(deployment)
}

pub async fn duplicate(
    context: &mut ActionContext<'_>,
    kind: Resource,
    resource: &Document,
    deployment_id: &str,
    timeout: i64,
) -> Result<Response> {
    let mut deployment = context.db()?.get_document("deployments", deployment_id, Vec::new(), false).await?;
    if deployment.is_empty()
        || deployment.string_or_empty("resourceId") != resource.id()
        || deployment.string_or_empty("resourceType") != kind.collection()
    {
        return Err(Error::new(ErrorType::DeploymentNotFound));
    }
    let cli = context.is_cli();
    let path = deployment.string_or_empty("sourcePath");
    let original_installation = deployment.string_or_empty("installationId");
    let owner = deployment.string_or_empty("providerRepositoryOwner");
    let name = deployment.string_or_empty("providerRepositoryName");
    let is_manual = owner.is_empty() || name.is_empty();
    let folder = if kind == Resource::Site { Code::Sites } else { Code::Functions };
    let device = device::code(folder, &context.project().id)?;
    let has_source = is_manual && filled(&path) && device.exists(&path).await?;
    if is_manual && !has_source {
        return Err(Error::new(ErrorType::DeploymentNotFound));
    }
    let repository = Repository { owner: &owner, name: &name };
    let provider = if !has_source && !original_installation.is_empty() {
        let installation =
            duplicate_installation(context, resource, &deployment, &original_installation, &repository).await?;
        let adapter = provider_adapter(context, &installation).await?;
        set_installation(&mut deployment, &installation);
        Some(adapter)
    } else {
        None
    };
    let id = unique_id();
    let size = if has_source {
        deployment.get("sourceSize").map_or(0, |value| match value {
            Value::Int(size) => *size,
            _ => 0,
        })
    } else {
        0
    };
    context.commit();
    let destination = if has_source {
        let extension = String::from_utf8_lossy(php_std::path::pathinfo_extension(path.as_bytes()));
        let target = device.path(&format!("{id}.{extension}"));
        device.copy(&path, &target, None, COPY_CHUNK_SIZE).await?;
        target
    } else {
        String::new()
    };

    deployment.remove("$sequence");
    deployment.put("$id", id.as_str().into());
    deployment.put("sourcePath", destination.as_str().into());
    deployment.put("sourceSize", size.into());
    deployment.put("totalSize", size.into());
    deployment.put("buildStartedAt", Value::Null);
    deployment.put("buildEndedAt", Value::Null);
    deployment.put("buildPath", "".into());
    deployment.put("buildLogs", "".into());
    deployment.put("activate", true.into());
    if kind == Resource::Site {
        deployment.put("buildDuration", 0.into());
        deployment.put("buildSize", 0.into());
        deployment.put("type", if cli { "cli".into() } else { "manual".into() });
        deployment.put("screenshotLight", "".into());
        deployment.put("screenshotDark", "".into());
    } else {
        deployment.put("buildDuration", Value::Null);
        deployment.put("buildSize", Value::Null);
    }
    kind.settings(resource, &mut deployment);

    let deployment = if let Some(adapter) = provider {
        from_provider(context, resource, deployment, adapter.as_ref(), repository, true, timeout).await?
    } else if has_source {
        deployments::submit(context, resource, deployment, timeout, None).await?
    } else {
        let reference = deployment.string_or_empty("providerBranch");
        let directory = deployment.string_or_empty("providerRootDirectory");
        deployments::submit(
            context,
            resource,
            deployment,
            timeout,
            Some(public_source(repository, &reference, &directory)),
        )
        .await?
    };
    if kind == Resource::Site {
        deployments::preview(context, resource, &deployment, false).await?;
    }
    accepted(context, kind, resource, &deployment)
}

async fn duplicate_installation(
    context: &ActionContext<'_>,
    resource: &Document,
    deployment: &Document,
    original: &str,
    repository: &Repository<'_>,
) -> Result<Document> {
    let platform = context.platform_db()?;
    let historical = platform.get_document("installations", original, Vec::new(), false).await?;
    let repository_id = deployment.string_or_empty("providerRepositoryId");
    if !repository_id.is_empty() && repository_id == resource.string_or_empty("providerRepositoryId") {
        let current = platform
            .get_document("installations", &resource.string_or_empty("installationId"), Vec::new(), false)
            .await?;
        if !current.is_empty()
            && vcs::provider_url(context, &current.string_or_empty("provider"), repository.owner, repository.name)?
                == deployment.string_or_empty("providerRepositoryUrl")
        {
            return Ok(current);
        }
    }
    if historical.is_empty() {
        return Err(Error::new(ErrorType::InstallationNotFound));
    }
    Ok(historical)
}

fn set_installation(deployment: &mut Document, installation: &Document) {
    deployment.put("installationId", installation.id().into());
    deployment.put("installationInternalId", installation.sequence_text().as_str().into());
}

fn public_source(repository: Repository<'_>, reference: &str, directory: &str) -> Json {
    json!({
        "url": format!("https://codeload.github.com/{}/{}/tar.gz/{reference}", repository.owner, repository.name),
        "subdir": directory,
    })
}

pub async fn template(
    context: &mut ActionContext<'_>,
    kind: Resource,
    resource: &Document,
    template: Template,
    activate: bool,
    timeout: i64,
) -> Result<Response> {
    if filled(&resource.string_or_empty("providerRepositoryId")) {
        let message = json!({
            "repositoryName": template.repository,
            "ownerName": template.owner,
            "rootDirectory": template.directory,
            "referenceType": template.kind,
            "referenceValue": template.reference,
        });
        let reference = match kind {
            Resource::Site => Reference { kind: "branch", value: "" },
            Resource::Function => Reference { kind: &template.kind, value: &template.reference },
        };
        return connected(context, kind, resource, reference, activate, Some(message), timeout).await;
    }

    let repository = Repository { owner: &template.owner, name: &template.repository };
    let reference = template_ref(context, &template).await;
    let url = format!("https://github.com/{}/{}", repository.owner, repository.name);
    let branch_url = format!("{url}/blob/{}", template.reference);
    let mut deployment = new(kind, resource, activate)?;
    for (field, value) in [
        ("providerRepositoryName", repository.name),
        ("providerRepositoryOwner", repository.owner),
        ("providerRepositoryUrl", &url),
        ("providerBranchUrl", &branch_url),
        ("providerBranch", &reference),
        ("providerRootDirectory", &template.directory),
    ] {
        deployment.put(field, value.into());
    }

    context.commit();
    if kind == Resource::Site {
        deployment = deployments::upload(context, resource, deployment).await?;
        deployments::preview(context, resource, &deployment, false).await?;
        rules::backfill(context, kind, resource, &deployment).await?;
    }
    let source = public_source(repository, &reference, &template.directory);
    let deployment = deployments::submit(context, resource, deployment, timeout, Some(source)).await?;
    if kind == Resource::Function {
        rules::backfill(context, kind, resource, &deployment).await?;
    }
    accepted(context, kind, resource, &deployment)
}

async fn template_ref(context: &ActionContext<'_>, template: &Template) -> String {
    if template.kind == "tag" && template.reference.contains('*') {
        let github = GitHub::new(context.cache());
        if let Ok(tags) = github.list_tags(&template.owner, &template.repository, &template.reference).await
            && let Some(php_std::Value::Str(tag)) = tags.last()
        {
            let tag = String::from_utf8_lossy(tag.as_bytes());
            if filled(&tag) {
                return tag.into_owned();
            }
        }
    }
    template.reference.clone()
}

pub struct Reference<'a> {
    pub kind: &'a str,
    pub value: &'a str,
}

pub async fn connected(
    context: &mut ActionContext<'_>,
    kind: Resource,
    resource: &Document,
    reference: Reference<'_>,
    activate: bool,
    template: Option<Json>,
    timeout: i64,
) -> Result<Response> {
    let Reference { kind: reference_type, value: reference } = reference;
    let platform = context.platform_db()?;
    let installation =
        platform.get_document("installations", &resource.string_or_empty("installationId"), Vec::new(), false).await?;
    let adapter = provider_adapter(context, &installation).await?;
    if template.is_some() {
        deployments::assert_buildable(context, resource)?;
    }
    let installation_id = installation.string_or_empty("providerInstallationId");
    if !filled(&installation_id) {
        return Err(Error::new(ErrorType::InstallationNotFound));
    }
    let repository_id = resource.string_or_empty("providerRepositoryId");
    let owner = adapter
        .owner_name(
            &installation_id,
            Some(php_std::format::intval(php_std::format::Arg::Str(repository_id.as_bytes()), 10)),
        )
        .await
        .map_err(provider_error)?;
    let name = match adapter.repository_name(&repository_id).await {
        Ok(name) if filled(&name) => name,
        Ok(_) | Err(utopia_vcs::Error::RepositoryNotFound(_)) => {
            return Err(Error::new(ErrorType::ProviderRepositoryNotFound));
        }
        Err(error) => return Err(provider_error(error)),
    };
    let default_branch = || resource.string("providerBranch").unwrap_or_else(|| "main".to_owned());
    let (branch, commit) = match reference_type {
        "commit" => (String::new(), adapter.commit(&owner, &name, reference).await.ok()),
        "branch" => {
            let branch = if !filled(reference) { default_branch() } else { reference.to_owned() };
            let commit = adapter.latest_commit(&owner, &name, &branch).await.ok();
            (branch, commit)
        }
        _ => (default_branch(), None),
    };
    let branch_url =
        if reference_type == "commit" { String::new() } else { adapter.branch_url(&owner, &name, &branch) };
    let url = adapter.repository_url(&owner, &name);
    let mut deployment = new(kind, resource, activate)?;
    set_installation(&mut deployment, &installation);
    for (key, text) in [
        ("providerRepositoryId", repository_id),
        ("repositoryId", resource.string_or_empty("repositoryId")),
        ("repositoryInternalId", value::to_text(resource.raw("repositoryInternalId").unwrap_or(&Value::Null))),
        ("providerRepositoryOwner", owner.clone()),
        ("providerRepositoryName", name.clone()),
        ("providerRepositoryUrl", url),
        ("providerBranch", branch),
        ("providerBranchUrl", branch_url),
        ("providerRootDirectory", resource.string_or_empty("providerRootDirectory")),
    ] {
        deployment.put(key, text.as_str().into());
    }
    let commit = commit.as_ref().map(php_std::Value::to_json).unwrap_or(Json::Null);
    for (field, key) in [
        ("providerCommitHash", "commitHash"),
        ("providerCommitAuthorUrl", "commitAuthorUrl"),
        ("providerCommitAuthor", "commitAuthor"),
        ("providerCommitUrl", "commitUrl"),
    ] {
        deployment.put(field, commit[key].as_str().unwrap_or_default().into());
    }
    let message = commit["commitMessage"].as_str().unwrap_or_default();
    let trimmed = php_std::mb::mb_strimwidth(message.as_bytes(), 255);
    let message = if trimmed.as_ref() == message.as_bytes() {
        message.to_owned()
    } else {
        format!("{}...", String::from_utf8_lossy(&php_std::mb::mb_strimwidth(message.as_bytes(), 252)))
    };
    deployment.put("providerCommitMessage", message.as_str().into());

    context.commit();
    if kind == Resource::Site {
        deployment = deployments::upload(context, resource, deployment).await?;
        rules::connected_preview(context, resource, &deployment).await?;
        rules::backfill(context, kind, resource, &deployment).await?;
    }
    let deployment = if let Some(template) = template {
        if kind == Resource::Function {
            deployment.put("status", "waiting".into());
            deployment = deployments::upload(context, resource, deployment).await?;
        }
        enqueue_build(context, resource, &deployment, template, None).await?;
        deployment
    } else {
        from_provider(
            context,
            resource,
            deployment,
            adapter.as_ref(),
            Repository { owner: &owner, name: &name },
            false,
            timeout,
        )
        .await?
    };
    accepted(context, kind, resource, &deployment)
}

async fn from_provider(
    context: &mut ActionContext<'_>,
    resource: &Document,
    mut deployment: Document,
    adapter: &dyn Git,
    repository: Repository<'_>,
    duplicate: bool,
    timeout: i64,
) -> Result<Document> {
    let archive_error = |error| match error {
        utopia_vcs::Error::RepositoryNotFound(_) if duplicate => Error::new(ErrorType::ProviderRepositoryNotFound),
        error => provider_error(error),
    };
    let directory = resource.string_or_empty("providerRootDirectory");
    if !crate::inputs::valid_repository_directory(&directory) {
        let message = "Root directory must stay inside the repository.";
        failed(context, vec![Query::equal("$id", [deployment.id()]), Query::not_equal("status", "canceled")], message)
            .await?;
        return Err(Error::with_message(ErrorType::GeneralArgumentInvalid, message));
    }
    let commit = deployment.string_or_empty("providerCommitHash");
    let reference = if !filled(&commit) { deployment.string_or_empty("providerBranch") } else { commit };
    deployment.put("providerRootDirectory", directory.as_str().into());

    if adapter.supports_repository_archives() {
        let url = adapter
            .repository_presigned_url(repository.owner, repository.name, &reference, "tarball")
            .await
            .map_err(archive_error)?;
        let headers = adapter
            .repository_presigned_url_headers()
            .into_iter()
            .map(|(key, value)| (key, Json::String(value)))
            .collect::<serde_json::Map<String, Json>>();
        return deployments::submit(
            context,
            resource,
            deployment,
            timeout,
            Some(json!({
                "url": url, "subdir": directory, "headers": headers,
            })),
        )
        .await;
    }
    if adapter.supports_repository_clone_url() {
        let url = adapter.repository_clone_url(repository.owner, repository.name).await.map_err(archive_error)?;
        let headers = adapter
            .repository_clone_headers()
            .into_iter()
            .map(|(key, value)| (key, Json::String(value)))
            .collect::<serde_json::Map<String, Json>>();
        return deployments::submit(
            context,
            resource,
            deployment,
            timeout,
            Some(json!({
                "clone": url, "ref": reference, "subdir": directory, "headers": headers,
            })),
        )
        .await;
    }

    deployment.put("status", "waiting".into());
    let deployment = deployments::upload(context, resource, deployment).await?;
    enqueue_build(context, resource, &deployment, json!([]), Some(timeout)).await?;
    Ok(deployment)
}

async fn enqueue_build(
    context: &mut ActionContext<'_>,
    resource: &Document,
    deployment: &Document,
    template: Json,
    timeout: Option<i64>,
) -> Result<()> {
    let message = json!({
        "project": context.project().message_payload(),
        "resource": php_std::Value::Array(resource.array_copy()).to_json(),
        "deployment": php_std::Value::Array(deployment.array_copy()).to_json(),
        "type": "deployment",
        "template": template,
        "platform": context.config().platform,
        "timeout": timeout,
    });
    if let Err(error) = context.enqueue_required(&context.config().queue_builds, &message).await {
        // A lost acknowledgement can race the worker. Leave a claim, cancellation or
        // completed build alone, and preserve the original publisher error.
        let guards = vec![
            Query::equal("$id", [deployment.id()]),
            Query::equal("status", ["waiting"]),
            Query::is_null("buildStartedAt"),
        ];
        if let Err(update) = failed(
            context,
            guards,
            "An internal error occurred while building. Please try again, and contact support if the problem persists.",
        )
        .await
        {
            tracing::warn!(deployment = deployment.id(), error = %update, "Could not record a refused deployment build");
        }
        return Err(error);
    }
    Ok(())
}

async fn failed(context: &mut ActionContext<'_>, guards: Vec<Query>, reason: &str) -> Result<()> {
    let fields = Document::from_pairs([
        ("status", "failed".into()),
        ("buildLogs", format!("\n{reason}\n").as_str().into()),
        ("buildEndedAt", Timestamp::now().into()),
    ])?;
    context.db()?.update_documents("deployments", fields, guards, 1, None).await?;
    Ok(())
}

#[derive(Clone, Copy)]
struct ProviderCredentials;

impl Reason for ProviderCredentials {
    fn name(self) -> &'static str {
        "providerCredentials"
    }

    fn message(self) -> &'static str {
        "The deployment's Git provider is not configured here."
    }
}

async fn provider_adapter(context: &mut ActionContext<'_>, installation: &Document) -> Result<Box<dyn Git>> {
    if !vcs::is_configured(context.config(), installation) {
        return Err(context.refuse(ProviderCredentials));
    }
    vcs::adapter(context, installation).await
}

fn provider_error(error: utopia_vcs::Error) -> Error {
    let code = u16::try_from(error.code()).ok().filter(|code| *code != 0).unwrap_or(500);
    Error::with_code(ErrorType::GeneralUnknown, error.to_string(), code)
}
