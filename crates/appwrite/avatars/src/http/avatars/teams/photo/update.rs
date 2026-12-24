use utopia_http::Method;

use appwrite_core::database::documents::Team;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::response::TeamModel;
use appwrite_core::{Result, params, route};

use crate::http::avatars::params::Photo;
use crate::http::avatars::teams::photo::team;
use crate::http::avatars::{AUTH, TEAM, TEAM_PHOTO, WRITES};
use crate::photos::{self, Current, Owner};

params! { Params {
    team_id: param!("teamId", Uid, "Team ID."),
    file: param!("file", Photo, "Binary image file of at most 5MB. Allowed file types are png, jpg, jpeg, and webp."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/avatars/teams/:teamId/photo",
    namespace: "avatars", name: "updateTeamPhoto", sdk: "updateTeamPhoto",
    scopes: &["teams.write"],
    event: Some("teams.[teamId].update"),
    audit: Some(Audit { event: "team.update", resource: "team/{request.teamId}" }),
    groups: TEAM, labels: Labels { abuse: WRITES, ..TEAM_PHOTO },
    summary: "Update photo",
    description: "Update the photo of a team. Updating an already customized photo replaces it. The image must be at most 5MB and is sent in a single request.",
    auth: AUTH, method_type: "upload", content_type: "application/json",
    params: Params, responses: &[(200, "team")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { team_id, file } = params;
    let current = Current::of(&team(ctx, &team_id).await?.document);
    let (photo, mime_type) = photos::sent(file).await?;
    let team = Team::from(&photos::replace(ctx, Owner::Team, &team_id, current, photo, mime_type).await?);

    ctx.event_param("teamId", team.id.clone());
    let attributes = ctx.team_attributes();
    let extension = ctx.team_model(&team);
    Ok(ctx.ok(&TeamModel { team: &team, attributes, extension: extension.as_deref() }))
}
