//! Issues and their events and tags, in service order.
use appwrite_core::platform::{Group, Route};
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::{Database, Document};

use crate::model::ISSUES;

mod delete;
mod events;
mod get;
mod list;
mod tags;
mod update;

const GROUPS: &[Group] = &[Group::Api, Group::Errors];

pub const ROUTES: &[Route] = &[
    list::ROUTE,
    get::ROUTE,
    update::ROUTE,
    delete::ROUTE,
    events::list::ROUTE,
    events::get::ROUTE,
    tags::list::ROUTE,
    tags::get::ROUTE,
];

async fn find(db: &Database, id: &str) -> Result<Document> {
    let issue = db.get_document(ISSUES, id, Vec::new(), false).await?;
    if issue.is_empty() {
        return Err(Error::new(ErrorType::ErrorsIssueNotFound));
    }
    Ok(issue)
}
