use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of Spotify OAuth2 app. For example: 6ec271000000000000000000009beace"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Spotify OAuth2 app. For example: db068a000000000000000000008b5b9f"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/spotify",
    namespace: "project",
    name: "updateProjectOAuth2Spotify", sdk: "updateOAuth2Spotify",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Spotify",
    description: "Update the project OAuth2 Spotify configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Spotify")],
    serve: Php,
);
