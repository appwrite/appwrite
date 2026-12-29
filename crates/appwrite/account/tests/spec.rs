//! The OAuth2 routes and the session extension against the PHP actions that serve them
//! (`src/Appwrite/Platform/Modules/Account/Http`), and the mock provider's routes against
//! `src/Appwrite/Platform/Modules/Mock/Http`: method and path, name, SDK namespace and method,
//! scopes, groups and the params in declaration order.

use std::path::{Path, PathBuf};

use appwrite_account::Account;
use appwrite_account::mock::Mock;
use appwrite_core::platform::{Group, Module, Route};

/// A PHP action, as its source declares it.
#[derive(Debug)]
struct Action {
    file: PathBuf,
    method: String,
    name: String,
    namespace: String,
    sdk_name: String,
    scopes: Vec<String>,
    groups: Vec<String>,
    params: Vec<String>,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// The quoted strings after each `marker`.
fn quoted(source: &str, marker: &str) -> Vec<String> {
    source.split(marker).skip(1).filter_map(|rest| rest.split_once('\'').map(|(value, _)| value.to_owned())).collect()
}

/// The values of a label: `'a'` or a constant.
fn label(source: &str, name: &str) -> Vec<String> {
    let marker = format!("->label('{name}', ");
    let Some((_, rest)) = source.split_once(&marker) else { return Vec::new() };
    let value = rest.split_once(')').unwrap().0;
    value.split(',').map(|item| item.trim().trim_matches('\'').to_owned()).filter(|item| !item.is_empty()).collect()
}

/// The actions under `directory` by their path.
fn actions(directory: &Path, found: &mut Vec<(String, Action)>) {
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            actions(&path, found);
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        let Some(http_path) = quoted(&source, "->setHttpPath('").into_iter().next() else { continue };
        let method = source
            .split_once("setHttpMethod(Action::HTTP_REQUEST_METHOD_")
            .and_then(|(_, rest)| rest.split_once(')'))
            .map(|(method, _)| method.to_owned())
            .unwrap_or_default();
        let name = source
            .split_once("function getName()")
            .and_then(|(_, rest)| quoted(rest, "return '").into_iter().next())
            .unwrap_or_default();
        let sdk = source.split_once("new Method(").map(|(_, rest)| rest).unwrap_or_default();
        let groups = source
            .split_once("->groups([")
            .map(|(_, rest)| rest.split_once("])").unwrap().0)
            .map(|groups| groups.split(',').map(|g| g.trim().trim_matches('\'').to_owned()).collect())
            .unwrap_or_default();
        let action = Action {
            file: path.clone(),
            method,
            name,
            namespace: quoted(sdk, "namespace: '").into_iter().next().unwrap_or_default(),
            sdk_name: quoted(sdk, "name: '").into_iter().next().unwrap_or_default(),
            scopes: label(&source, "scope"),
            groups,
            params: quoted(&source, "->param('"),
        };
        found.push((http_path, action));
    }
}

fn check(routes: &[Route], directory: &str, params: impl Fn(&str) -> &'static [&'static str]) {
    let mut php = Vec::new();
    actions(&root().join(directory), &mut php);
    for route in routes {
        let matches: Vec<&Action> = php
            .iter()
            .filter(|(path, action)| path == route.path() && action.method == route.method().as_str())
            .map(|(_, a)| a)
            .collect();
        let [action] = matches[..] else { panic!("{}: {} PHP actions", route.path(), matches.len()) };
        let at = action.file.display();
        assert_eq!(action.name, route.name(), "{at}");
        assert_eq!(action.sdk_name, route.sdk_method(), "{at}");
        assert_eq!(action.namespace, route.namespace(), "{at}");
        assert_eq!(action.scopes, route.scopes(), "{at}");
        let groups: Vec<String> = route.groups().iter().map(|g| format!("{g:?}").to_lowercase()).collect();
        assert_eq!(action.groups, groups, "{at}");
        assert_eq!(action.params, params(route.name()), "{at}");
        if matches!(route.name(), "getOAuth2Callback" | "createOAuth2Callback" | "getOAuth2Redirect") {
            let contract = route.labels().contract.expect("typed OAuth2 route");
            let mut fields: Vec<_> =
                contract.params.iter().map(|field| field()["name"].as_str().unwrap().to_owned()).collect();
            // The PHP redirect reads Apple's profile from the injected request after validation.
            if route.name() == "getOAuth2Redirect" {
                assert_eq!(fields.pop().as_deref(), Some("user"));
            }
            assert_eq!(fields, action.params, "{at}");
            assert_eq!(contract.responses, &[(301, "none")]);
            assert!(route.is_rust() && route.spec().is_none());
        }
    }
}

#[test]
fn the_oauth2_routes_and_the_session_extension_are_their_php_actions() {
    // The `auth` group's hook refuses a route that names no method.
    for route in Account.routes() {
        assert!(!route.has_group(Group::Auth) || route.labels().authentication.is_some(), "{}", route.name());
    }
    let names = [
        "updateSession",
        "createOAuth2Session",
        "createOAuth2Token",
        "getOAuth2Callback",
        "createOAuth2Callback",
        "getOAuth2Redirect",
    ];
    let routes: Vec<Route> = Account.routes().into_iter().filter(|route| names.contains(&route.name())).collect();
    assert_eq!(routes.len(), names.len());
    check(&routes, "src/Appwrite/Platform/Modules/Account/Http", |name| match name {
        "updateSession" => &["sessionId"],
        "createOAuth2Session" | "createOAuth2Token" => &["provider", "success", "failure", "scopes", "state"],
        "getOAuth2Callback" | "createOAuth2Callback" => {
            &["projectId", "provider", "code", "state", "error", "error_description", "device_id"]
        }
        "getOAuth2Redirect" => &["provider", "code", "state", "error", "error_description", "device_id"],
        other => panic!("{other}"),
    });
}

#[test]
fn the_mock_provider_routes_are_their_php_actions() {
    check(&Mock.routes(), "src/Appwrite/Platform/Modules/Mock/Http", |name| match name {
        "getOAuth2JWKS" => &[],
        "getOAuth2Token" => &["client_id", "client_secret", "grant_type", "redirect_uri", "code", "refresh_token"],
        "getOAuth2User" | "getOAuth2UserUnverified" | "getOAuth2UserNoEmail" => &["token"],
        other => panic!("{other}"),
    });
}
