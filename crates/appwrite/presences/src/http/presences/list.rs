use appwrite_core::database::list_cache::{self, ListCache};
use appwrite_core::database::{LIMIT_COUNT, collections, documents};
use appwrite_core::platform::params::QueryList;
use utopia_database::datetime::now;
use utopia_database::value::Array;
use utopia_database::{Database, Document, PermissionType, Query};

use crate::http::presences::*;
use crate::model::PresenceList;

params! { Params {
    queries: param!("queries", QueryList(&collections::PRESENCES, "PresencesQueries"), "Array of query strings generated using the Query class provided by the SDK."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    ttl: param!("ttl", CacheTtl, "TTL (seconds) for caching list responses. Responses are stored in an in-memory key-value cache, keyed per project, collection, schema version (attributes and indexes), caller authorization roles, and the exact query — so users with different permissions never share cached entries. Schema changes invalidate cached entries automatically; document writes do not, so choose a TTL you are comfortable serving as stale data. Set to 0 to disable caching. Must be between 0 and 86400 (24 hours)."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/presences",
    namespace: "presences", name: "listPresences", sdk: "list",
    scopes: &["presences.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List presences",
    description: "/docs/references/presences/list.md",
    group: "presences", auth: &["Admin", "Key", "Session", "JWT"],
    params: Params, responses: &[ok!("presenceList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { mut queries, total, ttl } = params;

    let db = ctx.db()?;

    queries.resolve_cursor::<Presence>(&db, PRESENCES, "Presence", |_| true).await?;

    if ttl > 0 {
        let queries = queries.into_inner();
        let (presences, total, hit) = cached(&db, &queries, total, ttl, ctx.is_shadow()).await?;
        ctx.list_cache_status(list_cache::HEADER, hit);
        return Ok(ctx.ok(&PresenceList { total, presences }));
    }

    queries.push(unexpired());
    let (presences, total) = queries.find_page::<Presence>(&db, PRESENCES, total).await?;

    Ok(ctx.ok(&PresenceList { total, presences }))
}

fn unexpired() -> Query {
    Query::greater_than("expiresAt", now())
}

/// The list and its total, each from the cache PHP shares or else read and saved there. The cache
/// is keyed by the caller's queries alone: with the expiry filter every read would miss.
async fn cached(
    db: &Database,
    queries: &[Query],
    include_total: bool,
    ttl: i64,
    shadow: bool,
) -> Result<(Vec<Presence>, i64, bool)> {
    let (key, _, _) = db.cache_keys(PRESENCES, None, &[]).await?;
    let cache = ListCache::new(db.cache(), key);
    let roles: Array = db.authorization().roles().into_iter().collect();
    let roles = list_cache::md5(&list_cache::json(&utopia_database::Value::Array(roles)));
    let field = |queries: &[Query], kind: &str| {
        format!("{roles}:{}:{kind}", list_cache::md5(&list_cache::queries_json(queries)))
    };
    let filters = Query::group_by_type(queries)?.filters;

    // Taken before the reads below, so a permission change in between drops what they save.
    let version = cache.version().await;
    let version = version.as_deref();
    let page = field(queries, "presences");
    let hit = cache.load(&page, ttl, version).await.and_then(list_cache::cached_documents);
    let is_hit = hit.is_some();
    let rows: Vec<Document> = match hit {
        Some(rows) => rows,
        None => {
            let read = queries.iter().cloned().chain([unexpired()]).collect();
            let rows = db.find(PRESENCES, read, PermissionType::Read).await?;
            // A shadow reads what PHP cached and never writes there.
            if !shadow {
                cache.save(vec![(page, list_cache::documents_value(&rows))], version).await;
            }
            rows
        }
    };

    let presences = documents::all(&rows);
    if !include_total {
        return Ok((presences, 0, is_hit));
    }
    let field = field(&filters, "total");
    if let Some(total) = list_cache::cached_total(cache.load(&field, ttl, version).await) {
        return Ok((presences, total, is_hit));
    }
    let read = filters.into_iter().chain([unexpired()]).collect();
    let total = db.count(PRESENCES, read, Some(LIMIT_COUNT)).await?;
    if !shadow {
        cache.save(vec![(field, list_cache::total_value(total))], version).await;
    }

    Ok((presences, total, is_hit))
}
