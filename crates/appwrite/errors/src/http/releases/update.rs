use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

use super::{GROUPS, STATUSES, find, refusal, released, search};
use crate::http::inputs::{NewChoice, NewDate, NewText};
use crate::model::{RELEASES, Release};

params! { Params {
    id: param!("releaseId", ProjectUid, "Release ID."),
    environment: param!("environment", NewText(64), "Environment the release is deployed to, such as `production`."),
    deployment: param!("deploymentId", NewText(36), "ID of the Appwrite deployment the release is."),
    commit: param!("commit", NewText(64), "Commit hash the release was built from."),
    url: param!("url", NewText(2048), "Link to the release, such as its changelog."),
    date: param!("dateReleased", NewDate, "When the release went out, in ISO 8601 format. Releases are ordered by it."),
    status: param!("status", NewChoice(STATUSES, "ErrorReleaseStatus"), "Release status."),
    notes: param!("notes", NewText(16384), "Release notes."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/errors/releases/:releaseId",
    namespace: "errors", name: "updateRelease", sdk: "updateRelease",
    scopes: &["errors.write"],
    audit: Some(Audit { event: "release.update", resource: "release/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update release",
    description: "/docs/references/errors/update-release.md",
    group: "releases", auth: &["Admin", "Key"],
    params: Params, responses: &[ok!("errorRelease")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id, environment, deployment, commit, url, date, status, notes } = params;

    let db = ctx.db()?;
    let mut release = find(&db, &id).await?;
    let mut changes = utopia_database::Document::default();
    for (key, value) in [
        ("environment", environment),
        ("deploymentId", deployment),
        ("commit", commit),
        ("url", url),
        ("status", status),
        ("notes", notes),
    ] {
        if let Some(value) = value {
            changes.put(key, value.as_str().into());
            release.put(key, value.as_str().into());
        }
    }
    if let Some(date) = date {
        released(&mut changes, &date);
    }
    if changes.is_empty() {
        return Ok(ctx.ok(&Release::from(&release)));
    }
    changes.put("search", search(&release).as_str().into());

    let release = db.update_document(RELEASES, &id, changes).await.map_err(refusal)?;

    Ok(ctx.ok(&Release::from(&release)))
}
