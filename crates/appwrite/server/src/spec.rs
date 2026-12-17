//! SDK declarations from the same ordered modules as the HTTP server.

use std::collections::HashSet;

use appwrite_server::{MODULES, Routing};
use serde_json::{Value, json};

pub(crate) fn routes() -> Value {
    let mut output = json!({});
    let mut modules = HashSet::new();
    let mut paths = HashSet::new();
    for (module, routing) in MODULES {
        let name = module.name();
        assert!(modules.insert(name), "duplicate module {name}");
        let mut actions = HashSet::new();
        let mut declarations = Vec::new();
        for route in module.routes() {
            assert!(*routing != Routing::Php || !route.is_rust(), "unexpected handler in {name}");
            let Some(spec) = route.spec() else {
                // Executable routes migrate incrementally. A PHP declaration always needs a contract.
                assert!(route.is_rust(), "missing declaration for {name}.{}", route.name());
                continue;
            };
            assert!(actions.insert(route.name()), "duplicate action {name}.{}", route.name());
            for path in std::iter::once(route.path()).chain(route.aliases().iter().copied()) {
                // Parameter names do not distinguish routes.
                let shape: Vec<_> =
                    path.split('/').map(|part| if part.starts_with(':') { ":" } else { part }).collect();
                assert!(paths.insert((route.method().clone(), shape)), "conflicting route {} {path}", route.method());
            }
            declarations.push(spec);
        }
        if !declarations.is_empty() {
            output[name] = Value::Array(declarations);
        }
    }
    output
}

#[test]
fn every_documented_account_route_is_exported() {
    use appwrite_core::platform::Module;
    let exported = routes();
    let entries = exported["account"].as_array().expect("Account SDK declarations");
    assert_eq!(entries.len(), 69);
    let mut entries = entries.iter();
    for route in appwrite_account::Account.routes() {
        if matches!(route.name(), "getOAuth2Callback" | "createOAuth2Callback" | "getOAuth2Redirect") {
            assert!(route.is_rust() && route.spec().is_none());
            continue;
        }
        let spec = entries.next().unwrap_or_else(|| panic!("missing Account action {}", route.name()));
        assert_eq!(spec["name"], route.name());
        assert_eq!(spec["method"], route.method().as_str());
        assert_eq!(spec["path"], route.path());
    }
    assert!(entries.next().is_none());
}

/// PHP can still supply undeclared writes during migration. Check the actual export
/// independently of the rendered files so a missing contract cannot fall back silently.
#[test]
fn users_writes_are_exported() {
    let exported = routes();
    let users = exported["users"].as_array().expect("Users SDK declarations");
    for (name, method) in [
        ("updateUserName", "PATCH"),
        ("updateUserLabels", "PUT"),
        ("updateUserPrefs", "PATCH"),
        ("updateUserImpersonator", "PATCH"),
        ("updateUserEmailVerification", "PATCH"),
        ("updateUserPhoneVerification", "PATCH"),
        ("createUserTarget", "POST"),
        ("updateUserTarget", "PATCH"),
        ("deleteUserTarget", "DELETE"),
        ("createUserSession", "POST"),
        ("deleteUserSession", "DELETE"),
        ("deleteUserSessions", "DELETE"),
        ("createUser", "POST"),
        ("createArgon2User", "POST"),
        ("createBcryptUser", "POST"),
        ("createMD5User", "POST"),
        ("createPHPassUser", "POST"),
        ("createSHAUser", "POST"),
        ("createScryptUser", "POST"),
        ("createScryptModifiedUser", "POST"),
        ("updateUserEmail", "PATCH"),
        ("updateUserPhone", "PATCH"),
        ("updateUserPassword", "PATCH"),
        ("updateUserStatus", "PATCH"),
        ("deleteUser", "DELETE"),
    ] {
        assert!(users.iter().any(|route| route["name"] == name && route["method"] == method), "missing {name}");
    }
}
