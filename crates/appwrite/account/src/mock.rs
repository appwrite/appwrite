//! The mock OAuth2 provider's token and user endpoints (`Modules/Mock/Http/Mock/Tests/General/
//! OAuth2/{Token,User}`): what the `mock` providers ([`crate::oauth2`]) talk to on
//! `http://localhost`, which in the Rust container is this process. The e2e suites sign in with
//! them; the binary registers the module in development only.

use serde_json::{Value as Json, json};
use utopia_http::{Response, StatusCode};
use utopia_validators::object::{Text, WhiteList};

use appwrite_core::platform::{Context, Group, Labels, Module, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::PUBLIC;
use crate::links::Redirect;

/// The Mock module's OAuth2 provider.
pub struct Mock;

const GROUPS: &[Group] = &[Group::Mock];

const fn route(path: &'static str, name: &'static str, action: appwrite_core::platform::Action) -> Route {
    Route {
        method: utopia_http::Method::GET,
        path,
        aliases: &[],
        name,
        namespace: "",
        sdk_method: "",
        scopes: PUBLIC,
        event: None,
        audit: None,
        groups: GROUPS,
        labels: Labels::NONE,
        action,
    }
}

pub const TOKEN: Route = route("/v1/mock/tests/general/oauth2/token", "getOAuth2Token", appwrite_core::action!(token));
pub const USER: Route = route("/v1/mock/tests/general/oauth2/user", "getOAuth2User", appwrite_core::action!(user));
pub const USER_UNVERIFIED: Route = route(
    "/v1/mock/tests/general/oauth2/user-unverified",
    "getOAuth2UserUnverified",
    appwrite_core::action!(user_unverified),
);
pub const USER_NO_EMAIL: Route =
    route("/v1/mock/tests/general/oauth2/user-no-email", "getOAuth2UserNoEmail", appwrite_core::action!(user_no_email));

impl Module for Mock {
    fn name(&self) -> &'static str {
        "mock"
    }

    fn routes(&self) -> Vec<Route> {
        vec![TOKEN, USER, USER_UNVERIFIED, USER_NO_EMAIL]
    }
}

/// `GENERAL_MOCK` with `message`.
fn mock(message: &'static str) -> Error {
    Error::with_message(ErrorType::GeneralMock, message)
}

/// `$response->json($payload)`.
fn respond(payload: &Json) -> Response {
    let body = php_std::json::to_string(payload, php_std::json::Flags::NONE).unwrap_or_default();
    Response::json_bytes(StatusCode::OK, body.into_bytes())
}

/// `GET /v1/mock/tests/general/oauth2/token`: the tokens for code `abcdef` or refresh token
/// `tuvwxyz` of client `1` (or `canonical-<id>`, whose access token names that user) with
/// secret `123456`.
pub async fn token(context: &mut Context) -> Result<Response> {
    let client_id = context.required_str("client_id", &Text::new(100))?;
    let client_secret = context.required_str("client_secret", &Text::new(100))?;
    let grant_type = context
        .optional_str("grant_type", "authorization_code", &WhiteList::new(&["refresh_token", "authorization_code"]))?
        .unwrap_or_default();
    let validator = Redirect::of(context);
    context.optional_str("redirect_uri", "", &validator)?;
    let code = context.optional_str("code", "", &Text::new(100))?.unwrap_or_default();
    let refresh_token = context.optional_str("refresh_token", "", &Text::new(100))?.unwrap_or_default();

    let canonical = client_id.starts_with("canonical-");
    if client_id != "1" && !canonical {
        return Err(mock("Invalid client ID"));
    }
    if client_secret != "123456" {
        return Err(mock("Invalid client secret"));
    }
    let access = if canonical { client_id.clone() } else { "123456".to_owned() };
    match grant_type.as_str() {
        "authorization_code" => {
            if code != "abcdef" {
                return Err(mock("Invalid token"));
            }
            Ok(respond(&json!({"access_token": access, "refresh_token": "tuvwxyz", "expires_in": 14400})))
        }
        "refresh_token" => {
            if refresh_token != "tuvwxyz" {
                return Err(mock("Invalid refresh token"));
            }
            let access = if canonical { client_id } else { "refreshed-123456".to_owned() };
            Ok(respond(&json!({"access_token": access, "refresh_token": "tuvwxyz", "expires_in": 14400})))
        }
        _ => Err(mock("Invalid grant type")),
    }
}

/// `GET /v1/mock/tests/general/oauth2/user`: the user of access token `123456`,
/// `refreshed-123456` or `canonical-<id>`.
pub async fn user(context: &mut Context) -> Result<Response> {
    let token = context.required_str("token", &Text::new(100))?;
    let user = if token == "123456" {
        json!({
            "id": 1,
            "name": "User Name",
            "email": "useroauth@localhost.test",
            "verified": true,
            "photo": "http://localhost/v1/mock/tests/general/oauth2/photo",
        })
    } else if token == "refreshed-123456" {
        json!({
            "id": 1,
            "name": "User Name",
            "email": "useroauth@localhost.test",
            "verified": true,
            "photo": "http://localhost/v1/mock/tests/general/oauth2/photo-refreshed",
        })
    } else if let Some(id) = token.strip_prefix("canonical-") {
        // Any address only in development, where the e2e suite runs.
        let development = utopia_system::env_or("_APP_ENV", "development") == "development";
        let email = if id.contains('@') && development { id.to_owned() } else { format!("oauth.{id}@gmail.com") };
        json!({
            "id": id,
            "name": "Canonical Email User",
            "email": email,
            "verified": true,
            "photo": "http://localhost/v1/mock/tests/general/oauth2/photo",
        })
    } else {
        return Err(mock("Invalid token"));
    };
    Ok(respond(&user))
}

/// `GET /v1/mock/tests/general/oauth2/user-unverified`: a user whose address is not verified.
pub async fn user_unverified(context: &mut Context) -> Result<Response> {
    let token = context.required_str("token", &Text::new(100))?;
    if token != "123456" {
        return Err(mock("Invalid token"));
    }
    Ok(respond(&json!({
        "id": 2,
        "name": "User Name Unverified",
        "email": "useroauthunverified@localhost.test",
        "verified": false,
    })))
}

/// `GET /v1/mock/tests/general/oauth2/user-no-email`: a user without an address.
pub async fn user_no_email(context: &mut Context) -> Result<Response> {
    let token = context.required_str("token", &Text::new(100))?;
    if token != "123456" {
        return Err(mock("Invalid token"));
    }
    Ok(respond(&json!({"id": 3, "name": "User Name NoEmail"})))
}
