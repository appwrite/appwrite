use crate::http::project::*;

params! { spec Params {
    param!("clientId", Field::NullableText, "'Client ID' of Figma OAuth2 app. For example: byay5H0000000000VtiI40"),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Figma OAuth2 app. For example: yEpOYn0000000000000000004iIsU5"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/figma",
    namespace: "project",
    name: "updateProjectOAuth2Figma", sdk: "updateOAuth2Figma",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Figma",
    description: "Update the project OAuth2 Figma configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Figma")],
    serve: Php,
);
