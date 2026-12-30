//! Events and queue messages consumed by the PHP workers (`Appwrite\Event`).
//!
//! Payloads are kept as pre-encoded JSON ([`Text`]) so the response body
//! is reused verbatim instead of being re-serialised for every queue.

use php_std::json::Flags;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use utopia_database::datetime::Timestamp;
pub use utopia_queue::json::Text;

use crate::database::Project;
use crate::platform::Group;

/// `Event::generateEvents($pattern, $params)`: no database in context.
pub fn generate_events(pattern: &str, params: &[(String, String)]) -> Result<Vec<String>, String> {
    generate_database_events(pattern, params, None)
}

/// `Event::generateEvents($pattern, $params, $database)`, `database_type` being the `type` of the
/// event's `database` context when it has one: a `databases.` pattern of a database that is not
/// `legacy` is named as its type names it (`getDatabaseTypeEvents()`: `tablesdb.[databaseId].tables.…`),
/// and the events of a legacy or TablesDB database are paired with their collection or table
/// counterparts (`mirrorCollectionEvents()`).
pub fn generate_database_events(
    pattern: &str,
    params: &[(String, String)],
    database_type: Option<&str>,
) -> Result<Vec<String>, String> {
    let projected = match database_type {
        Some(kind) if pattern.contains("databases.") && kind != "legacy" => {
            let map: &[(&str, &str)] = match kind {
                "tablesdb" => &[
                    ("databases", "tablesdb"),
                    ("documents", "rows"),
                    ("collections", "tables"),
                    ("attributes", "columns"),
                ],
                "documentsdb" => &[("databases", "documentsdb")],
                "vectorsdb" => &[("databases", "vectorsdb")],
                _ => &[],
            };
            replace_segments(pattern, map)
        }
        _ => pattern.to_owned(),
    };
    let events = expand_events(&projected, params)?;
    if database_type.is_some_and(|kind| kind != "legacy" && kind != "tablesdb") {
        return Ok(events);
    }
    Ok(mirror_collection_events(pattern, events))
}

/// `replaceEventSegments()`: each whole segment of `event` that `map` names, replaced.
fn replace_segments(event: &str, map: &[(&str, &str)]) -> String {
    event
        .split('.')
        .map(|part| map.iter().find(|(from, _)| *from == part).map_or(part, |(_, to)| *to))
        .collect::<Vec<_>>()
        .join(".")
}

/// `mirrorCollectionEvents()`: each event of a collection paired with its table counterpart and
/// the other way round, and each `tablesdb.` event with its `databases.` collection and table
/// counterparts, for the subscribers of either name.
fn mirror_collection_events(pattern: &str, events: Vec<String>) -> Vec<String> {
    const COLLECTIONS_TO_TABLES: &[(&str, &str)] =
        &[("documents", "rows"), ("collections", "tables"), ("attributes", "columns")];
    const TABLES_TO_COLLECTIONS: &[(&str, &str)] =
        &[("rows", "documents"), ("tables", "collections"), ("columns", "attributes")];
    const TABLESDB_TO_DATABASES: &[(&str, &str)] =
        &[("tablesdb", "databases"), ("tables", "collections"), ("rows", "documents"), ("columns", "attributes")];
    let Some(first) = events.first() else { return events };
    let mirrored = (pattern.contains("databases.") && (first.contains("collections") || first.contains("tables")))
        || first.contains("tablesdb.");
    if !mirrored {
        return events;
    }
    let mut paired = Vec::with_capacity(events.len() * 3);
    for event in events {
        if event.contains("tablesdb") {
            let databases = replace_segments(&event, TABLESDB_TO_DATABASES);
            let tables = replace_segments(&databases, COLLECTIONS_TO_TABLES);
            paired.push(event);
            paired.push(databases);
            paired.push(tables);
        } else if event.contains("collections") {
            let tables = replace_segments(&event, COLLECTIONS_TO_TABLES);
            paired.push(event);
            paired.push(tables);
        } else if event.contains("tables") {
            let collections = replace_segments(&event, TABLES_TO_COLLECTIONS);
            paired.push(event);
            paired.push(collections);
        } else {
            paired.push(event);
        }
    }
    unique(paired)
}

/// The events of `pattern` with `params` (`generateEvents()` before any database projection).
fn expand_events(pattern: &str, params: &[(String, String)]) -> Result<Vec<String>, String> {
    let parts: Vec<&str> = pattern.split('.').collect();
    let count = parts.len();
    let kind = parts[0];
    let resource = parts.get(1).copied();
    let has_sub = count > 3 && parts[3].starts_with('[');
    let has_sub_sub = count > 5 && parts[5].starts_with('[') && has_sub;
    let (mut sub_type, mut sub_resource, mut sub_sub_type, mut sub_sub_resource, mut attribute) =
        (None, None, None, None, None);
    if has_sub {
        sub_type = Some(parts[2]);
        sub_resource = Some(parts[3]);
    }
    if has_sub_sub {
        sub_sub_type = Some(parts[4]);
        sub_sub_resource = Some(parts[5]);
        if count == 8 {
            attribute = Some(parts[7]);
        }
    }
    if has_sub && !has_sub_sub && count == 6 {
        attribute = Some(parts[5]);
    }
    if !has_sub && count == 4 {
        attribute = Some(parts[3]);
    }
    let action = if !has_sub && count > 2 {
        Some(parts[2])
    } else if has_sub_sub {
        parts.get(6).copied()
    } else if has_sub && count > 4 {
        Some(parts[4])
    } else {
        None
    };

    let keys: Vec<&str> = params.iter().map(|(k, _)| k.as_str()).collect();
    for r in [resource, sub_resource, sub_sub_resource].into_iter().flatten() {
        let name = r.trim_matches(|c| c == '[' || c == ']');
        if !keys.contains(&name) {
            return Err(format!("{r} is missing from the params."));
        }
    }

    let resource = resource.unwrap_or("");
    let join = |items: &[&str]| items.join(".");
    let mut patterns: Vec<String> = Vec::new();
    if let Some(action) = action {
        if let (true, Some(st), Some(sr), Some(sst), Some(ssr)) =
            (has_sub_sub, sub_type, sub_resource, sub_sub_type, sub_sub_resource)
        {
            if let Some(a) = attribute {
                patterns.push(join(&[kind, resource, st, sr, sst, ssr, action, a]));
            }
            patterns.push(join(&[kind, resource, st, sr, sst, ssr, action]));
            patterns.push(join(&[kind, resource, st, sr, sst, ssr]));
        } else if let (Some(st), Some(sr)) = (sub_type, sub_resource) {
            if let Some(a) = attribute {
                patterns.push(join(&[kind, resource, st, sr, action, a]));
            }
            patterns.push(join(&[kind, resource, st, sr, action]));
            patterns.push(join(&[kind, resource, st, sr]));
        } else {
            if let Some(a) = attribute {
                patterns.push(join(&[kind, resource, action, a]));
            }
            patterns.push(join(&[kind, resource, action]));
        }
    }
    if let (Some(st), Some(sr), Some(sst), Some(ssr)) = (sub_type, sub_resource, sub_sub_type, sub_sub_resource) {
        patterns.push(join(&[kind, resource, st, sr, sst, ssr]));
    }
    if let (Some(st), Some(sr)) = (sub_type, sub_resource) {
        patterns.push(join(&[kind, resource, st, sr]));
    }
    patterns.push(join(&[kind, resource]));
    let patterns = unique(patterns);

    // Filled in together: one after another, an id that holds the name of a later param would be
    // changed.
    let filled = |subject: &str| -> String {
        let fill = |part: &str| {
            let key = part.strip_prefix('[').and_then(|part| part.strip_suffix(']'));
            let value = key.and_then(|key| params.iter().find(|(name, _)| name == key));
            value.map_or_else(|| part.to_owned(), |(_, value)| value.clone())
        };
        subject.split('.').map(fill).collect::<Vec<_>>().join(".")
    };
    let wildcard = |subject: &str| keys.iter().fold(subject.to_owned(), |out, key| out.replace(key, "*"));

    let mut events: Vec<String> = Vec::new();
    for pattern in &patterns {
        events.push(filled(pattern));
        events.push(wildcard(pattern));
        let mut wildcards: Vec<String> = Vec::new();
        let mut add = |w: String| {
            if !wildcards.contains(&w) {
                wildcards.push(w);
            }
        };
        for key in &keys {
            for current in &keys {
                if has_sub_sub {
                    for sub_current in &keys {
                        if sub_current == current || sub_current == key {
                            continue;
                        }
                        let wildcard = pattern.replace(sub_current, "*");
                        let narrowed = wildcard.replace(current, "*");
                        add(wildcard);
                        add(narrowed);
                        add(pattern.replace(current, "*"));
                    }
                } else {
                    if current == key {
                        continue;
                    }
                    add(pattern.replace(current, "*"));
                }
            }
        }
        for w in wildcards {
            events.push(filled(&w));
        }
    }
    let events: Vec<String> = events.into_iter().map(|e| e.replace(['[', ']'], "")).collect();
    Ok(unique(events))
}

fn unique(items: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(items.len());
    for i in items {
        if !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

const USER_EVENTS_WITHOUT_ACCESS_CHANGE: [&str; 17] = [
    "create",
    "update.name",
    "update.prefs",
    "update.avatar",
    "update.mfa.recovery-codes",
    "create.mfa.recovery-codes",
    "delete.mfa",
    "recovery.*.create",
    "verification.*.create",
    "targets.*.create",
    "targets.*.update",
    "targets.*.delete",
    "tokens.*.create",
    "challenges.*.create",
    "identities.*.delete",
    "notifications.*.create",
    "notifications.*.update",
];

/// The `database` and `collection` (or `table`) contexts of an event about a database's documents
/// (`setContext('database', $database)->setContext('collection', $collection)`): the database's
/// type names its events ([`generate_database_events`]), and realtime reads the database's ID
/// and the collection's read roles and document security ([`database_realtime_target`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DatabaseContext {
    /// The database's `$id`.
    pub id: String,
    /// The database's `type` (`legacy`, `tablesdb`, ...).
    pub kind: String,
    /// The collection's read roles (`getPermissionsByType(PermissionType::Read)`).
    pub collection_read: Vec<String>,
    /// The collection's `documentSecurity`.
    pub document_security: bool,
}

/// The `bucket` context of an event about a bucket's files (`setContext('bucket', $bucket)`):
/// realtime reads the bucket's read roles and file security ([`bucket_realtime_target`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BucketContext {
    /// The bucket's read roles (`getPermissionsByType(PermissionType::Read)`).
    pub read: Vec<String>,
    /// The bucket's `fileSecurity`.
    pub file_security: bool,
}

/// Realtime target for an event (`Messaging\Adapter\Realtime::fromPayload`,
/// users and teams subsets).
pub struct RealtimeTarget {
    pub channels: Vec<String>,
    pub roles: Vec<String>,
    /// `permissionsChanged` (for membership events PHP's `$parts[4] ?? false`,
    /// cast to a boolean when sent).
    pub permissions_changed: bool,
}

/// `Realtime::CONSOLE_ALLOWLIST`: the route groups whose events reach
/// realtime in the console project too.
pub const CONSOLE_ALLOWLIST: [Group; 4] = [Group::Presences, Group::Teams, Group::Account, Group::Users];

/// `Realtime::SUPPORTED_ACTIONS`.
const ACTIONS: [&str; 4] = ["create", "update", "upsert", "delete"];

/// `Realtime::RESOURCE_LEAF_NAMES`: channels that get an action-suffixed sibling.
const RESOURCE_LEAF_NAMES: [&str; 10] = [
    "documents",
    "rows",
    "files",
    "executions",
    "functions",
    "account",
    "teams",
    "memberships",
    "presences",
    "qrTokens",
];

/// The whole id that the `[key]` at `index` of an event's pattern stands for. An id may contain
/// dots, or the name of another param, so it is never read back from the event's name.
fn known<'a>(pattern: &[&str], index: usize, params: &'a [(String, String)]) -> Option<&'a str> {
    let key = pattern.get(index)?.strip_prefix('[')?.strip_suffix(']')?;
    let id = params.iter().find(|(name, _)| name == key).map(|(_, id)| id.as_str()).filter(|id| !id.is_empty());
    if id.is_none() {
        tracing::warn!(pattern = pattern.join("."), key, "realtime event without its id, sent to nobody");
    }
    id
}

/// Whether events of `pattern` are about a team's membership.
pub fn is_membership(pattern: &str) -> bool {
    let mut parts = pattern.split('.');
    parts.next() == Some("teams") && parts.nth(1) == Some("memberships")
}

/// The target of an event of `pattern` (`users.[userId].update.email`) made with `params`;
/// `member` is the payload's `userId` (the member of a deleted membership). `None` when `params`
/// lack an id the pattern names.
pub fn realtime_target(pattern: &str, params: &[(String, String)], member: Option<&str>) -> Option<RealtimeTarget> {
    let parts: Vec<&str> = pattern.split('.').collect();
    let (mut channels, roles, permissions_changed) = match parts.first().copied() {
        Some("users") if parts.len() > 1 => {
            let id = known(&parts, 1, params)?;
            let suffix = &parts[2..];
            let changed = !USER_EVENTS_WITHOUT_ACCESS_CHANGE.iter().any(|pattern| {
                let segments: Vec<&str> = pattern.split('.').collect();
                segments.len() == suffix.len() && segments.iter().zip(suffix).all(|(s, p)| *s == "*" || s == p)
            });
            (vec!["account".to_owned(), format!("account.{id}")], vec![format!("user:{id}")], changed)
        }
        Some("teams") if parts.len() > 2 => {
            let id = known(&parts, 1, params)?;
            let mut roles = vec![format!("team:{id}")];
            if parts[2] == "memberships" {
                let membership = known(&parts, 3, params)?;
                // The member of a deleted membership no longer holds the team
                // role: the delete is addressed to them too.
                if parts.get(4) == Some(&"delete")
                    && let Some(user) = member.filter(|user| !user.is_empty())
                {
                    roles.push(format!("user:{user}"));
                }
                (vec!["memberships".to_owned(), format!("memberships.{membership}")], roles, parts.len() > 4)
            } else {
                (vec!["teams".to_owned(), format!("teams.{id}")], roles, parts[2] == "create")
            }
        }
        // The roles are the presence's read permissions, which the caller
        // sets from the payload.
        Some("presences") if parts.len() > 1 => {
            let id = known(&parts, 1, params)?;
            (vec!["presences".to_owned(), format!("presences.{id}")], Vec::new(), false)
        }
        // The device waiting on a QR token is signed out, so anyone holding the token's ID may
        // listen. There is no bare `qrTokens` channel.
        Some("qrTokens") if parts.len() > 1 => {
            let id = known(&parts, 1, params)?;
            (vec![format!("qrTokens.{id}")], vec!["any".to_owned()], false)
        }
        _ => return None,
    };
    let n = parts.len();
    let mut action = if ACTIONS.contains(&parts[n - 1]) {
        Some(parts[n - 1])
    } else if n >= 2 && ACTIONS.contains(&parts[n - 2]) {
        Some(parts[n - 2])
    } else {
        None
    };
    // User events are suffixed at the top level only (the action right after
    // the user ID: `users.U.update.email`, not `users.U.sessions.S.create`).
    if parts[0] == "users" && parts.get(2) != action.as_ref() {
        action = None;
    }
    if let Some(action) = action {
        let mut augmented = channels.clone();
        for channel in &channels {
            let segments: Vec<&str> = channel.split('.').collect();
            let count = segments.len();
            let leaf = RESOURCE_LEAF_NAMES.contains(&segments[count - 1]);
            let parent = count >= 2 && RESOURCE_LEAF_NAMES.contains(&segments[count - 2]);
            // An id with dots pushes the resource out of the last two segments.
            let keyed = ["account", "teams", "memberships", "presences", "qrTokens"].contains(&segments[0]);
            if leaf || parent || keyed {
                augmented.push(format!("{channel}.{action}"));
            }
        }
        channels = unique(augmented);
    }
    Some(RealtimeTarget { channels, roles, permissions_changed })
}

/// `Realtime::fromPayload()` for an event of a database's documents or rows
/// (`databases.[databaseId].collections.[collectionId].documents.[documentId].<action>` and its
/// TablesDB, DocumentsDB and VectorsDB names): `None` for any other event.
///
/// The channels are both APIs' (`documents`, `rows`, `databases.<db>.collections.<c>.documents`,
/// `databases.<db>.tables.<c>.rows` and `tablesdb.<db>.tables.<c>.rows`, each also for the
/// document) for a legacy or TablesDB database, `<type>.<db>.collections.<c>.documents` for the
/// others, each with its action-suffixed sibling. The collection is the payload's `$tableId`, else
/// its `$collectionId`, and the document its `$id`. The roles are the collection's read roles, and
/// with document security the payload's `$permissions` read roles after them.
pub fn database_realtime_target(
    event: &str,
    database_id: &str,
    payload: &Value,
    collection_read: &[String],
    document_security: bool,
) -> Option<RealtimeTarget> {
    let parts: Vec<&str> = event.split('.').collect();
    let prefix = *parts.first()?;
    if !["databases", "tablesdb", "documentsdb", "vectorsdb"].contains(&prefix) {
        return None;
    }
    if !matches!(parts.get(4).copied(), Some("rows" | "documents")) {
        return None;
    }
    let text = |key: &str| match payload.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(true)) => "1".to_owned(),
        _ => String::new(),
    };
    let table = text("$tableId");
    let resource = if table.is_empty() { text("$collectionId") } else { table };
    let id = text("$id");
    let channels = |kind: &str, prefix: &str| -> Vec<String> {
        if database_id.is_empty() || resource.is_empty() || id.is_empty() {
            return Vec::new();
        }
        let (all, group, items) =
            if kind == "tablesdb" { ("rows", "tables", "rows") } else { ("documents", "collections", "documents") };
        vec![
            all.to_owned(),
            format!("{prefix}.{database_id}.{group}.{resource}.{items}"),
            format!("{prefix}.{database_id}.{group}.{resource}.{items}.{id}"),
        ]
    };
    let channels = match prefix {
        "databases" | "tablesdb" => unique(
            [channels("legacy", "databases"), channels("tablesdb", "databases"), channels("tablesdb", "tablesdb")]
                .concat(),
        ),
        other => channels(other, other),
    };
    let mut roles = collection_read.to_vec();
    if document_security {
        let permissions = match payload.get("$permissions") {
            Some(Value::Array(items)) => items.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
            _ => Vec::new(),
        };
        let mut document = utopia_database::Document::empty();
        document.put(
            "$permissions",
            utopia_database::value::list(permissions.iter().map(|p: &String| utopia_database::Value::from(p.as_str()))),
        );
        roles.extend(document.permissions_by_type("read").unwrap_or_default());
    }
    let action = suffix_action(&parts);
    Some(RealtimeTarget { channels: suffixed(channels, action), roles, permissions_changed: false })
}

/// `Messaging\Adapter\Realtime::fromPayload()` for `buckets.<bucketId>.files.<fileId>.*`:
/// channels `files`, `buckets.<bucketId>.files`, `buckets.<bucketId>.files.<fileId>` plus their
/// action-suffixed siblings. Roles are the bucket's read roles, plus the payload's `$permissions`
/// read roles when `file_security` is enabled.
pub fn bucket_realtime_target(
    event: &str,
    payload: &Value,
    bucket_read: &[String],
    file_security: bool,
) -> Option<RealtimeTarget> {
    let parts: Vec<&str> = event.split('.').collect();
    if parts.first().copied() != Some("buckets") || parts.get(2).copied() != Some("files") {
        return None;
    }
    let text = |key: &str| match payload.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(true)) => "1".to_owned(),
        _ => String::new(),
    };
    let bucket_id = text("bucketId");
    let id = text("$id");
    let channels =
        vec!["files".to_owned(), format!("buckets.{bucket_id}.files"), format!("buckets.{bucket_id}.files.{id}")];
    let mut roles = bucket_read.to_vec();
    if file_security {
        let permissions = match payload.get("$permissions") {
            Some(Value::Array(items)) => items.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
            _ => Vec::new(),
        };
        let mut document = utopia_database::Document::empty();
        document.put(
            "$permissions",
            utopia_database::value::list(permissions.iter().map(|p: &String| utopia_database::Value::from(p.as_str()))),
        );
        roles.extend(document.permissions_by_type("read").unwrap_or_default());
    }
    Some(RealtimeTarget { channels: suffixed(channels, suffix_action(&parts)), roles, permissions_changed: false })
}

/// Who hears of a presence: those its payload's read permissions name.
pub fn presence_realtime_target(pattern: &str, params: &[(String, String)], payload: &Value) -> Option<RealtimeTarget> {
    let mut document = utopia_database::Document::empty();
    document.put("$permissions", utopia_database::Value::from_json(payload.get("$permissions")?));
    let roles = document.permissions_by_type("read").ok()?;
    Some(RealtimeTarget { roles, ..realtime_target(pattern, params, None)? })
}

/// Messaging/Adapter/Realtime.php, functions.executions. Guests and project keys
/// have no read permissions on a waiting execution and get no broadcast.
pub fn execution_realtime_target(event: &str, project: &str, payload: &Value) -> Option<RealtimeTarget> {
    let parts: Vec<_> = event.split('.').collect();
    if parts.get(2) != Some(&"executions") {
        return None;
    }
    let id = payload.get("$id")?.as_str()?;
    let function = payload.get("resourceId").and_then(Value::as_str).unwrap_or_default();
    let mut document = utopia_database::Document::empty();
    document.put("$permissions", utopia_database::Value::from_json(payload.get("$permissions")?));
    let roles = document.permissions_by_type("read").ok()?;
    if roles.is_empty() {
        return None;
    }
    let channels = vec![
        "console".into(),
        format!("projects.{project}"),
        "executions".into(),
        format!("executions.{id}"),
        format!("functions.{function}"),
    ];
    Some(RealtimeTarget { channels: suffixed(channels, suffix_action(&parts)), roles, permissions_changed: false })
}

/// A target that only the Console may receive (`fromPayload()`'s `projectId` of `console`).
///
/// Its roles are the read roles of the project the event is about. They name accounts and teams
/// of the Console. Inside the project the same text could name one of the project's own teams,
/// which has nothing to do with the project's readers. So the target is kept private and the
/// only message it makes is the Console's ([`ConsoleTarget::message`]): it cannot be passed to
/// [`realtime_message`] with a project's ID.
pub struct ConsoleTarget(RealtimeTarget);

impl ConsoleTarget {
    /// The message for the Console, or `None` when no connection could receive it
    /// ([`realtime_message`]).
    pub fn message<'a>(
        &self,
        user_id: Option<&str>,
        events: &[String],
        payload: impl Into<Text<'a>>,
    ) -> Option<Vec<u8>> {
        realtime_message(Project::CONSOLE, &self.0, user_id, events, payload)
    }
}

/// Whether events of `pattern` are project data that only the Console receives
/// (`fromPayload()`'s cases that set `projectId` to `console`): rules, migrations, monitors,
/// the project itself, the deployments of functions and sites, and the columns, attributes and
/// indexes of a database.
pub fn is_console_only(pattern: &str) -> bool {
    let parts: Vec<&str> = pattern.split('.').collect();
    match parts[0] {
        "rules" | "migrations" | "monitors" | "projects" => true,
        "databases" | "tablesdb" | "documentsdb" | "vectorsdb" => {
            matches!(parts.get(4).copied(), Some("columns" | "attributes" | "indexes"))
        }
        "functions" | "sites" => parts.get(2) == Some(&"deployments"),
        _ => false,
    }
}

/// `Realtime::fromPayload()` for an event of `pattern` that only the Console receives
/// ([`is_console_only`]): `None` for any other event, and when `params` lack an id the pattern
/// names.
///
/// The channels are `console` and `projects.<projectId>`. The project is the one the event
/// happened in (`project_id`), except for a `projects.[projectId].…` event, which names its
/// project in `params`. The roles are `read`, the read roles of the project the event happened
/// in (`$project->getPermissionsByType(PermissionType::Read)`).
///
/// `permissionsChanged` is set for `projects.[projectId].sessions.delete`, after which every
/// connection of the project checks its session again, and for
/// `projects.[projectId].update.team`, which changes who may read the project.
pub fn console_realtime_target(
    pattern: &str,
    params: &[(String, String)],
    project_id: &str,
    read: &[String],
) -> Option<ConsoleTarget> {
    if !is_console_only(pattern) {
        return None;
    }
    let parts: Vec<&str> = pattern.split('.').collect();
    for (index, part) in parts.iter().enumerate() {
        if part.starts_with('[') {
            known(&parts, index, params)?;
        }
    }
    let (project, permissions_changed) = if parts[0] == "projects" {
        let changed = matches!(
            (parts.get(2).copied(), parts.get(3).copied()),
            (Some("sessions"), Some("delete")) | (Some("update"), Some("team"))
        );
        (known(&parts, 1, params)?, changed)
    } else {
        (project_id, false)
    };
    if project.is_empty() {
        return None;
    }
    let channels = vec![Project::CONSOLE.to_owned(), format!("projects.{project}")];
    Some(ConsoleTarget(RealtimeTarget {
        channels: suffixed(channels, suffix_action(&parts)),
        roles: read.to_vec(),
        permissions_changed,
    }))
}

/// `Realtime::fromPayload()` for a report (`reports.[reportId].<action>`) or one of its insights
/// (`reports.[reportId].insights.[insightId].<action>`): `None` for any other event, and when
/// `params` lack an id the pattern names.
///
/// The channels are `reports` and `reports.<reportId>`, and for an insight also
/// `reports.<reportId>.insights` and `reports.<reportId>.insights.<insightId>`. The message
/// stays in the project, for the team that owns it (`team_id`, the project's `teamId`); a
/// project without a team tells nobody.
pub fn report_realtime_target(
    pattern: &str,
    params: &[(String, String)],
    team_id: Option<&str>,
) -> Option<RealtimeTarget> {
    let parts: Vec<&str> = pattern.split('.').collect();
    if parts[0] != "reports" {
        return None;
    }
    let team = team_id.filter(|team| !team.is_empty())?;
    let mut channels = vec!["reports".to_owned()];
    if parts.len() > 1 {
        let report = known(&parts, 1, params)?;
        channels.push(format!("reports.{report}"));
        if parts.get(2) == Some(&"insights") {
            channels.push(format!("reports.{report}.insights"));
            if parts.len() > 3 {
                let insight = known(&parts, 3, params)?;
                channels.push(format!("reports.{report}.insights.{insight}"));
            }
        }
    }
    Some(RealtimeTarget {
        channels: suffixed(channels, suffix_action(&parts)),
        roles: vec![format!("team:{team}")],
        permissions_changed: false,
    })
}

/// `fromPayload()`'s action: the event's last segment, or the one before it, when it is one of
/// `SUPPORTED_ACTIONS`.
fn suffix_action<'a>(parts: &[&'a str]) -> Option<&'a str> {
    let n = parts.len();
    if ACTIONS.contains(&parts[n - 1]) {
        Some(parts[n - 1])
    } else if n >= 2 && ACTIONS.contains(&parts[n - 2]) {
        Some(parts[n - 2])
    } else {
        None
    }
}

/// `fromPayload()`'s action-suffixed siblings: each channel whose last or second-to-last segment
/// names a resource (`RESOURCE_LEAF_NAMES`), or that is keyed by an account, team or membership
/// ID, gains `<channel>.<action>`.
fn suffixed(channels: Vec<String>, action: Option<&str>) -> Vec<String> {
    const LEAVES: [&str; 10] = [
        "documents",
        "rows",
        "files",
        "executions",
        "functions",
        "account",
        "teams",
        "memberships",
        "presences",
        "videos",
    ];
    let Some(action) = action.filter(|_| !channels.is_empty()) else { return channels };
    let mut augmented = channels.clone();
    for channel in &channels {
        let segments: Vec<&str> = channel.split('.').collect();
        let count = segments.len();
        let leaf = LEAVES.contains(&segments[count - 1]);
        let parent = count >= 2 && LEAVES.contains(&segments[count - 2]);
        let keyed = ["account", "teams", "memberships"].contains(&segments[0]);
        if leaf || parent || keyed {
            augmented.push(format!("{channel}.{action}"));
        }
    }
    unique(augmented)
}

/// Functions queue message (`Message\Func::toArray`).
#[derive(Serialize)]
pub struct FunctionMessage<'a> {
    pub project: &'a Value,
    pub user: &'a Value,
    #[serde(rename = "userId")]
    pub user_id: Option<&'a str>,
    pub function: Option<()>,
    #[serde(rename = "functionId")]
    pub function_id: Option<()>,
    pub deployment: Option<()>,
    pub execution: Option<()>,
    #[serde(rename = "type")]
    pub kind: &'a str,
    pub jwt: &'a str,
    pub payload: Text<'a>,
    pub events: &'a [String],
    pub body: String,
    pub path: &'a str,
    pub headers: [(); 0],
    pub method: &'a str,
    pub platform: &'a Value,
    #[serde(rename = "eventId")]
    pub event_id: String,
}

impl<'a> FunctionMessage<'a> {
    pub fn new(
        project: &'a Value,
        user: &'a Value,
        payload: impl Into<Text<'a>>,
        events: &'a [String],
        platform: &'a Value,
    ) -> Self {
        let payload = payload.into();
        Self {
            body: preserved_body(&payload),
            project,
            user,
            user_id: None,
            function: None,
            function_id: None,
            deployment: None,
            execution: None,
            kind: "",
            jwt: "",
            payload,
            events,
            path: "",
            headers: [],
            method: "",
            platform,
            event_id: crate::database::unique_id(),
        }
    }
}

/// `Func::fromEvent`'s and `Webhook::preparePayload()`'s `body`: queue decoders turn nested JSON objects into
/// associative arrays, so the payload's JSON (`json_encode($payload)`) is
/// kept only when that conversion changes its shape, else `''`.
fn preserved_body(payload: &Text) -> String {
    let Some(value) = crate::answer::read(payload.get().as_bytes()) else {
        return String::new();
    };
    if !changes_shape(&value) {
        return String::new();
    }
    // `json_encode` without flags: non-ASCII characters as `\uXXXX`.
    let mut body = String::with_capacity(payload.get().len());
    for c in payload.get().chars() {
        if c.is_ascii() {
            body.push(c);
        } else {
            let mut units = [0u16; 2];
            for unit in c.encode_utf16(&mut units) {
                body.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    body
}

/// Whether `json_encode(json_decode($json, true))` differs in shape from
/// `$json`: an empty object becomes `[]`, and an object keyed `"0"`..`"n-1"`
/// in order becomes a list.
fn changes_shape(value: &Value) -> bool {
    match value {
        Value::Object(map) => {
            map.is_empty()
                || map.keys().enumerate().all(|(i, k)| *k == i.to_string())
                || map.values().any(changes_shape)
        }
        Value::Array(items) => items.iter().any(changes_shape),
        _ => false,
    }
}

/// Webhooks queue message.
#[derive(Serialize)]
pub struct WebhookMessage<'a> {
    pub project: &'a Value,
    pub user: &'a Value,
    #[serde(rename = "userId")]
    pub user_id: Option<&'a str>,
    pub payload: Text<'a>,
    pub context: [(); 0],
    pub events: &'a [String],
    #[serde(rename = "eventId")]
    pub event_id: String,
    /// `Webhook::preparePayload()`'s `body`: the payload's JSON, sent only
    /// when a queue decoder would change its shape.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub body: String,
}

impl<'a> WebhookMessage<'a> {
    pub fn new(project: &'a Value, user: &'a Value, payload: impl Into<Text<'a>>, events: &'a [String]) -> Self {
        let payload = payload.into();
        Self {
            body: preserved_body(&payload),
            project,
            user,
            user_id: None,
            payload,
            context: [],
            events,
            event_id: crate::database::unique_id(),
        }
    }
}

/// Realtime publish message, or `None` when there is none to send (`Realtime::send()`): a
/// target without channels or roles, which no connection could receive, or no project.
pub fn realtime_message<'a>(
    project_id: &str,
    target: &RealtimeTarget,
    user_id: Option<&str>,
    events: &[String],
    payload: impl Into<Text<'a>>,
) -> Option<Vec<u8>> {
    if target.channels.is_empty() || target.roles.is_empty() || project_id.is_empty() {
        return None;
    }
    #[derive(Serialize)]
    struct Data<'a> {
        events: &'a [String],
        channels: &'a [String],
        timestamp: String,
        payload: &'a Text<'a>,
    }
    #[derive(Serialize)]
    struct Message<'a> {
        project: &'a str,
        roles: &'a [String],
        #[serde(rename = "permissionsChanged")]
        permissions_changed: bool,
        #[serde(rename = "userId")]
        user_id: Option<&'a str>,
        data: Data<'a>,
    }
    let timestamp = Timestamp::now().format_tz();
    let message = |payload: &Text| {
        let message = Message {
            project: project_id,
            roles: &target.roles,
            permissions_changed: target.permissions_changed,
            user_id,
            data: Data { events, channels: &target.channels, timestamp: timestamp.clone(), payload },
        };
        php_std::json::to_vec(&message, Flags::UNESCAPED_UNICODE).unwrap_or_else(|_| b"{}".to_vec())
    };
    let payload = payload.into();
    let whole = message(&payload);
    let deletes_team = events.iter().any(|event| event.starts_with("teams.") && event.ends_with(".delete"));
    if !(target.permissions_changed || deletes_team) || utopia_queue::json::nesting(&whole) <= REALTIME_DEPTH {
        return Some(whole);
    }
    /// What the server knows the message by, with its events.
    #[derive(Serialize, Deserialize)]
    struct Id {
        #[serde(rename = "$id", skip_serializing_if = "Option::is_none")]
        id: Option<String>,
    }
    let id = serde_json::from_str(&payload.get()).unwrap_or(Id { id: None });
    tracing::warn!("a realtime message is too deep for the server, so it is sent with its id alone");
    Some(serde_json::value::to_raw_value(&id).map_or(whole, |id| message(&id.into())))
}

/// The levels of JSON `json_decode()` reads with its default depth.
const REALTIME_DEPTH: usize = 511;

/// Deletes queue message (`Message\Delete::toArray`).
pub fn delete_message(project: &Value, kind: &str, document: Value) -> Value {
    json!({
        "project": project,
        "type": kind,
        "document": document,
        "resource": null,
        "resourceType": null,
        "datetime": null,
    })
}

/// Deletes queue message targeting a resource without a document (`Message\Delete::toArray`,
/// e.g. `DELETE_TYPE_CACHE_BY_RESOURCE`).
pub fn delete_resource_message(project: &Value, kind: &str, resource: &str, resource_type: &str) -> Value {
    json!({
        "project": project,
        "type": kind,
        "document": null,
        "resource": resource,
        "resourceType": resource_type,
        "datetime": null,
    })
}

/// One usage metric with its request context (23 fields, PHP order).
#[derive(Debug, Clone, Default, Serialize)]
pub struct Metric {
    pub key: String,
    pub value: i64,
    pub path: String,
    pub method: String,
    pub status: u16,
    pub service: String,
    #[serde(rename = "resourceType")]
    pub resource_type: String,
    #[serde(rename = "resourceId")]
    pub resource_id: String,
    #[serde(rename = "resourceInternalId")]
    pub resource_internal_id: String,
    #[serde(rename = "resourcePath")]
    pub resource_path: String,
    #[serde(rename = "teamId")]
    pub team_id: String,
    #[serde(rename = "teamInternalId")]
    pub team_internal_id: String,
    pub country: String,
    pub region: String,
    pub hostname: String,
    #[serde(rename = "userAgent")]
    pub user_agent: String,
    pub ip: String,
    pub sdk: String,
    #[serde(rename = "sdkVersion")]
    pub sdk_version: String,
    pub protocol: String,
    pub accept: String,
    #[serde(rename = "acceptLanguage")]
    pub accept_language: String,
    #[serde(rename = "queryKeys")]
    pub query_keys: String,
}

impl Metric {
    /// The metric as its `Serialize` writes it, built in a map sized for its fields.
    pub fn to_value(&self) -> Value {
        let text = |s: &String| Value::String(s.clone());
        let fields = [
            ("key", text(&self.key)),
            ("value", Value::from(self.value)),
            ("path", text(&self.path)),
            ("method", text(&self.method)),
            ("status", Value::from(self.status)),
            ("service", text(&self.service)),
            ("resourceType", text(&self.resource_type)),
            ("resourceId", text(&self.resource_id)),
            ("resourceInternalId", text(&self.resource_internal_id)),
            ("resourcePath", text(&self.resource_path)),
            ("teamId", text(&self.team_id)),
            ("teamInternalId", text(&self.team_internal_id)),
            ("country", text(&self.country)),
            ("region", text(&self.region)),
            ("hostname", text(&self.hostname)),
            ("userAgent", text(&self.user_agent)),
            ("ip", text(&self.ip)),
            ("sdk", text(&self.sdk)),
            ("sdkVersion", text(&self.sdk_version)),
            ("protocol", text(&self.protocol)),
            ("accept", text(&self.accept)),
            ("acceptLanguage", text(&self.accept_language)),
            ("queryKeys", text(&self.query_keys)),
        ];
        let mut map = Map::with_capacity(fields.len());
        for (name, value) in fields {
            map.insert(name.to_owned(), value);
        }
        Value::Object(map)
    }
}

/// The most names [`query_keys`] keeps.
const QUERY_NAMES_MAX: usize = 20;

/// The longest name [`query_keys`] keeps, in bytes.
const QUERY_NAME_MAX_BYTES: usize = 64;

/// `Context::setQuery()`: the parameter names of a raw query string, never their values,
/// comma-separated in the order they were sent, without repeats.
///
/// The worker stores a row for each distinct set of tags, so the list is bounded. A name that is
/// too long, is not UTF-8 or has a comma is left out, not cut: a cut one is a name nobody sent.
pub fn query_keys(query: &str) -> String {
    let mut names: Vec<String> = Vec::new();
    for pair in query.split('&') {
        let name = pair.split_once('=').map_or(pair, |(name, _)| name);
        let mut decoded = php_std::encoding::urldecode(name.as_bytes());
        decoded.make_ascii_lowercase();
        let Ok(decoded) = String::from_utf8(decoded) else { continue };
        let name = merge_numbered_brackets(&decoded);
        if name.is_empty() || name.len() > QUERY_NAME_MAX_BYTES || name.contains(',') || names.contains(&name) {
            continue;
        }
        names.push(name);
        if names.len() == QUERY_NAMES_MAX {
            break;
        }
    }
    names.join(",")
}

/// `name` with each `[<digits>]` written as `[]`: `queries[0]` and `queries[1]` are one name.
fn merge_numbered_brackets(name: &str) -> String {
    let mut merged = String::with_capacity(name.len());
    let mut rest = name;
    while let Some(bracket) = rest.find('[') {
        let (before, after) = rest.split_at(bracket + 1);
        merged.push_str(before);
        let index = after.trim_start_matches(|c: char| c.is_ascii_digit());
        rest = if index.starts_with(']') { index } else { after };
    }
    merged.push_str(rest);
    merged
}

/// Usage queue message.
pub fn usage_message(project: Value, metrics: &[Metric]) -> Value {
    let mut message = Map::with_capacity(4);
    message.insert("project".to_owned(), project);
    message.insert("metrics".to_owned(), Value::Array(metrics.iter().map(Metric::to_value).collect()));
    message.insert("reduce".to_owned(), Value::Array(Vec::new()));
    Value::Object(message)
}

/// Empty actor document as PHP serialises an empty `User`.
pub fn empty_user() -> Value {
    Value::Array(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(items: &[(&str, &str)]) -> Vec<(String, String)> {
        items.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
    }

    fn document_params() -> Vec<(String, String)> {
        p(&[("databaseId", "db"), ("collectionId", "c"), ("tableId", "c"), ("documentId", "d"), ("rowId", "d")])
    }

    const DOCUMENT_UPDATE: &str = "databases.[databaseId].collections.[collectionId].documents.[documentId].update";

    #[test]
    fn a_legacy_document_event_is_paired_with_its_row_event() {
        let events = generate_database_events(DOCUMENT_UPDATE, &document_params(), Some("legacy")).unwrap();
        assert_eq!(
            events[..4],
            [
                "databases.db.collections.c.documents.d.update",
                "databases.db.tables.c.rows.d.update",
                "databases.*.collections.*.documents.*.update",
                "databases.*.tables.*.rows.*.update",
            ]
        );
        assert!(events.contains(&"databases.db.tables.c.rows.d".to_owned()), "{events:?}");
        assert!(events.contains(&"databases.db".to_owned()), "{events:?}");
        let unique: std::collections::HashSet<&String> = events.iter().collect();
        assert_eq!(unique.len(), events.len());
        // Without a database the pairing is the same: it depends on the pattern alone.
        assert_eq!(generate_events(DOCUMENT_UPDATE, &document_params()).unwrap(), events);
    }

    #[test]
    fn a_tablesdb_database_names_its_events_as_tablesdb_does() {
        let events = generate_database_events(DOCUMENT_UPDATE, &document_params(), Some("tablesdb")).unwrap();
        assert_eq!(
            events[..3],
            [
                "tablesdb.db.tables.c.rows.d.update",
                "databases.db.collections.c.documents.d.update",
                "databases.db.tables.c.rows.d.update",
            ]
        );
        // DocumentsDB is named for its type, unpaired.
        let events = generate_database_events(DOCUMENT_UPDATE, &document_params(), Some("documentsdb")).unwrap();
        assert_eq!(events[0], "documentsdb.db.collections.c.documents.d.update");
        assert!(events.iter().all(|e| !e.contains("tables")), "{events:?}");
    }

    #[test]
    fn other_events_are_not_paired() {
        let events = generate_events("users.[userId].update.name", &p(&[("userId", "u1")])).unwrap();
        assert!(events.iter().all(|e| e.starts_with("users.")), "{events:?}");
    }

    #[test]
    fn a_document_reaches_both_apis_channels_and_its_readers() {
        let payload =
            json!({"$id": "d", "$collectionId": "c", "$permissions": ["read(\"user:u1\")", "update(\"user:u1\")"]});
        let target = database_realtime_target(
            "databases.db.collections.c.documents.d.create",
            "db",
            &payload,
            &["any".to_owned()],
            true,
        )
        .unwrap();
        assert_eq!(
            target.channels[..8],
            [
                "documents",
                "databases.db.collections.c.documents",
                "databases.db.collections.c.documents.d",
                "rows",
                "databases.db.tables.c.rows",
                "databases.db.tables.c.rows.d",
                "tablesdb.db.tables.c.rows",
                "tablesdb.db.tables.c.rows.d",
            ]
        );
        assert_eq!(target.channels.len(), 16);
        assert!(target.channels.iter().skip(8).all(|c| c.ends_with(".create")));
        assert_eq!(target.roles, ["any", "user:u1"]);
        assert!(!target.permissions_changed);
        // Without document security the collection's readers alone.
        let target =
            database_realtime_target("databases.db.collections.c.documents.d.create", "db", &payload, &[], false)
                .unwrap();
        assert!(target.roles.is_empty());
        assert!(database_realtime_target("databases.db.collections.c.update", "db", &payload, &[], false).is_none());
        assert!(database_realtime_target("users.u1.create", "db", &payload, &[], false).is_none());
    }

    /// `Realtime::send()` publishes nothing for a target no connection can receive: no roles
    /// (a collection nobody reads, a document without read permissions), no channels, or no
    /// project.
    #[test]
    fn a_message_no_connection_can_receive_is_not_sent() {
        let events = ["databases.db.collections.c.documents.d.update".to_owned()];
        let payload = Text::new(r#"{"$id":"d"}"#).unwrap();
        let target = |channels: &[&str], roles: &[&str]| RealtimeTarget {
            channels: channels.iter().map(|c| (*c).to_owned()).collect(),
            roles: roles.iter().map(|r| (*r).to_owned()).collect(),
            permissions_changed: false,
        };
        let sent = realtime_message("p1", &target(&["documents"], &["any"]), None, &events, &payload).unwrap();
        let sent: Value = serde_json::from_slice(&sent).unwrap();
        assert_eq!(sent["roles"], json!(["any"]));
        assert!(realtime_message("p1", &target(&["documents"], &[]), None, &events, &payload).is_none());
        assert!(realtime_message("p1", &target(&[], &["any"]), None, &events, &payload).is_none());
        assert!(realtime_message("", &target(&["documents"], &["any"]), None, &events, &payload).is_none());
    }

    fn body(json: &str) -> String {
        preserved_body(&Text::new(json).unwrap())
    }

    #[test]
    fn function_body_is_kept_only_when_decoding_changes_the_shape() {
        assert_eq!(body(r#"{"$id":"u","name":"a\/b"}"#), "");
        assert_eq!(body(r#"[]"#), "");
        assert_eq!(body(r#"{"list":[1,2],"n":{"a":1}}"#), "");
        assert_eq!(body(r#"{"$id":"u","prefs":{}}"#), r#"{"$id":"u","prefs":{}}"#);
        assert_eq!(body(r#"{"a":[{"b":{}}]}"#), r#"{"a":[{"b":{}}]}"#);
        assert_eq!(body(r#"{"m":{"0":"x","1":"y"}}"#), r#"{"m":{"0":"x","1":"y"}}"#);
        assert_eq!(body(r#"{"m":{"1":"x"}}"#), "");
        assert_eq!(body(r#"{"name":"é😀","p":{}}"#), r#"{"name":"\u00e9\ud83d\ude00","p":{}}"#);
    }

    #[test]
    fn a_webhook_carries_its_body_only_when_decoding_changes_the_shape() {
        let (project, user, events) = (json!({}), json!([]), Vec::new());
        let message = |payload: &str| {
            let payload = Text::new(payload).unwrap();
            serde_json::to_value(WebhookMessage::new(&project, &user, &payload, &events)).unwrap()
        };
        assert_eq!(message(r#"{"$id":"u","prefs":{}}"#)["body"], r#"{"$id":"u","prefs":{}}"#);
        assert!(message(r#"{"$id":"u","prefs":{"a":1}}"#).get("body").is_none());
        assert!(message("[]").get("body").is_none());
    }

    #[test]
    fn a_metric_is_built_as_serde_writes_it() {
        let text = |n: usize| format!("v{n}");
        let metric = Metric {
            key: text(0),
            value: -7,
            path: text(1),
            method: text(2),
            status: 201,
            service: text(3),
            resource_type: text(4),
            resource_id: text(5),
            resource_internal_id: text(6),
            resource_path: text(7),
            team_id: text(8),
            team_internal_id: text(9),
            country: text(10),
            region: text(11),
            hostname: text(12),
            user_agent: text(13),
            ip: text(14),
            sdk: text(15),
            sdk_version: text(16),
            protocol: text(17),
            accept: text(18),
            accept_language: text(19),
            query_keys: text(20),
        };
        assert_eq!(metric.to_value().to_string(), serde_json::to_string(&metric).unwrap());
        let project = json!({ "$id": "p1", "$sequence": "1" });
        let metrics = [metric.clone(), Metric { key: "network.requests".to_owned(), ..metric }];
        assert_eq!(
            usage_message(project.clone(), &metrics).to_string(),
            json!({ "project": project, "metrics": metrics, "reduce": [] }).to_string()
        );
    }

    #[test]
    fn user_events() {
        assert_eq!(
            generate_events("users.[userId].create", &p(&[("userId", "u")])).unwrap(),
            vec!["users.u.create", "users.*.create", "users.u", "users.*"]
        );
        assert_eq!(
            generate_events("users.[userId].update.email", &p(&[("userId", "u")])).unwrap(),
            vec![
                "users.u.update.email",
                "users.*.update.email",
                "users.u.update",
                "users.*.update",
                "users.u",
                "users.*"
            ]
        );
        assert_eq!(
            generate_events("users.[userId].create.mfa.recovery-codes", &p(&[("userId", "u")])).unwrap(),
            vec!["users.u.create", "users.*.create", "users.u", "users.*"]
        );
        assert_eq!(
            generate_events("users.[userId].sessions.[sessionId].create", &p(&[("userId", "u"), ("sessionId", "s")]))
                .unwrap(),
            vec![
                "users.u.sessions.s.create",
                "users.*.sessions.*.create",
                "users.u.sessions.*.create",
                "users.*.sessions.s.create",
                "users.u.sessions.s",
                "users.*.sessions.*",
                "users.u.sessions.*",
                "users.*.sessions.s",
                "users.u",
                "users.*"
            ]
        );
        assert_eq!(
            generate_events("users.[userId].sessions.delete", &p(&[("userId", "u")])).unwrap(),
            vec![
                "users.u.sessions.delete",
                "users.*.sessions.delete",
                "users.u.sessions",
                "users.*.sessions",
                "users.u",
                "users.*"
            ]
        );
        assert!(generate_events("users.[userId].create", &[]).is_err());
    }

    fn params(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(key, value)| ((*key).to_owned(), (*value).to_owned())).collect()
    }

    fn ids() -> Vec<(String, String)> {
        params(&[("userId", "u1"), ("teamId", "t1"), ("membershipId", "m1")])
    }

    #[test]
    fn realtime() {
        let t = realtime_target("users.[userId].update.name", &ids(), None).unwrap();
        assert!(!t.permissions_changed);
        assert_eq!(t.channels, vec!["account", "account.u1", "account.update", "account.u1.update"]);
        assert_eq!(
            realtime_target("users.[userId].create", &ids(), None).unwrap().channels,
            vec!["account", "account.u1", "account.create", "account.u1.create"]
        );
        // Nested events keep the plain channels.
        assert_eq!(
            realtime_target("users.[userId].sessions.[sessionId].create", &ids(), None).unwrap().channels,
            vec!["account", "account.u1"]
        );
        assert!(realtime_target("users.[userId].update.email", &ids(), None).unwrap().permissions_changed);
        assert!(
            !realtime_target("users.[userId].targets.[targetId].create", &ids(), None).unwrap().permissions_changed
        );
        // Enabling MFA can leave an open session short of its factors: PHP revalidates it
        // (0ec62a66220), while recovery codes and removing MFA change no access.
        assert!(realtime_target("users.[userId].update.mfa", &ids(), None).unwrap().permissions_changed);
        assert!(
            !realtime_target("users.[userId].update.mfa.recovery-codes", &ids(), None).unwrap().permissions_changed
        );
        assert!(!realtime_target("users.[userId].delete.mfa", &ids(), None).unwrap().permissions_changed);

        // A payload too deep for the server leaves its `$id`.
        let deep = |levels: usize| {
            let data = format!("{}1{}", r#"{"a":"#.repeat(levels), "}".repeat(levels));
            format!(r#"{{"$id":"x1","data":{data}}}"#)
        };
        let sent = |pattern: &str, event: &str, levels: usize| {
            let payload = Text::new(&deep(levels)).unwrap();
            let target = realtime_target(pattern, &ids(), None).unwrap();
            let sent = realtime_message("p1", &target, Some("u1"), &[event.to_owned()], &payload).unwrap();
            let sent = crate::answer::read(&sent).unwrap();
            assert_eq!(sent["data"]["events"], json!([event]));
            sent["data"]["payload"].to_string()
        };
        for (pattern, event) in
            [("teams.[teamId].create", "teams.t1.create"), ("teams.[teamId].delete", "teams.t1.delete")]
        {
            assert_eq!(sent(pattern, event, 508), deep(508));
            assert_eq!(sent(pattern, event, 509), r#"{"$id":"x1"}"#);
        }
        assert_eq!(sent("users.[userId].update.name", "users.u1.update.name", 509), deep(509));
    }

    #[test]
    fn realtime_teams() {
        let t = realtime_target("teams.[teamId].create", &ids(), None).unwrap();
        assert_eq!(t.channels, vec!["teams", "teams.t1", "teams.create", "teams.t1.create"]);
        assert_eq!(t.roles, vec!["team:t1"]);
        assert!(t.permissions_changed);
        assert!(!realtime_target("teams.[teamId].update.prefs", &ids(), None).unwrap().permissions_changed);
        let m = realtime_target("teams.[teamId].memberships.[membershipId].delete", &ids(), Some("u1")).unwrap();
        assert_eq!(m.channels, vec!["memberships", "memberships.m1", "memberships.delete", "memberships.m1.delete"]);
        assert_eq!(m.roles, vec!["team:t1", "user:u1"]);
        assert!(m.permissions_changed);
        let s = realtime_target("teams.[teamId].memberships.[membershipId].update.status", &ids(), Some("u1")).unwrap();
        assert_eq!(s.roles, vec!["team:t1"]);
        assert_eq!(s.channels, vec!["memberships", "memberships.m1", "memberships.update", "memberships.m1.update"]);
    }

    /// An event is addressed by the whole ids it was made with, dots and the names of other params
    /// included.
    #[test]
    fn realtime_ids_with_dots() {
        for (user, team, membership) in [
            ("john.doe", "acme.eu", "m.1"),
            ("john.sessionId", "acme.membershipId", "m.teamId"),
            ("john.userId", "acme.teamId", "m.membershipId"),
            ("john.create", "acme.memberships", "m.delete"),
        ] {
            let ids = params(&[
                ("userId", user),
                ("sessionId", "s1"),
                ("targetId", "g1"),
                ("teamId", team),
                ("membershipId", membership),
            ]);
            let target = |pattern: &str| realtime_target(pattern, &ids, Some("jane.roe")).unwrap();

            let t = target("users.[userId].sessions.[sessionId].create");
            assert_eq!(t.channels, vec!["account".to_owned(), format!("account.{user}")]);
            assert_eq!(t.roles, vec![format!("user:{user}")]);
            assert!(t.permissions_changed);
            let t = target("users.[userId].create");
            assert_eq!(
                t.channels[1..],
                [format!("account.{user}"), "account.create".into(), format!("account.{user}.create")]
            );
            assert!(!target("users.[userId].update.name").permissions_changed);
            assert!(!target("users.[userId].targets.[targetId].create").permissions_changed);

            let t = target("teams.[teamId].create");
            assert_eq!(
                t.channels[1..],
                [format!("teams.{team}"), "teams.create".into(), format!("teams.{team}.create")]
            );
            assert_eq!(t.roles, vec![format!("team:{team}")]);
            assert!(t.permissions_changed);
            assert!(!target("teams.[teamId].update.prefs").permissions_changed);

            let t = target("teams.[teamId].memberships.[membershipId].delete");
            assert_eq!(
                t.channels[1..],
                [
                    format!("memberships.{membership}"),
                    "memberships.delete".into(),
                    format!("memberships.{membership}.delete")
                ]
            );
            assert_eq!(t.roles, vec![format!("team:{team}"), "user:jane.roe".into()]);
            assert!(t.permissions_changed);
        }
    }

    /// Without its id an event is sent to nobody.
    #[test]
    fn realtime_unknown_ids() {
        for ids in [params(&[]), params(&[("userId", ""), ("teamId", ""), ("presenceId", "")])] {
            assert!(realtime_target("users.[userId].create", &ids, None).is_none());
            assert!(realtime_target("teams.[teamId].create", &ids, None).is_none());
            assert!(realtime_target("presences.[presenceId].delete", &ids, None).is_none());
        }
        let team = params(&[("teamId", "acme.eu")]);
        assert!(realtime_target("teams.[teamId].memberships.[membershipId].create", &team, None).is_none());
        // A finished name says nothing about where its id ends.
        assert!(realtime_target("users.john.doe.create", &params(&[("userId", "john.doe")]), None).is_none());
    }

    #[test]
    fn realtime_presences() {
        let t = realtime_target("presences.[presenceId].upsert", &params(&[("presenceId", "p.1")]), None).unwrap();
        assert_eq!(t.channels, vec!["presences", "presences.p.1", "presences.upsert", "presences.p.1.upsert"]);
        assert!(t.roles.is_empty());
        let payload = serde_json::json!({"$permissions": ["read(\"user:u1\")", "update(\"user:u2\")"]});
        let params = params(&[("presenceId", "p1")]);
        let t = presence_realtime_target("presences.[presenceId].update", &params, &payload).unwrap();
        assert_eq!(t.roles, vec!["user:u1"]);
    }

    /// These targets take their ids and roles from the payload and context, not from the event's
    /// name.
    #[test]
    fn realtime_payload_ids_with_dots() {
        let read = ["user:john.doe".to_owned()];
        let document = json!({"$id": "d.1", "$collectionId": "c1", "$permissions": ["read(\"user:jane.roe\")"]});
        let t =
            database_realtime_target("databases.db.collections.c1.documents.d.1.create", "db", &document, &read, true)
                .unwrap();
        assert!(t.channels.contains(&"databases.db.collections.c1.documents.d.1".to_owned()));
        assert!(!t.channels.contains(&"databases.db.collections.c1.documents.d".to_owned()));
        assert_eq!(t.roles, vec!["user:john.doe", "user:jane.roe"]);

        let file = json!({"$id": "f.1", "bucketId": "b1", "$permissions": ["read(\"user:jane.roe\")"]});
        let t = bucket_realtime_target("buckets.b1.files.f.1.create", &file, &read, true).unwrap();
        assert!(t.channels.contains(&"buckets.b1.files.f.1".to_owned()));
        assert!(!t.channels.contains(&"buckets.b1.files.f".to_owned()));
        assert_eq!(t.roles, vec!["user:john.doe", "user:jane.roe"]);

        let execution = json!({"$id": "e1", "resourceId": "fn1", "$permissions": ["read(\"user:jane.roe\")"]});
        let t = execution_realtime_target("functions.fn1.executions.e1.create", "p", &execution).unwrap();
        assert_eq!(t.roles, vec!["user:jane.roe"]);

        // As in PHP, a parent id with dots tells nobody.
        assert!(
            database_realtime_target("databases.d.b.collections.c1.documents.d1.create", "d.b", &document, &read, true)
                .is_none()
        );
        assert!(bucket_realtime_target("buckets.b.1.files.f1.create", &file, &read, true).is_none());
        assert!(execution_realtime_target("functions.f.n.executions.e1.create", "p", &execution).is_none());
    }

    /// Webhooks and functions match whole event names, which carry the whole id.
    #[test]
    fn event_names_with_dots() {
        let events = generate_events("users.[userId].update.name", &params(&[("userId", "john.doe")])).unwrap();
        assert_eq!(events[0], "users.john.doe.update.name");
        assert!(!events.iter().any(|event| event == "users.john" || event.starts_with("users.john.update")));
    }

    #[test]
    fn realtime_bucket_files() {
        let payload = json!({
            "$id": "f1",
            "bucketId": "b1",
            "$permissions": ["read(\"user:u2\")", "delete(\"user:u2\")"],
        });
        let no_fs =
            bucket_realtime_target("buckets.b1.files.f1.delete", &payload, &["user:u1".to_owned()], false).unwrap();
        assert_eq!(
            no_fs.channels,
            vec![
                "files",
                "buckets.b1.files",
                "buckets.b1.files.f1",
                "files.delete",
                "buckets.b1.files.delete",
                "buckets.b1.files.f1.delete",
            ]
        );
        assert_eq!(no_fs.roles, vec!["user:u1"]);
        assert!(!no_fs.permissions_changed);

        let with_fs =
            bucket_realtime_target("buckets.b1.files.f1.update", &payload, &["user:u1".to_owned()], true).unwrap();
        assert_eq!(
            with_fs.channels,
            vec![
                "files",
                "buckets.b1.files",
                "buckets.b1.files.f1",
                "files.update",
                "buckets.b1.files.update",
                "buckets.b1.files.f1.update",
            ]
        );
        assert_eq!(with_fs.roles, vec!["user:u1", "user:u2"]);

        let msg = delete_resource_message(&json!({"$id": "p1"}), "cacheByResource", "file/f1", "bucket/b1");
        assert_eq!(
            msg,
            json!({
                "project": {"$id": "p1"},
                "type": "cacheByResource",
                "document": null,
                "resource": "file/f1",
                "resourceType": "bucket/b1",
                "datetime": null,
            })
        );
    }
}
