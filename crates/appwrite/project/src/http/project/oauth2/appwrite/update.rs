use crate::http::project::*;

params! { spec Params {
    param!("clientId", Field::NullableText, "'Client ID' of Appwrite OAuth2 app. For example: 6a42000000000000b5a0"),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Appwrite OAuth2 app. For example: b86afd000000000000000000000000000000000000000000000000000ced5f93"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/appwrite",
    namespace: "project",
    name: "updateProjectOAuth2Appwrite", sdk: "updateOAuth2Appwrite",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Appwrite",
    description: "Update the project OAuth2 Appwrite configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Appwrite")],
    serve: Php,
);
