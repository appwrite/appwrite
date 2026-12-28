//! The writes `tests/e2e/dry-run/compare.py` checks (`tests/e2e/dry-run/routes.json`) against
//! the routes of every module that a shadow process dry-runs: a route that
//! gains `dry_run` without an entry would reach the comparison as `unmatched`, so it would
//! never be compared. A retired module ([`appwrite_server::RETIRED`]) has no PHP write to compare
//! its dry runs with, so its routes are not listed.

use std::collections::BTreeSet;
use std::path::Path;

use appwrite_server::{MODULES, RETIRED};

/// `METHOD path`, and `METHOD alias -> path` for each alias.
fn listed() -> BTreeSet<String> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/e2e/dry-run/routes.json");
    let routes: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let mut listed = BTreeSet::new();
    for route in routes {
        let method = route["method"].as_str().unwrap();
        let path = route["path"].as_str().unwrap();
        listed.insert(format!("{method} {path}"));
        for alias in route["aliases"].as_array().unwrap() {
            listed.insert(format!("{method} {} -> {path}", alias.as_str().unwrap()));
        }
    }
    listed
}

#[test]
fn compare_lists_every_route_a_shadow_dry_runs() {
    let mut served = BTreeSet::new();
    let modules = MODULES.iter().filter(|(module, _)| !RETIRED.contains(&module.name()));
    let routes = modules.flat_map(|(module, _)| module.rust_routes());
    for route in routes.filter(|route| route.labels().dry_run) {
        let method = route.method().as_str();
        served.insert(format!("{method} {}", route.path()));
        for alias in route.aliases() {
            served.insert(format!("{method} {alias} -> {}", route.path()));
        }
    }
    let listed = listed();
    let missing: Vec<&String> = served.difference(&listed).collect();
    let extra: Vec<&String> = listed.difference(&served).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "tests/e2e/dry-run/routes.json differs from the dry-run routes\nmissing: {missing:#?}\nnot dry-run: {extra:#?}"
    );
}
