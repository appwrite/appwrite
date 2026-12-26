use crate::unported::Unported;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::params::Queries;
use appwrite_core::platform::{ActionContext, Group, Reply};
use appwrite_core::{Error, ErrorType, Result};

pub mod get;
pub mod list;

const GROUPS: &[Group] = &[Group::Api, Group::Organization];
const AUTH: &[&str] = &["Admin", "Key", "Organization"];

async fn list(ctx: &mut ActionContext<'_>, queries: Queries, search: &str, total: bool) -> Result<Reply> {
    let (_, sequence) = ctx.team().await?.ok_or_else(|| Error::new(ErrorType::TeamNotFound))?;
    crate::list_projects(ctx, queries.into_inner(), search, total, Some(sequence)).await
}

async fn get(ctx: &mut ActionContext<'_>, project: &str) -> Result<Reply> {
    if ctx.render().before(1, 9, 5) {
        return Err(ctx.refuse(Unported::ProjectFormat));
    }
    let (_, sequence) = ctx.team().await?.ok_or_else(|| Error::new(ErrorType::TeamNotFound))?;
    let db = ctx.platform_db()?;
    let row = db.get_document("projects", project, Vec::new(), false).await?;
    if row.is_empty() || row.string_or_empty("teamInternalId") != sequence {
        return Err(Error::new(ErrorType::ProjectNotFound));
    }
    Ok(ctx.ok(&ctx.project_answer(&row)?))
}
