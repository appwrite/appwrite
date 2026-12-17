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
                assert!(route.is_rust(), "missing declaration for {name}.{}", route.name);
                continue;
            };
            assert!(actions.insert(route.name), "duplicate action {name}.{}", route.name);
            for path in std::iter::once(route.path).chain(route.aliases.iter().copied()) {
                // Parameter names do not distinguish routes.
                let shape: Vec<_> =
                    path.split('/').map(|part| if part.starts_with(':') { ":" } else { part }).collect();
                assert!(paths.insert((route.method.clone(), shape)), "conflicting route {} {path}", route.method);
            }
            declarations.push(spec);
        }
        if !declarations.is_empty() {
            output[name] = Value::Array(declarations);
        }
    }
    output
}

/// PHP can still fill missing SDK declarations during the migration.
#[test]
fn migrated_account_actions_are_exported_in_service_order() {
    let exported = routes();
    let entries = exported["account"].as_array().expect("Account SDK declarations");
    let names: Vec<_> = entries.iter().map(|entry| entry["name"].as_str().unwrap()).collect();
    let expected = [
        "get",
        "delete",
        "listSessions",
        "getSession",
        "createDevice",
        "getDevice",
        "updateDeviceSession",
        "deleteDevice",
        "getPrefs",
        "updateName",
        "updatePassword",
        "updateEmail",
        "updatePhone",
        "updatePrefs",
        "updateStatus",
        "createPushTarget",
        "updatePushTarget",
        "deletePushTarget",
        "listIdentities",
        "deleteIdentity",
        "updateMFA",
        "listMFAFactors",
        "createMFAAuthenticator",
        "updateMFAAuthenticator",
        "deleteMFAAuthenticator",
        "createMFARecoveryCodes",
        "updateMFARecoveryCodes",
        "getMFARecoveryCodes",
        "createIdTokenSession",
        "createPasskey",
        "updatePasskeyVerification",
        "listPasskeys",
        "getPasskey",
        "deletePasskey",
        "updatePasskey",
        "listMemberships",
        "createPasskeyToken",
        "updatePasskeyToken",
        "createQRToken",
        "getQRToken",
        "updateQRTokenStatus",
        "getQRTokenStatus",
    ];
    assert_eq!(names, expected);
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
    ] {
        assert!(users.iter().any(|route| route["name"] == name && route["method"] == method), "missing {name}");
    }
}
