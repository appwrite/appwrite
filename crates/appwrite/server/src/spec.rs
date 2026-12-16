//! SDK metadata in service order. A PHP-only declaration never registers a handler.

use appwrite_core::platform::Route;
use serde_json::{Value, json};

use crate::{MODULES, Routing};

pub(crate) fn routes() -> Value {
    let mut output = json!({});
    for (module, routing) in MODULES {
        if *routing != Routing::Live {
            continue;
        }
        let source = match module.name() {
            "teams" => appwrite_teams::SPEC,
            "users" => appwrite_users::SPEC,
            "account" => appwrite_account::SPEC,
            "storage" => appwrite_storage::SPEC,
            "messaging" => appwrite_messaging::SPEC,
            name => panic!("missing SDK declarations for live module {name}"),
        };
        let mut routes = module.routes();
        let mut declarations: Vec<Value> = serde_json::from_str(source).expect("invalid SDK declarations");
        let mut names = std::collections::HashSet::new();
        for declaration in &mut declarations {
            let fields = declaration.as_object_mut().expect("expected an SDK declaration");
            let name = fields["name"].as_str().expect("missing action name");
            assert!(names.insert(name.to_owned()), "duplicate SDK declaration for {name}");
            let metadata = match routes.iter().position(|route| route.name == name) {
                Some(index) => {
                    assert!(!fields.contains_key("php"), "remove PHP metadata for ported action {name}");
                    runtime(&routes.swap_remove(index))
                }
                None => fields.remove("php").expect("SDK declaration has no matching route"),
            };
            fields.extend(metadata.as_object().expect("invalid route metadata").clone());
        }
        assert!(routes.is_empty(), "missing SDK declarations for {}", module.name());
        output[module.name()] = Value::Array(declarations);
    }
    output
}

fn runtime(route: &Route) -> Value {
    let limits: Vec<_> = route
        .labels
        .abuse
        .iter()
        .map(|limit| {
            json!({
                "by": limit.by.iter().map(ToString::to_string).collect::<Vec<_>>(),
                "limit": limit.limit,
                "seconds": limit.seconds,
                "failures": limit.failures,
                "everyone": limit.everyone,
            })
        })
        .collect();
    json!({
        "method": route.method.as_str(),
        "path": route.path,
        "aliases": route.aliases,
        "namespace": route.namespace,
        "sdk": route.sdk_method,
        "scopes": route.scopes,
        "limits": limits,
    })
}
