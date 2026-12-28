use crate::http::project::*;

params! { spec Params {
    param!("clientId", Field::NullableText, "'Client ID' of Podio OAuth2 app. For example: appwrite-o0000000st-app"),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Podio OAuth2 app. For example: Rn247T0000000000000000000000000000000000000000000000000000W2zWTN"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/podio",
    namespace: "project",
    name: "updateProjectOAuth2Podio", sdk: "updateOAuth2Podio",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Podio",
    description: "Update the project OAuth2 Podio configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Podio")],
    serve: Php,
);
