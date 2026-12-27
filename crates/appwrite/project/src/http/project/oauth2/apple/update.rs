use crate::http::project::*;

params! { spec Params {
    param!("serviceId", Field::NullableText, "'Service ID' of Apple OAuth2 app. For example: ip.appwrite.app.web"),
    param!("keyId", Field::NullableText, "'Key ID' of Apple OAuth2 app. For example: P4000000N8"),
    param!("teamId", Field::NullableText, "'Team ID' of Apple OAuth2 app. For example: D4000000R6"),
    param!(
        "p8File",
        Field::PrivateKey,
        "Contents of the Apple OAuth2 app .p8 private key file. The secret key wrapped by the PEM markers is 200 characters long. For example: -----BEGIN PRIVATE KEY-----MIGTAg...jy2Xbna-----END PRIVATE KEY-----"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "Browser-based OAuth2 sign-in status. Set to true to enable new session creation through the redirect flow. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid. Has no effect on native sign-in, which is controlled by nativeEnabled only."
    ),
    param!(
        "nativeClientIds",
        Field::NativeClients,
        "App bundle IDs accepted as ID token audiences for native Sign in with Apple. For example: com.example.app. Together with the Services ID, these are the only client IDs whose tokens are trusted. Pass an empty array to clear the list."
    ),
    param!(
        "nativeEnabled",
        Field::NullableFlag,
        "Native Sign in with Apple status. This is the only switch for creating sessions from ID tokens obtained on device and is independent of enabled. Needs a Services ID or at least one native client ID to match tokens against, but no key or team ID: this method verifies a signature rather than redeeming an authorization code."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/apple",
    namespace: "project",
    name: "updateProjectOAuth2Apple", sdk: "updateOAuth2Apple",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Apple",
    description: "Update the project OAuth2 Apple configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Apple")],
    serve: Php,
);
