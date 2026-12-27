use crate::unported::Unported;
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::filters;
use appwrite_core::platform::params::Queries;
use appwrite_core::platform::{ActionContext, Group, Reply};
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::Query;

pub mod delete;
pub mod get;
pub mod list;
pub mod update;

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
    let row = selected(ctx, project).await?;
    Ok(ctx.ok(&ctx.project_answer(&row)?))
}

async fn selected(ctx: &ActionContext<'_>, project: &str) -> Result<utopia_database::Document> {
    let (_, sequence) = ctx.team().await?.ok_or_else(|| Error::new(ErrorType::TeamNotFound))?;
    let db = ctx.platform_db()?;
    let row = db.get_document("projects", project, Vec::new(), false).await?;
    if row.is_empty() || row.string_or_empty("teamInternalId") != sequence {
        return Err(Error::new(ErrorType::ProjectNotFound));
    }
    Ok(row)
}

pub async fn rename(
    ctx: &mut ActionContext<'_>,
    project: &str,
    name: &str,
    visible: fn(&utopia_database::Document) -> bool,
) -> Result<Reply> {
    if ctx.render().before(1, 9, 5) {
        return Err(ctx.refuse(Unported::ProjectFormat));
    }
    let row = selected(ctx, project).await?;
    if !visible(&row) {
        return Err(Error::new(ErrorType::ProjectNotFound));
    }
    let db = ctx.platform_db()?;
    let mut changes = utopia_database::Document::default();
    changes.put("name", name.into());
    changes.put("search", format!("{project} {name}").as_str().into());
    ctx.commit();
    let updated = db.update_document("projects", row.id(), changes).await?;
    ctx.forget_project_by_id(&db, row.id()).await?;
    Ok(ctx.ok(&ctx.project_answer(&updated)?))
}

async fn delete(ctx: &mut ActionContext<'_>, project: &str) -> Result<Reply> {
    let db = ctx.platform_db()?;
    // The job of an earlier attempt may already have removed the keys that open the row. Found, not
    // fetched by ID: that would cache the unopened row for every other reader.
    let mut skipped = filters::names(filters::PROJECTS_SUBQUERIES);
    skipped.push("encrypt".to_owned());
    let (_, sequence) = ctx.team().await?.ok_or_else(|| Error::new(ErrorType::TeamNotFound))?;
    let read = db.find_one("projects", vec![Query::equal("$id", [project])]);
    let row = db.skip_filters(Some(skipped.as_slice()), read).await?;
    if row.is_empty() || row.string_or_empty("teamInternalId") != sequence {
        return Err(Error::new(ErrorType::ProjectNotFound));
    }
    let payload = php_std::Value::Array(row.plain_copy())
        .try_to_json()
        .ok_or_else(|| Error::new(ErrorType::GeneralServerError))?;
    let target = appwrite_core::database::Project::from(&row);
    let message = appwrite_core::event::delete_message(&target.message_payload(), "document", payload);
    ctx.commit();
    // Enqueued first: a failed publish leaves the project in place to retry.
    ctx.enqueue_required(&ctx.config().queue_deletes, &message).await?;
    let removal = db.skip_filters(Some(skipped.as_slice()), db.delete_document("projects", row.id()));
    if !db.authorization().skip(removal).await? {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove project from DB"));
    }
    ctx.forget_local_project(row.id());
    Ok(ctx.no_content())
}
