use crate::http::{ActionContext, Error, ErrorType, Result};

const COLLECTION: &str = "escalations";

/// The `$sequence` of the organization the request names in `X-Appwrite-Organization`.
async fn organization(ctx: &ActionContext<'_>) -> Result<String> {
    let (_, sequence) = ctx.team().await?.ok_or_else(|| Error::new(ErrorType::TeamNotFound))?;
    Ok(sequence)
}

pub mod create;
pub mod delete;
pub mod get;
pub mod list;
pub mod update;
