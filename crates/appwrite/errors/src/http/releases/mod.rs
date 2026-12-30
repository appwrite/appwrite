//! Releases, in service order.
use appwrite_core::platform::{Group, Route};
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Kind};

use crate::model::RELEASES;

mod artifacts;
mod create;
mod delete;
mod get;
mod list;
mod update;

const GROUPS: &[Group] = &[Group::Api, Group::Errors];

const STATUSES: &[&str] = &["active", "archived"];

pub const ROUTES: &[Route] = &[
    create::ROUTE,
    list::ROUTE,
    get::ROUTE,
    update::ROUTE,
    delete::ROUTE,
    artifacts::create::ROUTE,
    artifacts::list::ROUTE,
    artifacts::get::ROUTE,
    artifacts::delete::ROUTE,
];

async fn find(db: &Database, id: &str) -> Result<Document> {
    let release = db.get_document(RELEASES, id, Vec::new(), false).await?;
    if release.is_empty() {
        return Err(Error::new(ErrorType::ErrorsReleaseNotFound));
    }
    Ok(release)
}

fn refusal(error: utopia_database::Error) -> Error {
    if error.is_a(Kind::Duplicate) {
        return Error::new(ErrorType::ErrorsReleaseAlreadyExists);
    }
    error.into()
}

/// What `dateReleased` and `ordinal` are set to for a release made at `date`, now when empty.
fn released(document: &mut Document, date: &str) {
    let at = Timestamp::parse(date).unwrap_or_else(Timestamp::now);
    document.put("dateReleased", at.into());
    document.put(crate::issue::RELEASE_ORDINAL, at.unix().into());
}

fn search(document: &Document) -> String {
    use appwrite_core::database::documents::Attributes;
    [
        document.id().to_owned(),
        document.string_or_empty("version"),
        document.string_or_empty("environment"),
        document.string_or_empty("commit"),
        document.string_or_empty("deploymentId"),
    ]
    .join(" ")
}
