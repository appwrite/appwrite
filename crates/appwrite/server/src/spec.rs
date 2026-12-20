//! SDK declarations from the same ordered modules as the HTTP server.

use std::collections::HashSet;

use appwrite_server::{MODULES, Routing};
use serde_json::{Value, json};

/// Write exactly one document to stdout. Only mock documents have no route or model inputs.
pub(crate) fn render(args: impl Iterator<Item = String>) -> Result<(), Box<dyn std::error::Error>> {
    use std::io::Write;

    use appwrite_core::specification::{Operations, Specification};

    let mut mocks = false;
    let mut platform = None;
    for arg in args {
        match arg.as_str() {
            "--mode=mocks" if !mocks => mocks = true,
            "--platform=client" | "--platform=server" | "--platform=console" if platform.is_none() => {
                platform = arg.strip_prefix("--platform=").map(str::to_owned);
            }
            _ => return Err(format!("Unsupported specs argument {arg}").into()),
        }
    }
    if !mocks {
        return Err("The Rust renderer currently requires --mode=mocks".into());
    }

    let (home, team_email) = appwrite_core::config::spec_contacts();
    let config = appwrite_core::config::assets_root().join("app/config");
    let spec = Specification::from_config(
        "Appwrite",
        appwrite_core::VERSION,
        &home,
        &team_email,
        &std::fs::read(config.join("services.json"))?,
        &std::fs::read(config.join("sdk-security.json"))?,
    )?;
    let document = spec.render(platform.as_deref(), Operations::default())?;
    std::io::stdout().lock().write_all(document.as_bytes())?;
    Ok(())
}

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

#[test]
fn messaging_exports_every_action_and_only_serves_reads() {
    use appwrite_core::platform::Module;
    let exported = routes();
    let entries = exported["messaging"].as_array().expect("Messaging SDK declarations");
    let routes = appwrite_messaging::Messaging.routes();
    assert_eq!(entries.len(), 54);
    assert_eq!(routes.len(), entries.len());
    assert_eq!(routes.iter().filter(|route| route.is_rust()).count(), 9);
    for (route, entry) in routes.iter().zip(entries) {
        assert_eq!(route.is_rust(), route.method().as_str() == "GET");
        assert_eq!(entry["name"], route.name());
        assert_eq!(entry["path"], route.path());
        if matches!(route.name(), "createEmail" | "createSMS" | "createPush") {
            assert_eq!(entry["requestExamples"]["draft"]["value"]["draft"], true);
        }
    }
}
