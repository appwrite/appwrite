use appwrite_core::platform::params::{ProjectCustomId, RequiredText, Text};
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Result, params, route};
use utopia_database::Document;
use utopia_http::Method;

use super::{GROUPS, STATUSES, refusal, released, search};
use crate::http::inputs::{Choice, Date};
use crate::model::{RELEASES, Release};

params! { Params {
    id: param!("releaseId", ProjectCustomId, "Release ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    version: param!("version", RequiredText(128), "Release version, as error events name it in `release`. Unique per environment."),
    environment: param!("environment", Text(64, ""), "Environment the release is deployed to, such as `production`."),
    deployment: param!("deploymentId", Text(36, ""), "ID of the Appwrite deployment the release is."),
    commit: param!("commit", Text(64, ""), "Commit hash the release was built from."),
    url: param!("url", Text(2048, ""), "Link to the release, such as its changelog."),
    date: param!("dateReleased", Date, "When the release went out, in ISO 8601 format. Releases are ordered by it, so resolving an issue in a release keeps events of older ones from reopening it. Defaults to now."),
    status: param!("status", Choice(STATUSES, "ErrorReleaseStatus"), "Release status."),
    notes: param!("notes", Text(16384, ""), "Release notes."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/errors/releases",
    namespace: "errors", name: "createRelease", sdk: "createRelease",
    scopes: &["errors.write"],
    audit: Some(Audit { event: "release.create", resource: "release/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Create release",
    description: "/docs/references/errors/create-release.md",
    group: "releases", auth: &["Admin", "Key"],
    params: Params, responses: &[(201, "errorRelease")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id, version, environment, deployment, commit, url, date, status, notes } = params;

    let id = if id == "unique()" { appwrite_core::database::unique_id() } else { id };
    let mut release = Document::default();
    release.put("$id", id.as_str().into());
    release.put("version", version.as_str().into());
    release.put("environment", environment.as_str().into());
    release.put("deploymentId", deployment.as_str().into());
    release.put("commit", commit.as_str().into());
    release.put("url", url.as_str().into());
    release.put("status", status.as_str().into());
    release.put("notes", notes.as_str().into());
    released(&mut release, &date);
    release.put("search", search(&release).as_str().into());

    let db = ctx.db()?;
    let release = db.create_document(RELEASES, release).await.map_err(refusal)?;

    Ok(ctx.created(&Release::from(&release)))
}
