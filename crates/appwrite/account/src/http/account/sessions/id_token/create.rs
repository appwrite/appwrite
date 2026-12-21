use appwrite_core::platform::params::{RequiredText, Text};
use appwrite_core::platform::{Labels, Limit, Part, Route};
use appwrite_core::{param, params};

use crate::SESSIONS_WRITE;
use crate::http::fields::Field::{AccessTokenExpiry, IdTokenProvider};

params! { spec Params {
    param!("provider", IdTokenProvider, "OAuth2 provider that issued the ID token. Currently, supported providers are: apple, google."),
    param!("idToken", RequiredText(8192), "OpenID Connect ID token (JWT) obtained natively from the provider, for example via Google Credential Manager or Sign in with Apple."),
    param!("nonce", Text(256, ""), "Raw nonce used when requesting the ID token. Required for Apple, and whenever the token carries a nonce claim, which must match it. Ignored when the provider issued the token without a nonce."),
    param!("accessToken", Text(4096, ""), "Provider access token to store alongside the session for calling provider APIs. Never used for authentication."),
    param!("accessTokenExpiry", AccessTokenExpiry, "Seconds until the provider access token expires, as reported by the provider. Stored so clients can tell when the stored token goes stale."),
    param!("name", Text(128, ""), "User name. Only used when creating a new user and the ID token has no name claim, such as on the first Sign in with Apple authorization."),
} }

const LIMITS: &[Limit] = &[Limit::failures(&[Part::ProjectId, Part::Url, Part::Ip], 10, 3600)];

pub const ROUTE: Route = route!(
    POST "/v1/account/sessions/id-token",
    name: "createIdTokenSession",
    sdk: "createIdTokenSession",
    scopes: SESSIONS_WRITE,
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    summary: "Create ID token session",
    description: "/docs/references/account/create-session-id-token.md",
    group: "sessions",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "session")],
    serve: Php
);
