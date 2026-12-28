use utopia_http::Method;

use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Result, params, route};

use crate::http::avatars::teams::photo::team;
use crate::http::avatars::{AUTH, TEAM, TEAM_PHOTO, WRITES};
use crate::photos::{self, Current, Owner};

params! { Params {
    team_id: param!("teamId", Uid, "Team ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/avatars/teams/:teamId/photo",
    namespace: "avatars", name: "deleteTeamPhoto", sdk: "deleteTeamPhoto",
    scopes: &["teams.write"],
    event: Some("teams.[teamId].update"),
    audit: Some(Audit { event: "team.update", resource: "team/{request.teamId}" }),
    groups: TEAM, labels: Labels { abuse: WRITES, ..TEAM_PHOTO },
    summary: "Delete photo",
    description: "Delete the photo of a team and store the built-in static placeholder in its place. The placeholder is the team's photo from then on, so it takes priority over the initials of the team name until a new photo is uploaded with avatars.updateTeamPhoto.",
    auth: AUTH, content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { team_id } = params;
    let current = Current::of(&team(ctx, &team_id).await?.document);
    let photo = photos::placeholder(Owner::Team).await?;
    photos::replace(ctx, Owner::Team, &team_id, current, photo, "image/png").await?;

    ctx.event_param("teamId", team_id);
    Ok(ctx.no_content())
}
