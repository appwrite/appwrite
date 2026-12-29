use super::get::team_or_404;
use appwrite_core::database::documents::{Membership, Team};
use appwrite_core::database::reported;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Route};
use appwrite_core::response::TeamModel;
use appwrite_core::{Error, ErrorType, Result, params};
use async_trait::async_trait;
use utopia_database::collection::DOCUMENT_SECURITY;
use utopia_database::database::{BATCH_SIZE, Callback};
use utopia_database::validator::authorization::Input;
use utopia_database::{Database, Document, PermissionType, Query, Value};
use utopia_http::Response;

use crate::WRITE;

/// How many members one transaction removes.
const MEMBERS: i64 = 25;

params! { Params {
    team_id: param!("teamId", Uid, "Team ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/teams/:teamId",
    name: "deleteTeam",
    sdk: "delete",
    scopes: WRITE,
    summary: "Delete team",
    description: "Delete a team using its ID. Only team members with the owner role can delete the team.",
    group: "teams",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    event: "teams.[teamId].delete",
    audit: Audit { event: "team.delete", resource: "team/{request.teamId}" },
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let team = team_or_404(context, &params.team_id).await?;
    let db = context.db()?;

    let payload = php_std::Value::Array(team.document.plain_copy())
        .try_to_json()
        .ok_or_else(|| Error::new(ErrorType::GeneralServerError))?;

    context.commit();
    // The caller's membership stays until the team goes, so the caller can repeat a delete that
    // stopped between batches.
    let caller = context.user().map(|user| user.sequence.to_string());
    loop {
        let mut queries = vec![Membership::for_team(&team), Query::limit(MEMBERS)];
        if let Some(caller) = &caller {
            queries.push(Query::not_equal("userInternalId", caller.as_str()));
        }
        let users = remove(&db, &team, queries, false).await??;
        purge(&db, &users).await?;
        if users.is_empty() {
            break;
        }
    }
    let last = remove(&db, &team, vec![Membership::for_team(&team)], true).await;
    // An error after the commit still leaves the team gone, with its cleanup to queue.
    let users = match last {
        Err(error) if !db.failed_after_commit(&error) => return Err(error.into()),
        Ok(Err(refused)) => return Err(refused),
        Ok(Ok(users)) => Ok(users),
        Err(error) => Err(error),
    };
    if context.project().is_console() {
        context.queue_delete("teams_projects", payload.clone());
    }
    context.queue_delete("document", payload);
    purge(&db, &users?).await?;
    context.event_param("teamId", team.id.clone());
    let attributes = context.team_attributes();
    let extension = context.team_model(&team);
    context.event_payload(&TeamModel { team: &team, attributes, extension: extension.as_deref() });

    Ok(context.no_content())
}

/// Removes the memberships `queries` match, and the team itself when `whole`, in one transaction
/// under the team's lock, which a joining member takes too. Clears the members' cached users as
/// its last step and returns their IDs.
async fn remove(
    db: &Database,
    team: &Team,
    queries: Vec<Query>,
    whole: bool,
) -> utopia_database::Result<Result<Vec<String>>> {
    Box::pin(db.with_transaction(|| {
        let queries = queries.clone();
        Box::pin(async move {
            let row = db.authorization().skip(db.get_document("teams", &team.id, Vec::new(), true)).await?;
            let locked = Team::from(&row);
            if row.is_empty() || locked.sequence != team.sequence {
                return Ok(Err(Error::new(ErrorType::TeamNotFound)));
            }
            authorize(db, &row).await?;
            let mut removed = Removed::default();
            db.authorization()
                .skip(db.delete_documents("memberships", queries, BATCH_SIZE, Some(&mut removed)))
                .await?;
            let left = removed.confirmed.min(locked.total);
            if whole {
                if !db.delete_document("teams", &team.id).await? {
                    return Err(utopia_database::Error::database("The locked team was not deleted."));
                }
            } else if left > 0 {
                db.authorization()
                    .skip(db.decrease_document_attribute(
                        "teams",
                        &team.id,
                        "total",
                        Value::from(left),
                        Some(Value::from(0)),
                    ))
                    .await?;
            }
            for user in &removed.users {
                db.silent(db.purge_cached_document("users", user)).await?;
            }
            Ok(Ok(removed.users))
        })
    }))
    .await
}

/// The check `delete_document` makes, before the first member is removed.
async fn authorize(db: &Database, team: &Document) -> utopia_database::Result<()> {
    let collection = db.silent(db.get_collection("teams")).await?;
    let mut permissions = collection.permissions_by_type(PermissionType::Delete)?;
    if collection.get(DOCUMENT_SECURITY).is_some_and(Value::truthy) {
        permissions.extend(team.permissions_by_type(PermissionType::Delete)?);
    }
    let authorization = db.authorization();
    if !authorization.is_valid(&Input::new(PermissionType::Delete, permissions)) {
        return Err(utopia_database::Error::authorization(authorization.description()));
    }
    Ok(())
}

/// Purges every user's cache entry again, for the listeners, and then returns the first failure.
async fn purge(db: &Database, users: &[String]) -> Result<()> {
    let mut failure = None;
    for user in users {
        if let Err(error) = reported(db.purge_cached_document("users", user)).await {
            failure.get_or_insert(error);
        }
    }
    failure.map_or(Ok(()), |error| Err(error.into()))
}

#[derive(Default)]
struct Removed {
    users: Vec<String>,
    confirmed: i64,
}

#[async_trait]
impl Callback<Document> for Removed {
    async fn call(&mut self, membership: Document) -> utopia_database::Result<()> {
        let membership = Membership::from(&membership);
        self.confirmed += i64::from(membership.confirm == Some(true));
        self.users.push(membership.user_id);
        Ok(())
    }
}
