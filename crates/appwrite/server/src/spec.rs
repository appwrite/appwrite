//! SDK metadata for migrated routes. PHP still owns actions without a Rust handler.

use serde_json::{Value, json};

use crate::{MODULES, Routing};

pub(crate) fn routes() -> Value {
    let mut output = json!({});
    for (module, routing) in MODULES {
        if !matches!(module.name(), "teams" | "users") {
            continue;
        }
        assert_eq!(*routing, Routing::Live);
        output[module.name()] = module
            .routes()
            .iter()
            .filter(|route| route.method.as_str() == "GET")
            .map(|route| route.spec().unwrap_or_else(|| panic!("missing SDK declarations for {}", route.name)))
            .collect();
    }
    output
}
