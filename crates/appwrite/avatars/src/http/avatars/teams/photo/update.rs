use crate::http::avatars::*;

params! { spec Params {
    param!("teamId", Uid, "Team ID."),
    param!("file", Field::File, "Binary image file of at most 5MB. Allowed file types are png, jpg, jpeg, and webp."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/avatars/teams/:teamId/photo",
    namespace: "avatars", name: "updateTeamPhoto", sdk: "updateTeamPhoto",
    scopes: &["teams.write"], groups: TEAM, labels: PHOTO_WRITE,
    summary: "Update photo",
    description: "Update the photo of a team. Updating an already customized photo replaces it. The image must be at most 5MB and is sent in a single request.",
    auth: AUTH, method_type: "upload", content_type: "application/json",
    params: Params, responses: &[(200, "team")],
    serve: Php,
);
