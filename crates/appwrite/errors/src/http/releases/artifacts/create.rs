use appwrite_core::database::{documents::Attributes, unique_id};
use appwrite_core::platform::params::{ProjectUid, RequiredText};
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, device, params, route};
use sha2::{Digest, Sha256};
use utopia_database::{Document, Kind};
use utopia_http::Method;

use super::path;
use crate::http::inputs::Upload;
use crate::http::releases::{GROUPS, find};
use crate::model::{ARTIFACTS, Artifact};
use crate::sourcemaps;

params! { Params {
    release_id: param!("releaseId", ProjectUid, "Release ID."),
    name: param!("name", RequiredText(2048), "Name the source map is matched by: the URL of the minified file it maps, such as `https://example.com/assets/index-BdF3kq9x.js.map`, or its path after `~` for any origin, such as `~/assets/index-BdF3kq9x.js.map`. The `.map` suffix is optional. Uploading the same name again replaces the file."),
    file: param!("file", Upload, "Source map file, at most 12MB. A map with a `debugId` is also matched by events that send the same Debug ID."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/errors/releases/:releaseId/artifacts",
    namespace: "errors", name: "createArtifact", sdk: "createArtifact",
    scopes: &["errors.write"],
    audit: Some(Audit { event: "artifact.create", resource: "release/{request.releaseId}/artifact/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Create artifact",
    description: "/docs/references/errors/create-artifact.md",
    group: "releases", auth: &["Admin", "Key"], method_type: "upload",
    params: Params, responses: &[(201, "errorArtifact")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { release_id, name, file } = params;

    let db = ctx.db()?;
    find(&db, &release_id).await?;
    let bytes = utopia_async::fs::read(&file.path).await.map_err(|_| Error::new(ErrorType::StorageInvalidFile))?;
    let map = sourcemaps::parse(&bytes).map_err(|e| Error::with_message(ErrorType::ErrorsArtifactInvalid, e))?;
    // One artifact per name in a release, so a CLI can upload a build again and replace its maps.
    let id = hex::encode(&Sha256::digest(format!("{release_id}\0{name}"))[..16]);
    let file_id = unique_id();

    let mut artifact = Document::default();
    artifact.put("releaseId", release_id.as_str().into());
    artifact.put("type", sourcemaps::SOURCEMAP.into());
    artifact.put("name", name.as_str().into());
    artifact.put("debugId", sourcemaps::map_debug_id(&map).as_str().into());
    artifact.put("fileId", file_id.as_str().into());
    artifact.put("size", (bytes.len() as i64).into());
    artifact.put("checksum", hex::encode(Sha256::digest(&bytes)).as_str().into());

    let device = device::errors(&ctx.project().id)?;
    ctx.commit();
    device.write(&path(device.as_ref(), &release_id, &file_id), bytes.into(), "application/json").await?;

    let previous = db.get_document(ARTIFACTS, &id, Vec::new(), false).await?;
    let stored = if previous.is_empty() {
        let mut created = artifact.clone();
        created.put("$id", id.as_str().into());
        match db.create_document(ARTIFACTS, created).await {
            // Another upload of the same name won the race: this one replaces it.
            Err(error) if error.is_a(Kind::Duplicate) => db.update_document(ARTIFACTS, &id, artifact).await,
            result => result,
        }
    } else {
        db.update_document(ARTIFACTS, &id, artifact).await
    };
    let stored = match stored {
        Ok(stored) => stored,
        Err(error) => {
            let _ = device.delete(&path(device.as_ref(), &release_id, &file_id), false).await;
            return Err(error.into());
        }
    };
    let replaced = previous.string_or_empty("fileId");
    if !replaced.is_empty() && replaced != file_id {
        // The new file is live; a leftover is removed with the release.
        let _ = device.delete(&path(device.as_ref(), &release_id, &replaced), false).await;
    }

    Ok(ctx.created(&Artifact::from(&stored)))
}
