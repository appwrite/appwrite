use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};

type Scopes = &'static [&'static str];

fn required(ctx: &ActionContext<'_>, allowed: Scopes) -> Result<()> {
    if allowed.iter().any(|scope| ctx.has_scope(scope)) {
        return Ok(());
    }
    Err(Error::with_message(
        ErrorType::GeneralUnauthorizedScope,
        format!("API key missing scopes ({})", serde_json::json!(allowed)),
    ))
}

fn resource_scopes(resource: &str) -> Option<Scopes> {
    Some(match resource {
        "user" | "hash" => &["users.write"],
        "team" | "membership" => &["teams.write"],
        "policies" => &["policies.write", "project.policies.write"],
        "oauth2-provider" => &["project.oauth2.write"],
        "platform" => &["platforms.write"],
        "api-key" => &["keys.write"],
        "webhook" => &["webhooks.write"],
        "project-email-template" => &["templates.write"],
        "bucket" => &["buckets.write"],
        "file" => &["files.write"],
        "function" | "environment-variable" | "deployment" => &["functions.write"],
        "site" | "site-variable" | "site-deployment" => &["sites.write"],
        "rule" => &["rules.write"],
        "provider" => &["providers.write"],
        "topic" => &["topics.write"],
        "subscriber" => &["subscribers.write"],
        "message" => &["messages.write"],
        _ => return None,
    })
}

fn database_scopes(family: &str, resource: &str) -> Option<Scopes> {
    Some(match (family, resource) {
        ("database", "database" | "legacy" | "tablesdb") => &["databases.write"],
        ("database", "table" | "collection") => &["tables.write", "collections.write"],
        ("database", "column" | "attribute") => {
            &["tables.write", "collections.write", "columns.write", "attributes.write"]
        }
        ("database", "index") => &["tables.write", "collections.write", "indexes.write"],
        ("database", "row" | "document") => &["rows.write", "documents.write"],
        ("documentsdb", "documentsdb") => &["documentsdb.write"],
        ("documentsdb", "collection" | "attribute") => &["documentsdb.collections.write"],
        ("documentsdb", "index") => &["documentsdb.indexes.write"],
        ("documentsdb", "document") => &["documentsdb.documents.write"],
        ("vectorsdb", "vectorsdb") => &["vectorsdb.write"],
        ("vectorsdb", "collection" | "attribute") => &["vectorsdb.collections.write"],
        ("vectorsdb", "index") => &["vectorsdb.indexes.write"],
        ("vectorsdb", "document") => &["vectorsdb.documents.write"],
        _ => return None,
    })
}

pub(super) fn data_scopes(family: &str, export: bool) -> Scopes {
    match (family, export) {
        ("documentsdb", true) => &["documentsdb.documents.read"],
        ("vectorsdb", true) => &["vectorsdb.documents.read"],
        (_, true) => &["rows.read", "documents.read"],
        ("documentsdb", false) => &["documentsdb.documents.write"],
        ("vectorsdb", false) => &["vectorsdb.documents.write"],
        (_, false) => &["rows.write", "documents.write"],
    }
}

pub(super) fn authorize(
    ctx: &ActionContext<'_>,
    resources: &[String],
    data: Option<Scopes>,
) -> Result<Option<Vec<String>>> {
    if !ctx.has_key_header() {
        return Ok(None);
    }
    if let Some(allowed) = data {
        required(ctx, allowed)?;
    }
    let families = ["database", "documentsdb", "vectorsdb"];
    for resource in resources {
        if let Some(allowed) = resource_scopes(resource) {
            required(ctx, allowed)?;
            continue;
        }
        // Every selected family that defines this resource must permit the write.
        let mut matched = false;
        for selected_only in [true, false] {
            for family in families {
                if selected_only && !resources.iter().any(|r| r == family) {
                    continue;
                }
                if let Some(allowed) = database_scopes(family, resource) {
                    required(ctx, allowed)?;
                    matched = true;
                }
            }
            if matched {
                break;
            }
        }
        if !matched {
            required(ctx, &["project.write"])?;
        }
    }
    Ok(Some(ctx.request_scopes().to_vec()))
}
