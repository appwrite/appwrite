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

/// Check every Users handler against the export before any PHP fallback is possible.
#[test]
fn every_users_action_is_exported() {
    use appwrite_core::platform::Module;
    let exported = routes();
    let users = exported["users"].as_array().expect("Users SDK declarations");
    let handlers = appwrite_users::Users.routes();
    assert_eq!(handlers.len(), 47);
    assert_eq!(handlers.len(), users.len());
    for (handler, spec) in handlers.iter().zip(users) {
        let metadata = handler.runtime_metadata();
        assert_eq!(spec["method"], metadata["method"]);
        assert_eq!(spec["path"], metadata["path"]);
        assert_eq!(spec, &handler.spec().expect("Users route must declare an SDK contract"));
    }
}
