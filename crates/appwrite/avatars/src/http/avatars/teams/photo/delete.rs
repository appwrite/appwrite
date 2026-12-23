use crate::http::avatars::*;

params! { spec Params {
    param!("teamId", Uid, "Team ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/avatars/teams/:teamId/photo",
    namespace: "avatars", name: "deleteTeamPhoto", sdk: "deleteTeamPhoto",
    scopes: &["teams.write"], groups: TEAM, labels: PHOTO_WRITE,
    summary: "Delete photo",
    description: "Delete the photo of a team and store the built-in static placeholder in its place. The placeholder is the team's photo from then on, so it takes priority over the initials of the team name until a new photo is uploaded with avatars.updateTeamPhoto.",
    auth: AUTH, content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Php,
);
