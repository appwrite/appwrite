//! Keep declarations discoverable even when a route is served by PHP.
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use appwrite_server::MODULES;

const VERBS: &[&str] = &["create", "get", "list", "update", "delete", "upsert", "increment", "decrement", "retry"];

// Exact action and path pairs. Remove each entry when its declaration moves to a verb file.
const EXCEPTIONS: &[(&str, &str)] = &[
    // OAuth entry points follow the GET request and the internal redirect step.
    ("createOAuth2Token", "account/src/http/account/tokens/oauth2/get.rs"),
    ("createOAuth2Session", "account/src/http/account/sessions/oauth2/get.rs"),
    ("getOAuth2Redirect", "account/src/http/account/sessions/oauth2/redirect.rs"),
    // These POSTs share a resource directory with the ordinary create action.
    ("createRowsQuery", "databases/src/http/tablesdb/tables/rows/query.rs"),
    ("createDocumentsQuery", "databases/src/http/databases/collections/documents/query.rs"),
    ("createOperations", "databases/src/http/tablesdb/transactions/operations.rs"),
    ("createDatabasesTransactionOperations", "databases/src/http/databases/transactions/operations.rs"),
    // Multiple PATCH actions in one resource directory use attribute-specific filenames.
    ("updateTeamMembershipStatus", "teams/src/http/memberships/update_status.rs"),
    ("updateTeamName", "teams/src/http/teams/update_name.rs"),
    // The file representations share the resource directory with get.rs.
    ("getFileDownload", "storage/src/http/buckets/files/download.rs"),
    ("getFilePreview", "storage/src/http/buckets/files/preview.rs"),
    ("getFileView", "storage/src/http/buckets/files/view.rs"),
];

#[test]
fn one_route_per_http_verb_file() {
    let mut sources = HashMap::new();
    let mut unused: BTreeSet<_> = EXCEPTIONS.iter().copied().collect();
    let mut errors = Vec::new();
    for (module, _) in MODULES {
        for route in module.routes() {
            let name = route.name();
            let source = route.source().replace('\\', "/");
            let path = Path::new(&source);
            if let Some(other) = sources.insert(source.clone(), name) {
                errors.push(format!("{source} declares both {other} and {name}"));
            }
            if !path.ancestors().skip(1).any(|p| p.file_name().is_some_and(|part| part == "http")) {
                errors.push(format!("{name} in {source} must be under http/"));
            }
            let verb = VERBS.iter().find(|&&verb| {
                name.strip_prefix(verb)
                    .is_some_and(|suffix| suffix.is_empty() || suffix.starts_with(char::is_uppercase))
            });
            let Some(&verb) = verb else {
                errors.push(format!("{name} in {source} has no documented action verb"));
                continue;
            };
            if path.file_stem().and_then(|part| part.to_str()) != Some(verb) {
                if let Some(pair) = EXCEPTIONS.iter().find(|(action, file)| *action == name && path.ends_with(file)) {
                    unused.remove(pair);
                } else {
                    errors.push(format!("{name} in {source} belongs in {verb}.rs"));
                }
            }
        }
    }
    for (name, path) in unused {
        errors.push(format!("remove stale exception for {name} in {path}"));
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
