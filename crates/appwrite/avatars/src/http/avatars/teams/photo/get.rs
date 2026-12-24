use utopia_http::Method;

use appwrite_core::avatars::AvatarRange;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Reply, Route};
use appwrite_core::{Result, params, route};

use crate::http::avatars::inputs::PhotoFormat;
use crate::http::avatars::teams::photo::team;
use crate::http::avatars::{AUTH, GROUPS, LOCATION_AUTH, PHOTO_CACHE_CONTROL, TEAM_PHOTO};
use crate::photos::{self, Owner, Rendition};
use crate::render;

params! { Params {
    team_id: param!("teamId", Uid, "Team ID."),
    width: param!("width", AvatarRange(256, 0, 2000), "Output image width in pixels. Pass an integer between 0 and 2000. Defaults to 256."),
    height: param!("height", AvatarRange(256, 0, 2000), "Output image height in pixels. Pass an integer between 0 and 2000. Defaults to 256."),
    quality: param!("quality", AvatarRange(100, 0, 100), "Output image quality between 0 and 100. Defaults to 100."),
    output: param!("output", PhotoFormat, "Output image format. Defaults to 'png'."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/avatars/teams/:teamId/photo",
    namespace: "avatars", name: "getTeamPhoto", sdk: "getTeamPhoto",
    scopes: &["teams.read"], groups: GROUPS, labels: TEAM_PHOTO,
    summary: "Get photo",
    description: "Returns the photo of a team: the uploaded photo (see avatars.updateTeamPhoto), else the initials of the team name, else a built-in static placeholder.",
    auth: AUTH, method_type: "location", content_type: "image/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { team_id, width, height, quality, output } = params;
    let team = team(ctx, &team_id).await?;
    let photo_id = team.document.string_or_empty("photoId");
    let photo = match photos::uploaded(&ctx.project().id, Owner::Team, &team.id, &photo_id).await? {
        Some(photo) => photo,
        None => photos::drawn(ctx, Owner::Team, team.name.as_deref().unwrap_or_default(), width, height).await?,
    };
    let photo = Rendition { width, height, quality, output }.render(photo, render::limits(ctx)).await;
    Ok(ctx.image(output.mime_type(), photo, PHOTO_CACHE_CONTROL))
}
