use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'OAuth2 app Client ID, or App ID' of GitHub OAuth2 app. For example: e4d87900000000540733. Example of wrong value: 370006"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of GitHub OAuth2 app. For example: 5e07c00000000000000000000000000000198bcc"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
    param!(
        "prompt",
        Field::GithubPrompt,
        "Array of GitHub OAuth2 prompt values. \"select_account\" means: prompt the user to select an account. Pass an empty array to use the GitHub default."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/github",
    namespace: "project",
    name: "updateProjectOAuth2GitHub", sdk: "updateOAuth2GitHub",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 GitHub",
    description: "Update the project OAuth2 GitHub configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Github")],
    serve: Php,
);
