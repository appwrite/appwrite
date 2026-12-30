use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of Stripe OAuth2 app. For example: ca_UKibXX0000000000000000000006byvR"
    ),
    param!(
        "apiSecretKey",
        Field::ClientSecret,
        "'API Secret Key' of Stripe OAuth2 app. For example: sk_51SfOd000000000000000000000000000000000000000000000000000000000000000000000000000000000000000QGWYfp"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/stripe",
    namespace: "project",
    name: "updateProjectOAuth2Stripe", sdk: "updateOAuth2Stripe",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Stripe",
    description: "Update the project OAuth2 Stripe configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Stripe")],
    serve: Php,
);
