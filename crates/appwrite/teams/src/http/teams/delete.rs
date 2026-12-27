use super::get::team_or_404;
use appwrite_core::database::documents::{Attributes, Membership};
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Route};
use appwrite_core::response::TeamModel;
use appwrite_core::{Error, ErrorType, Result, params};
use async_trait::async_trait;
use utopia_database::database::{BATCH_SIZE, Callback};
use utopia_database::{Database, Document, Query};
use utopia_http::Response;

use crate::WRITE;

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

    let queries = vec![Membership::for_team(&team), Query::order_asc("", None)];
    let payload = php_std::Value::Array(team.document.plain_copy())
        .try_to_json()
        .ok_or_else(|| Error::new(ErrorType::GeneralServerError))?;

    context.commit();
    // Nothing was removed: the team is gone since it was read.
    if !db.delete_document("teams", &team.id).await? {
        return Err(Error::new(ErrorType::TeamNotFound));
    }
    db.authorization()
        .skip(db.delete_documents("memberships", queries, BATCH_SIZE, Some(&mut PurgeMember { db: &db })))
        .await?;
    if context.project().is_console() {
        context.queue_delete("teams_projects", payload.clone());
    }
    context.queue_delete("document", payload);
    context.event_param("teamId", team.id.clone());
    let attributes = context.team_attributes();
    let extension = context.team_model(&team);
    context.event_payload(&TeamModel { team: &team, attributes, extension: extension.as_deref() });

    Ok(context.no_content())
}

struct PurgeMember<'a> {
    db: &'a Database,
}

#[async_trait]
impl Callback<Document> for PurgeMember<'_> {
    async fn call(&mut self, membership: Document) -> utopia_database::Result<()> {
        self.db.purge_cached_document("users", &membership.string_or_empty("userId")).await
    }
}
