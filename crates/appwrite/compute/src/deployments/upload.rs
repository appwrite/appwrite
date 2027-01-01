//! Manual Site and Function deployments share the same resumable code upload.
use std::time::Duration;

use appwrite_core::database::documents::Attributes;
use appwrite_core::database::unique_id;
use appwrite_core::device::{self, Code};
use appwrite_core::platform::params::{Input, Parameter, ProjectUid};
use appwrite_core::platform::{ActionContext, Context};
use appwrite_core::upload::{File, apply_device_metadata, to_device_metadata};
use appwrite_core::{Error, ErrorType, Result};
use serde_json::{Map, Value as Json};
use utopia_database::{Document, Value};
use utopia_http::{Range, Response, StatusCode};
use utopia_storage::validator::{FileExt, FileSize};
use utopia_storage::{Body, Metadata};
use utopia_validators::object::{Nullable, Text, Validator};

use super::Field;
use crate::model::{self, DEPLOYMENT};

const CHUNK: i64 = 5 * 1024 * 1024;

pub struct FunctionId;
impl Parameter for FunctionId {
    fn metadata(&self) -> Json {
        Field::UploadFunctionId.metadata()
    }
}
impl Input for FunctionId {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        ProjectUid.read(context, name)
    }
}

pub enum Setting {
    Entrypoint,
    Command,
}
impl Parameter for Setting {
    fn metadata(&self) -> Json {
        match self {
            Self::Entrypoint => Field::Entrypoint,
            Self::Command => Field::BuildSetting,
        }
        .metadata()
    }
}
impl Input for Setting {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let rule = match self {
            Self::Entrypoint => Text::new(1028),
            Self::Command => Text::with_min(8192, 0),
        };
        let value = context.optional(name, Json::Null, &Nullable(rule))?;
        Ok(value.as_str().map(str::to_owned))
    }
}

pub struct Archive;
pub struct Part {
    file: Option<Json>,
    range: Option<Option<Range>>,
    id: Option<String>,
    cli: bool,
}
impl Parameter for Archive {
    fn metadata(&self) -> Json {
        Field::Code.metadata()
    }
}
impl Input for Archive {
    type Output = Part;
    fn read(&self, context: &mut Context, name: &str) -> Result<Part> {
        let request = &context.request;
        Ok(Part {
            file: request.files(name).filter(|v| !php_std::value::empty(v)).or_else(|| request.files("0")).cloned(),
            range: request
                .header_line("content-range")
                .filter(|s| !matches!(s.as_str(), "" | "0"))
                .map(|_| request.content_range()),
            id: request.header_line("x-appwrite-id").filter(|s| !s.is_empty()),
            cli: request.header_line("x-sdk-language").as_deref() == Some("cli"),
        })
    }
}

pub enum CodePart {
    Site { install: Option<String>, build: Option<String>, output: Option<String> },
    Function { entrypoint: Option<String>, commands: Option<String> },
}

impl CodePart {
    fn settings(self, resource: &Document) -> Result<Document> {
        let mut fields = Document::empty();
        match self {
            Self::Site { install, build, output } => {
                let commands = [
                    install.unwrap_or_else(|| resource.string_or_empty("installCommand")),
                    build.unwrap_or_else(|| resource.string_or_empty("buildCommand")),
                ]
                .into_iter()
                .filter(|s| !matches!(s.as_str(), "" | "0"))
                .collect::<Vec<_>>()
                .join(" && ");
                fields.put("buildCommands", commands.as_str().into());
                fields.put(
                    "buildOutput",
                    output.unwrap_or_else(|| resource.string_or_empty("outputDirectory")).as_str().into(),
                );
                for key in ["adapter", "fallbackFile"] {
                    fields.put(key, resource.string_or_empty(key).as_str().into());
                }
            }
            Self::Function { entrypoint, commands } => {
                let entrypoint = entrypoint.unwrap_or_else(|| resource.string_or_empty("entrypoint"));
                if matches!(entrypoint.as_str(), "" | "0") {
                    return Err(Error::new(ErrorType::FunctionEntrypointMissing));
                }
                fields.put("entrypoint", entrypoint.as_str().into());
                fields.put(
                    "buildCommands",
                    commands.unwrap_or_else(|| resource.string_or_empty("commands")).as_str().into(),
                );
            }
        }
        fields.put("startCommand", resource.string_or_empty("startCommand").as_str().into());
        Ok(fields)
    }
}

/// Deployment archive size in bytes and build timeout in seconds.
pub struct Budget {
    pub size: i64,
    pub timeout: i64,
}

pub async fn budget(context: &ActionContext<'_>) -> Result<Budget> {
    let plan = context.plan();
    // Cloud binds both the archive budget and build timeout to the owning team.
    if context.config().edition.eq_ignore_ascii_case("cloud")
        && (plan.is_none()
            || context.team().await?.is_none_or(|(_, sequence)| sequence != context.project().team_internal_id))
    {
        return Err(Error::new(ErrorType::Custom(&appwrite_core::CustomType {
            name: "billing_plan_not_found",
            code: 404,
            description: "Plan not found.",
            publish: false,
        })));
    }
    let plan = plan.unwrap_or_default();
    let limit =
        plan.get("deploymentSize").and_then(Json::as_i64).map(|mb| mb.saturating_mul(1_000_000)).unwrap_or_else(|| {
            utopia_system::env_or("_APP_COMPUTE_SIZE_LIMIT", "30000000").parse().unwrap_or_default()
        });
    let timeout = plan
        .get("buildTimeout")
        .and_then(Json::as_i64)
        .unwrap_or_else(|| utopia_system::env_or("_APP_COMPUTE_BUILD_TIMEOUT", "900").parse().unwrap_or(900));
    Ok(Budget { size: limit, timeout })
}

pub async fn upload_code(
    context: &mut ActionContext<'_>,
    resource: &Document,
    settings: CodePart,
    part: Part,
    activate: bool,
) -> Result<Response> {
    let mut fields = settings.settings(resource)?;
    let file = File::try_from(
        part.file.as_ref().ok_or_else(|| Error::with_message(ErrorType::StorageFileEmpty, "No file sent"))?,
    )?;
    if !FileExt::new(["gz", "tar"]).is_valid(&Json::String(file.name.clone())) {
        return Err(Error::new(ErrorType::StorageFileTypeUnsupported));
    }
    let invalid = || Error::new(ErrorType::StorageInvalidContentRange);
    let ranged = part.range.is_some();
    let (id, chunk, total, size) = if let Some(range) = part.range {
        let range = range.ok_or_else(invalid)?;
        let size = range.size.ok_or_else(invalid)?;
        if range.end.ok_or_else(invalid)? > size || range.start >= size || size == i64::MAX {
            return Err(invalid());
        }
        let id = part.id.unwrap_or_else(unique_id);
        if !Validator::is_valid(&appwrite_core::validators::uid(), &Json::String(id.clone())) {
            return Err(Error::new(ErrorType::StorageInvalidAppwriteId));
        }
        (id, range.start / CHUNK + 1, 1 + (size - 1) / CHUNK, size)
    } else {
        (unique_id(), 1, 1, file.size.unwrap_or_default())
    };
    let Budget { size: limit, timeout } = budget(context).await?;
    if limit != 0 && !FileSize::new(limit).is_valid(&Json::from(size)) {
        return Err(Error::new(ErrorType::DeploymentInvalidFileSize));
    }
    let bytes = utopia_async::fs::read(&file.path).await.map_err(|_| Error::new(ErrorType::StorageInvalidFile))?;
    let site = resource.collection() == "sites";
    let device = device::code(if site { Code::Sites } else { Code::Functions }, &context.project().id)?;
    let path = device.path(&format!("{id}.{}", file.name.rsplit('.').next().unwrap_or_default()));
    fields.put("$id", id.as_str().into());
    fields.put("activate", activate.into());
    fields.put("sourcePath", path.as_str().into());
    fields.put("sourceSize", size.into());
    fields.put("totalSize", size.into());
    fields.put("sourceChunksTotal", total.into());
    fields.put("type", if part.cli { "cli" } else { "manual" }.into());

    let key = format!("{}:deployment:{}:{}:{id}", resource.collection(), context.project().id, resource.id());
    let locks = context.locks().clone();
    let db = context.db()?;
    context.commit();
    // Read progress under the same lease as the write. Never count an in-flight part.
    let outcome = locks
        .with_key(&key, 600, Duration::from_secs(120), async {
            let mut row = db.get_document("deployments", &id, Vec::new(), false).await?;
            let mut uploaded = 0;
            let mut metadata = Map::new();
            let mut chunks = total;
            if !row.is_empty() {
                if row.string_or_empty("resourceId") != resource.id()
                    || row.string_or_empty("resourceType") != resource.collection()
                {
                    return Err(Error::new(ErrorType::DeploymentNotFound));
                }
                if row.get("sourceSize") != Some(&Value::Int(size)) {
                    return Err(invalid());
                }
                if let Some(Value::Int(n)) = row.get("sourceChunksTotal") {
                    chunks = *n;
                }
                if let Some(Value::Int(n)) = row.get("sourceChunksUploaded") {
                    uploaded = *n;
                }
                if uploaded == chunks {
                    return Ok((row, false));
                }
                metadata = match row.json("sourceMetadata") {
                    Some(Json::Object(map)) => map,
                    Some(Json::String(text)) => serde_json::from_str(&text).unwrap_or_default(),
                    _ => Map::new(),
                };
                fields.put("sourceChunksTotal", chunks.into());
            }
            let mut meta = to_device_metadata(&metadata);
            let mime = meta.content_type.clone().unwrap_or_else(|| utopia_storage::mime::detect(&bytes).to_owned());
            if row.is_empty() {
                meta.content_type = Some(mime.clone());
                device.prepare(&path, &mime, chunks, &mut meta).await?;
                if ranged {
                    progress(&mut fields, &mut metadata, &meta, 0);
                    row = super::upload(context, resource, fields.clone()).await?;
                    if site {
                        super::preview(context, resource, &row, true).await?;
                    }
                }
            }
            let count = device.upload_chunk(Body::from(bytes), &path, chunk, chunks, &mut meta).await?;
            if count == 0 {
                return Err(Error::with_message(ErrorType::GeneralServerError, "Failed moving file"));
            }
            if let Some(parts) = meta.parts.as_mut() {
                parts.sort_unstable_keys();
                meta.chunks = Some(parts.len() as i64);
            }
            let count = count.max(uploaded).max(meta.chunks.unwrap_or_default());
            if count != chunks {
                let mut changes = Document::empty();
                progress(&mut changes, &mut metadata, &meta, count);
                return Ok((db.update_document("deployments", &id, changes).await?, false));
            }
            if !device.finalize(&path, chunks, &mut meta).await? {
                return Err(Error::new(ErrorType::GeneralServerError));
            }
            let actual = device.file_size(&path).await? as i64;
            if ranged && actual != size {
                device.delete(&path, false).await?;
                let changes = Document::from_pairs([
                    ("status", "failed".into()),
                    ("sourceChunksUploaded", chunks.into()),
                    ("buildLogs", "Uploaded size does not match the size announced by Content-Range.".into()),
                ])?;
                db.update_document("deployments", &id, changes).await?;
                return Err(invalid());
            }
            progress(&mut fields, &mut metadata, &meta, count);
            fields.put("sourceSize", actual.into());
            fields.put("totalSize", actual.into());
            let fresh = row.is_empty();
            if !fresh {
                row.set_many(fields.array_copy())?;
                fields = row;
            }
            let deployment = super::submit(context, resource, fields, timeout, None).await?;
            if fresh && site {
                super::preview(context, resource, &deployment, true).await?;
            }
            Ok((deployment, true))
        })
        .await?;
    let Some(result) = outcome else {
        context.retry_after(5);
        return Err(Error::with_message(ErrorType::GeneralRateLimitExceeded, "Deployment upload is busy. Try again."));
    };
    let (deployment, completed) = result?;
    if completed {
        context.event_param(if site { "siteId" } else { "functionId" }, resource.id());
        context.event_param("deploymentId", deployment.id());
    } else {
        context.events().event = Some(String::new());
    }
    let mut response = model::render_one(context.render(), &DEPLOYMENT, &deployment, &[])?;
    response.set_status(StatusCode::ACCEPTED);
    Ok(response)
}

fn progress(fields: &mut Document, metadata: &mut Map<String, Json>, meta: &Metadata, count: i64) {
    apply_device_metadata(metadata, meta);
    fields.put(
        "sourceMetadata",
        utopia_database::value::from_plain(php_std::Value::from_json(&Json::Object(metadata.clone()))),
    );
    fields.put("sourceChunksUploaded", count.into());
}
