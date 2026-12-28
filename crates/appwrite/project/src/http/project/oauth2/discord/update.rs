use crate::http::project::*;

params! { spec Params {
    param!("clientId", Field::NullableText, "'Client ID' of Discord OAuth2 app. For example: 950722000000343754"),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Discord OAuth2 app. For example: YmPXnM000000000000000000002zFg5D"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
    param!(
        "prompt",
        Field::DiscordPrompt,
        "Array with at most one Discord OAuth2 prompt value. \"none\" means: skip the authorization screen for users who already authorized the app with the requested scopes. \"consent\" means: ask users who already authorized the app to approve it again. Pass an empty array to use the Discord default."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/discord",
    namespace: "project",
    name: "updateProjectOAuth2Discord", sdk: "updateOAuth2Discord",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Discord",
    description: "Update the project OAuth2 Discord configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Discord")],
    serve: Php,
);
