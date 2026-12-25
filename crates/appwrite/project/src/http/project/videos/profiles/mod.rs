use appwrite_core::{Error, ErrorType, Result};
use utopia_database::{Database, Document, Kind};

pub mod create;
pub mod delete;
pub mod get;
pub mod list;
pub mod update;

const COLLECTION: &str = "videosProfiles";

async fn find(db: &Database, id: &str) -> Result<Document> {
    let profile = db.authorization().skip(db.get_document(COLLECTION, id, Vec::new(), false)).await?;
    if profile.is_empty() {
        return Err(Error::new(ErrorType::VideoProfileNotFound));
    }

    Ok(profile)
}

/// Renditions are encoded with 4:2:0 chroma, which needs even dimensions.
fn even(param: &str, value: i64) -> Result<()> {
    if value % 2 != 0 {
        return Err(Error::invalid_param(param, "Value must be an even number."));
    }

    Ok(())
}

fn kilobits(param: &str, bits: i64) -> Result<i64> {
    if bits % 1000 != 0 {
        return Err(Error::invalid_param(param, "Value must be in bits per second and a multiple of 1000"));
    }

    Ok(bits / 1000)
}

fn refusal(error: utopia_database::Error) -> Error {
    if error.is_a(Kind::Duplicate) {
        return Error::new(ErrorType::VideoProfileAlreadyExists);
    }

    error.into()
}
