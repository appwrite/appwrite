use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of Twitch OAuth2 app. For example: vvi0in000000000000000000ikmt9p"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Twitch OAuth2 app. For example: pmapue000000000000000000zylw3v"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/twitch",
    namespace: "project",
    name: "updateProjectOAuth2Twitch", sdk: "updateOAuth2Twitch",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Twitch",
    description: "Update the project OAuth2 Twitch configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Twitch")],
    serve: Php,
);
