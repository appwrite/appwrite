//! What the variable routes share.
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::database::BATCH_SIZE;
use utopia_database::{Database, Document, Kind};

use crate::model::VariableRow;

pub(super) const COLLECTION: &str = "variables";

pub(super) async fn find(db: &Database, id: &str) -> Result<Document> {
    let variable = VariableRow(db.get_document(COLLECTION, id, Vec::new(), false).await?);
    if !variable.is_of_project() {
        return Err(Error::new(ErrorType::VariableNotFound));
    }

    Ok(variable.0)
}

/// A deployment has the variables of its build, so every function and site needs a new one.
pub(super) async fn mark_outdated(db: &Database) -> Result<()> {
    for collection in ["functions", "sites"] {
        let updates = Document::from_pairs([("live", false.into())])?;
        db.update_documents(collection, updates, Vec::new(), BATCH_SIZE, None).await?;
    }

    Ok(())
}

pub(super) fn search_text(id: &str, key: &str) -> String {
    format!("{id} {key} project")
}

pub(super) fn refusal(error: utopia_database::Error) -> Error {
    if error.is_a(Kind::Duplicate) {
        return Error::new(ErrorType::VariableAlreadyExists);
    }

    error.into()
}
