//! SDK metadata for migrated routes. PHP still owns actions without a Rust handler.

use serde_json::{Value, json};

use crate::{MODULES, Routing};

pub(crate) fn routes() -> Value {
    let mut output = json!({});
    for (module, routing) in MODULES {
        if !matches!(module.name(), "teams" | "users" | "account" | "messaging") {
            continue;
        }
        assert_eq!(*routing, Routing::Live);
        output[module.name()] = module
            .routes()
            .iter()
            // OAuth GETs start or complete sign-in and still use PHP documentation.
            .filter(|route| {
                route.method.as_str() == "GET"
                    && !matches!(
                        (module.name(), route.name),
                        (
                            "account",
                            "createOAuth2Session" | "getOAuth2Callback" | "getOAuth2Redirect" | "createOAuth2Token"
                        )
                    )
            })
            .map(|route| route.spec().unwrap_or_else(|| panic!("missing SDK declarations for {}", route.name)))
            .collect();
    }
    output
}
