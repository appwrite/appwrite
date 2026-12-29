use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of Autodesk OAuth2 app. For example: 5zw90v00000000000000000000kVYXN7"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Autodesk OAuth2 app. For example: 7I000000000000MW"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/autodesk",
    namespace: "project",
    name: "updateProjectOAuth2Autodesk", sdk: "updateOAuth2Autodesk",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Autodesk",
    description: "Update the project OAuth2 Autodesk configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Autodesk")],
    serve: Php,
);
