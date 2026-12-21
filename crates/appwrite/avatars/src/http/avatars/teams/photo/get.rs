use crate::http::avatars::*;

params! { spec Params {
    param!("teamId", Uid, "Team ID."),
    param!("width", Field::Dimension(256), "Output image width in pixels. Pass an integer between 0 and 2000. Defaults to 256."),
    param!("height", Field::Dimension(256), "Output image height in pixels. Pass an integer between 0 and 2000. Defaults to 256."),
    param!("quality", Field::PhotoQuality, "Output image quality between 0 and 100. Defaults to 100."),
    param!("output", Field::Output, "Output image format. Defaults to 'png'."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/avatars/teams/:teamId/photo",
    namespace: "avatars", name: "getTeamPhoto", sdk: "getTeamPhoto",
    scopes: &["teams.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get photo",
    description: "Returns the photo of a team: the uploaded photo (see avatars.updateTeamPhoto), else the initials of the team name, else a built-in static placeholder.",
    auth: AUTH, method_type: "location", content_type: "image/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Php,
);
