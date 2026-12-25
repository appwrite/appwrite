use crate::http::project::*;

params! { spec Params {
    param!("clientId", Field::NullableText, "'Client ID' of Keycloak OAuth2 app. For example: appwrite-o0000000st-app"),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Keycloak OAuth2 app. For example: jdjrJd00000000000000000000HUsaZO"
    ),
    param!("endpoint", Field::NullableText, "Domain of Keycloak instance. For example: keycloak.example.com"),
    param!("realmName", Field::NullableText, "Keycloak realm name. For example: appwrite-realm"),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/keycloak",
    namespace: "project",
    name: "updateProjectOAuth2Keycloak", sdk: "updateOAuth2Keycloak",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Keycloak",
    description: "Update the project OAuth2 Keycloak configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Keycloak")],
    serve: Php,
);
