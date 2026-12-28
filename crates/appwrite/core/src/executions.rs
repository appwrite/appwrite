//! The executions of functions and sites, kept in ClickHouse (`Appwrite\Execution\Store`): its
//! reads and the delete of one, as the API serves them.
//!
//! The table holds immutable snapshots of each execution, written by the executions worker.
//! `ReplacingMergeTree` and the `version` column make updates and deletes append-only: a single
//! execution resolves its latest snapshot with `argMax(…, version)`, and lists and counts read the
//! table with `FINAL`. Every query here is PHP's, with the same parameters.

use std::fmt::Write as _;

use php_std::datetime::TzInfo;
use serde_json::Value as Json;
use utopia_database::value::{from_query, to_long, to_text};
use utopia_database::{Document, Query, Value, datetime};
use utopia_query::{IntoValue, Method};

use crate::{Error, ErrorType, Result};

const TABLE: &str = "executions";

/// `Store::NEVER`: the expiry of a row kept forever.
const NEVER: &str = "2299-12-31 23:59:59";

/// `Store::VERSION_SHIFT`: a version is a rank in the top bits, then the time in microseconds.
const VERSION_SHIFT: u32 = 60;

/// `Store::VERSION_DELETE_RANK`: a tombstone outranks every status.
const DELETE_RANK: i64 = 7;

/// `Store::COLUMNS`.
const COLUMNS: [&str; 22] = [
    "projectId",
    "id",
    "createdAt",
    "updatedAt",
    "sequence",
    "permissions",
    "readRoles",
    "resourceInternalId",
    "resourceId",
    "resourceType",
    "deploymentInternalId",
    "deploymentId",
    "trigger",
    "status",
    "responseStatusCode",
    "duration",
    "requestMethod",
    "requestPath",
    "document",
    "expiresAt",
    "deleted",
    "version",
];

/// A column's ClickHouse type, as `Store::parameter()` binds a value to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    String,
    DateTime,
    UInt64,
    Int32,
    Float64,
}

/// `Store::QUERY_COLUMNS`: the column a query attribute reads, and its type.
fn column(attribute: &str) -> Result<(&'static str, Kind)> {
    Ok(match attribute {
        "$id" => ("id", Kind::String),
        "$createdAt" => ("createdAt", Kind::DateTime),
        "$updatedAt" => ("updatedAt", Kind::DateTime),
        "$sequence" => ("sequence", Kind::UInt64),
        "resourceInternalId" => ("resourceInternalId", Kind::String),
        "resourceId" => ("resourceId", Kind::String),
        "resourceType" => ("resourceType", Kind::String),
        "deploymentId" => ("deploymentId", Kind::String),
        "trigger" => ("trigger", Kind::String),
        "status" => ("status", Kind::String),
        "responseStatusCode" => ("responseStatusCode", Kind::Int32),
        "duration" => ("duration", Kind::Float64),
        "requestMethod" => ("requestMethod", Kind::String),
        "requestPath" => ("requestPath", Kind::String),
        _ => return Err(Error::internal(format!("Unsupported execution query attribute: {attribute}"))),
    })
}

/// `/^[A-Za-z_][A-Za-z0-9_]*$/`, quoted.
fn identifier(value: &str) -> Result<String> {
    let valid = value.bytes().next().is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if !valid {
        return Err(Error::internal(format!("Invalid ClickHouse identifier: {value}")));
    }
    Ok(format!("`{value}`"))
}

/// The query parameters of one statement: `{p<n>:Type}` placeholders, numbered as PHP numbers
/// them (`'p' . count($params)`).
#[derive(Debug, Default)]
struct Params(Vec<(String, String)>);

impl Params {
    fn set(&mut self, name: &str, value: impl Into<String>) {
        self.0.push((name.to_owned(), value.into()));
    }

    /// `Store::parameter()`: the value cast to the column's type, as a placeholder.
    fn bind(&mut self, kind: Kind, value: &Value) -> Result<String> {
        let name = format!("p{}", self.0.len());
        let (text, placeholder) = match kind {
            Kind::UInt64 => (to_long(value).to_string(), "UInt64"),
            Kind::Int32 => (to_long(value).to_string(), "Int32"),
            Kind::Float64 => (php_float(utopia_database::value::to_plain(value).to_double()), "Float64"),
            Kind::DateTime => (date(&to_text(value))?, "String"),
            Kind::String => (to_text(value), "String"),
        };
        self.0.push((name.clone(), text));
        Ok(format!("{{{name}:{placeholder}}}"))
    }
}

/// `(string) $float`, as ClickHouse reads a `Float64` parameter.
fn php_float(value: f64) -> String {
    let value: php_std::Value = php_std::Value::Float(value);
    value.to_php_string().map(|s| String::from_utf8_lossy(s.as_bytes()).into_owned()).unwrap_or_default()
}

/// `DateTime::setTimezone($value)`: the date in the database format, as the table keeps it.
fn date(value: &str) -> Result<String> {
    utopia_database::datetime::set_timezone(value).map_err(Error::from)
}

/// What `compileQueries()` makes of a list's queries.
struct Compiled {
    filters: Vec<String>,
    order: Vec<Order>,
    limit: i64,
    offset: i64,
    cursor: Option<Method>,
}

/// An order of the list: the attribute and whether it is ascending; `None` for `orderRandom`.
type Order = Option<(String, bool)>;

/// The executions store over a ClickHouse client.
#[derive(Debug, Clone)]
pub struct Store {
    /// The client and the quoted table, or why there is none (PHP fails each read the same way).
    connection: std::result::Result<(utopia_clickhouse::Client, String), String>,
    /// How long a tombstone is kept, in seconds; 0 keeps it forever.
    retention: i64,
}

impl Store {
    /// The store of `dsn` (`executionStore`). Without a DSN, or with one that does not parse,
    /// every read fails as PHP's does.
    pub fn new(dsn: &str, retention: i64) -> Self {
        if dsn.is_empty() {
            return Self { connection: Err("Execution ClickHouse connection is not configured".to_owned()), retention };
        }
        let connection = utopia_clickhouse::Client::from_dsn(dsn)
            .map_err(|e| format!("Invalid execution ClickHouse DSN: {e}"))
            .and_then(|client| {
                let table = format!(
                    "{}.{}",
                    identifier(client.database()).map_err(|e| e.message.into_owned())?,
                    identifier(TABLE).map_err(|e| e.message.into_owned())?
                );
                Ok((client, table))
            });
        if let Err(reason) = &connection {
            tracing::warn!(reason = reason.as_str(), "the executions store is unavailable");
        }
        Self { connection, retention }
    }

    fn connection(&self) -> Result<(&utopia_clickhouse::Client, &str)> {
        match &self.connection {
            Ok((client, table)) => Ok((client, table.as_str())),
            Err(reason) => Err(Error::internal(reason.clone())),
        }
    }

    /// `Store::query()` of a `FORMAT JSON` read: its `data` rows.
    async fn rows(&self, sql: &str, params: &Params) -> Result<Vec<Json>> {
        let (client, _) = self.connection()?;
        let body = client
            .select(sql, &params.0)
            .await
            .map_err(|e| Error::internal(format!("ClickHouse execution query failed: {e}")))?;
        let mut decoded: Json = serde_json::from_slice(&body).unwrap_or(Json::Null);
        Ok(match decoded.get_mut("data").map(Json::take) {
            Some(Json::Array(rows)) => rows,
            _ => Vec::new(),
        })
    }

    /// `Store::get($projectId, $executionId, $roles)`: the execution's latest snapshot, unless it
    /// is deleted or none of `roles` may read it; an empty document otherwise. `None` for roles
    /// skips authorization (keys and privileged users).
    pub async fn get(&self, project_id: &str, execution_id: &str, roles: Option<&[String]>) -> Result<Document> {
        let mut params = Params::default();
        params.set("projectId", project_id);
        params.set("executionId", execution_id);
        let permission = permission_sql(roles, &mut params)?;
        let latest = self.latest_sql("source.projectId = {projectId:String} AND source.id = {executionId:String}")?;
        let sql = format!("SELECT `document` FROM ({latest}) WHERE deleted = 0{permission} LIMIT 1 FORMAT JSON");
        let rows = self.rows(&sql, &params).await?;
        Ok(document(rows.first().and_then(|row| row.get("document"))))
    }

    /// `Store::find($projectId, $queries, $roles)`: the executions the queries select, in their
    /// order. `cursor` is the execution the cursor query names.
    pub async fn find(
        &self,
        project_id: &str,
        queries: &[Query],
        cursor: Option<&Document>,
        roles: Option<&[String]>,
    ) -> Result<Vec<Document>> {
        let mut params = Params::default();
        params.set("projectId", project_id);
        let mut compiled = compile(queries, &mut params)?;
        let permission = permission_sql(roles, &mut params)?;
        if let Some(permission) = permission.strip_prefix(" AND ") {
            compiled.filters.push(permission.to_owned());
        }
        if let (Some(method), Some(document)) = (compiled.cursor, cursor) {
            let sql = cursor_sql(method, document, &compiled.order, &mut params)?;
            if !sql.is_empty() {
                compiled.filters.push(sql);
            }
        }
        let before = compiled.cursor == Some(Method::CursorBefore);
        let mut filters = vec!["projectId = {projectId:String}".to_owned()];
        filters.extend(compiled.filters);
        let sql = format!(
            "SELECT `document` FROM {} FINAL WHERE {} ORDER BY {} LIMIT {} OFFSET {} FORMAT JSON",
            self.connection()?.1,
            filters.join(" AND "),
            order_sql(&compiled.order, before)?,
            compiled.limit,
            compiled.offset,
        );
        let mut documents: Vec<Document> = self
            .rows(&sql, &params)
            .await?
            .iter()
            .map(|row| document(row.get("document")))
            .filter(|document| !document.is_empty())
            .collect();
        if before {
            documents.reverse();
        }
        Ok(documents)
    }

    /// `Store::count($projectId, $queries, $max, $roles)`: how many executions the filters
    /// select, up to `max`.
    pub async fn count(&self, project_id: &str, queries: &[Query], max: i64, roles: Option<&[String]>) -> Result<i64> {
        let mut params = Params::default();
        params.set("projectId", project_id);
        params.set("max", max.to_string());
        let mut compiled = compile(queries, &mut params)?;
        let permission = permission_sql(roles, &mut params)?;
        if let Some(permission) = permission.strip_prefix(" AND ") {
            compiled.filters.push(permission.to_owned());
        }
        let mut filters = vec!["projectId = {projectId:String}".to_owned()];
        filters.extend(compiled.filters);
        // Stop once enough latest, visible rows match. Capping count() itself scans every match.
        let sql = format!(
            "SELECT count() AS total FROM (SELECT 1 FROM {} FINAL WHERE {} LIMIT {{max:UInt64}}) FORMAT JSON",
            self.connection()?.1,
            filters.join(" AND ")
        );
        let rows = self.rows(&sql, &params).await?;
        Ok(match rows.first().and_then(|row| row.get("total")) {
            Some(Json::Number(n)) => n.as_i64().unwrap_or(0),
            Some(Json::String(s)) => php_std::format::str_to_int(s.as_bytes()),
            _ => 0,
        })
    }

    /// `Store::delete($projectId, $document)`: writes a tombstone, a last snapshot that hides
    /// every other one of the execution. It is readable once this returns.
    pub async fn delete(&self, project_id: &str, execution: &Document) -> Result<()> {
        let (client, _) = self.connection()?;
        let row = self.tombstone(project_id, execution.clone())?;
        client
            .clone()
            .with_setting("async_insert", "0")
            .insert(TABLE, [row], COLUMNS.map(str::to_owned).to_vec())
            .await
            .map_err(|e| Error::internal(format!("ClickHouse execution insert failed: {e}")))
    }

    fn tombstone(&self, project_id: &str, mut execution: Document) -> Result<utopia_query::Value> {
        let now = php_std::datetime::DateTime::new(b"now", None, &TzInfo::utc())
            .map_err(|_| Error::internal("The current time is unavailable"))?;
        let created_at = match execution.created_at() {
            Some(created_at) if !created_at.is_empty() => created_at.to_owned(),
            _ => datetime::now(),
        };
        let updated_at = match execution.updated_at() {
            Some(updated_at) if !updated_at.is_empty() => updated_at.to_owned(),
            _ => created_at.clone(),
        };
        let mut sequence = execution.sequence().map_or(0, to_long);
        if sequence <= 0 {
            let created = php_std::datetime::DateTime::new(created_at.as_bytes(), None, &TzInfo::utc());
            let created = created.as_ref().unwrap_or(&now);
            sequence = created.timestamp() * 1_000_000 + created.microsecond();
        }
        execution
            .put("$createdAt", Value::from(datetime::format_tz(Some(&created_at)).as_deref().unwrap_or(&created_at)));
        execution
            .put("$updatedAt", Value::from(datetime::format_tz(Some(&updated_at)).as_deref().unwrap_or(&updated_at)));
        execution.put("$sequence", Value::Int(sequence));

        let expires_at = if self.retention <= 0 {
            NEVER.to_owned()
        } else {
            datetime::add_seconds(&mut now.clone(), self.retention)?
        };
        let version = (DELETE_RANK << VERSION_SHIFT) + now.timestamp() * 1_000_000 + now.microsecond();
        let permissions = execution.permissions()?;
        let read_roles = execution.permissions_by_type("read")?;
        let list = |values: Vec<String>| utopia_query::list(values.into_iter().map(IntoValue::into_value)).into_value();
        let text = |key: &str| execution.get(key).map(to_text).unwrap_or_default().into_value();
        let document = php_std::json::encode(
            &Value::Array(execution.array_copy()),
            php_std::json::Flags::THROW_ON_ERROR,
            php_std::json::DEFAULT_DEPTH,
        )
        .map_err(|error| Error::internal(error.message().to_string()))?;

        let row = COLUMNS.map(|column| {
            let value = match column {
                "projectId" => project_id.into_value(),
                "id" => execution.id().into_value(),
                "createdAt" => date(&created_at)?.into_value(),
                "updatedAt" => date(&updated_at)?.into_value(),
                "sequence" => sequence.into_value(),
                "permissions" => list(permissions.clone()),
                "readRoles" => list(read_roles.clone()),
                "responseStatusCode" => execution.get(column).map_or(0, to_long).into_value(),
                "duration" => execution
                    .get(column)
                    .map_or(0.0, |duration| utopia_database::value::to_plain(duration).to_double())
                    .into_value(),
                "document" => document.as_str().into_value(),
                "expiresAt" => expires_at.as_str().into_value(),
                "deleted" => 1_i64.into_value(),
                "version" => version.into_value(),
                _ => text(column),
            };
            Ok((column, value))
        });
        let row: utopia_query::Array = row
            .into_iter()
            .map(|cell: Result<_>| cell.map(|(column, value)| (php_std::ArrayKey::from(column), value)))
            .collect::<Result<_>>()?;
        Ok(row.into_value())
    }

    /// `Store::latestSql()`: each execution's latest snapshot, among those `condition` selects.
    fn latest_sql(&self, condition: &str) -> Result<String> {
        let mut columns = Vec::with_capacity(COLUMNS.len());
        for column in COLUMNS {
            match column {
                "projectId" | "id" => columns.push(format!("source.{column} AS {column}")),
                "version" => {}
                _ => columns.push(format!("argMax(source.{column}, source.version) AS {column}")),
            }
        }
        Ok(format!(
            "SELECT {} FROM {} AS source WHERE {condition} GROUP BY source.projectId, source.id",
            columns.join(", "),
            self.connection()?.1
        ))
    }
}

/// `Store::document($json)`: the stored document, its dates with their offset; an empty
/// document when there is none.
fn document(json: Option<&Json>) -> Document {
    let Some(Json::String(json)) = json else { return Document::default() };
    if json.is_empty() {
        return Document::default();
    }
    let Ok(Value::Array(data)) = php_std::json::decode_ext::<utopia_database::value::Ext>(
        json.as_bytes(),
        Some(true),
        php_std::json::DEFAULT_DEPTH,
        php_std::json::Flags::NONE,
    ) else {
        return Document::default();
    };
    let Ok(mut document) = Document::new(data) else { return Document::default() };
    for attribute in ["$createdAt", "$updatedAt", "scheduledAt"] {
        let Some(Value::Str(value)) = document.get(attribute) else { continue };
        if value.is_empty() {
            continue;
        }
        let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
        if let Some(formatted) = utopia_database::datetime::format_tz(Some(&value)) {
            document.put(attribute, Value::from(formatted.as_str()));
        }
    }
    document
}

/// `Store::permissionSql($roles)`: ` AND hasAny(readRoles, [...])`, ` AND 0` for no roles, and
/// nothing when authorization is skipped.
fn permission_sql(roles: Option<&[String]>, params: &mut Params) -> Result<String> {
    let Some(roles) = roles else { return Ok(String::new()) };
    if roles.is_empty() {
        return Ok(" AND 0".to_owned());
    }
    let mut placeholders = Vec::with_capacity(roles.len());
    for role in roles {
        placeholders.push(params.bind(Kind::String, &Value::from(role.as_str()))?);
    }
    Ok(format!(" AND hasAny(readRoles, [{}])", placeholders.join(", ")))
}

/// `Store::compileQueries()`: the filters (`deleted = 0` first), the order (made unique by
/// `$sequence` and `$id`), the limit, the offset and the cursor's direction.
fn compile(queries: &[Query], params: &mut Params) -> Result<Compiled> {
    let mut filters = vec!["deleted = 0".to_owned()];
    let mut order: Vec<Order> = Vec::new();
    let mut limit = 25;
    let mut offset = 0;
    let mut cursor = None;
    let first =
        |query: &Query, default: i64| query.values().values().next().map(from_query).map_or(default, |v| to_long(&v));
    for query in queries {
        match query.method() {
            Method::OrderAsc => order.push(Some((query.attribute().to_owned(), true))),
            Method::OrderDesc => order.push(Some((query.attribute().to_owned(), false))),
            Method::OrderRandom => order.push(None),
            Method::Limit => limit = first(query, 25).max(1),
            Method::Offset => offset = first(query, 0).max(0),
            Method::CursorAfter | Method::CursorBefore => cursor = Some(query.method()),
            Method::Select => {}
            _ => filters.push(filter_sql(query, params)?),
        }
    }
    if order.is_empty() {
        order.push(Some(("$sequence".to_owned(), false)));
    }
    fn attribute(o: &Order) -> Option<&str> {
        o.as_ref().map(|(attribute, _)| attribute.as_str())
    }
    let unique = order.iter().any(|o| matches!(attribute(o), Some("$id" | "$sequence")));
    if !unique {
        // The first order's direction when it is a date, else ascending.
        let ascending = match &order[0] {
            Some((attribute, ascending)) if matches!(attribute.as_str(), "$createdAt" | "$updatedAt") => *ascending,
            _ => true,
        };
        order.push(Some(("$sequence".to_owned(), ascending)));
    }
    if !order.iter().any(|o| attribute(o) == Some("$id")) {
        // Ascending only after an ascending order; descending after a descending or random one.
        let ascending = matches!(order.last(), Some(Some((_, true))));
        order.push(Some(("$id".to_owned(), ascending)));
    }
    Ok(Compiled { filters, order, limit, offset, cursor })
}

/// `Store::filterSql()`.
fn filter_sql(query: &utopia_query::Query, params: &mut Params) -> Result<String> {
    let method = query.method();
    if matches!(method, Method::And | Method::Or) {
        let mut parts = Vec::new();
        for nested in query.nested() {
            parts.push(filter_sql(nested, params)?);
        }
        if parts.is_empty() {
            return Err(Error::internal("Empty logical execution query"));
        }
        return Ok(format!("({})", parts.join(if method == Method::And { " AND " } else { " OR " })));
    }
    if matches!(method, Method::Exists | Method::NotExists) {
        let mut parts = Vec::new();
        for attribute in query.values().values() {
            let (column, _) = column(&to_text(&from_query(attribute)))?;
            parts.push(format!("{column}{}", if method == Method::Exists { " != ''" } else { " = ''" }));
        }
        if parts.is_empty() {
            return Err(Error::internal("Empty execution exists query"));
        }
        return Ok(format!("({})", parts.join(" AND ")));
    }
    let (column, kind) = column(query.attribute())?;
    let mut values = Vec::new();
    for value in query.values().values() {
        values.push(params.bind(kind, &from_query(value))?);
    }
    let at = |i: usize| values.get(i).cloned().unwrap_or_default();
    let positions = |negated: bool, joiner: &str| {
        let parts: Vec<String> = values
            .iter()
            .map(|value| format!("position({column}, {value}) {}", if negated { "= 0" } else { "> 0" }))
            .collect();
        format!("({})", parts.join(joiner))
    };
    Ok(match method {
        Method::Equal => format!("{column} IN ({})", values.join(", ")),
        Method::NotEqual => format!("{column} NOT IN ({})", values.join(", ")),
        Method::LessThan => format!("{column} < {}", at(0)),
        Method::LessThanEqual => format!("{column} <= {}", at(0)),
        Method::GreaterThan => format!("{column} > {}", at(0)),
        Method::GreaterThanEqual => format!("{column} >= {}", at(0)),
        Method::Between => format!("{column} BETWEEN {} AND {}", at(0), at(1)),
        Method::NotBetween => format!("{column} NOT BETWEEN {} AND {}", at(0), at(1)),
        Method::Contains | Method::ContainsAny => positions(false, " OR "),
        Method::ContainsAll => positions(false, " AND "),
        Method::NotContains => positions(true, " AND "),
        Method::Search => format!("positionCaseInsensitive({column}, {}) > 0", at(0)),
        Method::NotSearch => format!("positionCaseInsensitive({column}, {}) = 0", at(0)),
        Method::StartsWith => format!("startsWith({column}, {})", at(0)),
        Method::NotStartsWith => format!("NOT startsWith({column}, {})", at(0)),
        Method::EndsWith => format!("endsWith({column}, {})", at(0)),
        Method::NotEndsWith => format!("NOT endsWith({column}, {})", at(0)),
        Method::Regex => format!("match({column}, {})", at(0)),
        Method::IsNull => format!("{column} = ''"),
        Method::IsNotNull => format!("{column} != ''"),
        other => return Err(Error::internal(format!("Unsupported execution query method: {}", other.as_str()))),
    })
}

/// `Store::orderSql()`: the order, reversed for a `cursorBefore` page.
fn order_sql(order: &[Order], before: bool) -> Result<String> {
    let mut parts = Vec::with_capacity(order.len());
    for order in order {
        let Some((attribute, ascending)) = order else {
            parts.push("rand()".to_owned());
            continue;
        };
        let (column, _) = column(attribute)?;
        let ascending = *ascending != before;
        parts.push(format!("{column} {}", if ascending { "ASC" } else { "DESC" }));
    }
    Ok(parts.join(", "))
}

/// `Store::cursorSql()`: the executions after (or before) `document` in the list's order.
fn cursor_sql(method: Method, document: &Document, order: &[Order], params: &mut Params) -> Result<String> {
    if document.is_empty() || matches!(order.first(), Some(None)) {
        return Ok(String::new());
    }
    let after = method == Method::CursorAfter;
    let mut branches = Vec::with_capacity(order.len());
    let mut equal: Vec<String> = Vec::new();
    for order in order {
        let (attribute, ascending) = order.as_ref().map_or(("", true), |(a, asc)| (a.as_str(), *asc));
        let (column, kind) = column(attribute)?;
        let value = match attribute {
            "$id" => Some(Value::from(document.id())),
            "$createdAt" => document.created_at().map(Value::from),
            "$updatedAt" => document.updated_at().map(Value::from),
            "$sequence" => document.sequence().cloned(),
            other => document.get(other).cloned(),
        };
        let Some(value) = value else {
            return Err(Error::with_message(
                ErrorType::DatabaseQueryOrderNull,
                format!(
                    "The order attribute '{attribute}' had a null value. Cursor pagination requires all documents order attribute values are non-null."
                ),
            ));
        };
        let parameter = params.bind(kind, &value)?;
        let operator = if ascending == after { ">" } else { "<" };
        let mut branch = String::from("(");
        for condition in &equal {
            let _ = write!(branch, "{condition} AND ");
        }
        let _ = write!(branch, "{column} {operator} {parameter})");
        branches.push(branch);
        equal.push(format!("{column} = {parameter}"));
    }
    Ok(format!("({})", branches.join(" OR ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compiled(queries: &[Query]) -> (Compiled, Params) {
        let mut params = Params::default();
        params.set("projectId", "p1");
        let compiled = compile(queries, &mut params).unwrap();
        (compiled, params)
    }

    /// `compileQueries()`: `$sequence` then `$id` follow the order, descending by default.
    #[test]
    fn the_order_is_made_unique() {
        let sql = |queries: &[Query]| order_sql(&compiled(queries).0.order, false).unwrap();
        assert_eq!(sql(&[]), "sequence DESC, id DESC");
        assert_eq!(sql(&[Query::order_asc("status", None)]), "status ASC, sequence ASC, id ASC");
        assert_eq!(sql(&[Query::order_desc("status", None)]), "status DESC, sequence ASC, id ASC");
        assert_eq!(sql(&[Query::order_desc("$createdAt", None)]), "createdAt DESC, sequence DESC, id DESC");
        assert_eq!(sql(&[Query::order_random()]), "rand(), sequence ASC, id ASC");
        let (c, _) = compiled(&[Query::order_asc("$id", None)]);
        assert_eq!(order_sql(&c.order, true).unwrap(), "id DESC");
    }

    /// `filterSql()` and `parameter()`: placeholders numbered by the parameters before them.
    #[test]
    fn filters_bind_their_values() {
        let queries = [
            Query::equal("status", ["completed", "failed"]),
            Query::limit(0),
            Query::offset(-3),
            Query::or([
                Query::equal("status", ["failed"]),
                Query::and([
                    Query::equal("status", ["waiting", "processing"]),
                    Query::less_than("$createdAt", "2026-01-01T10:00:00.000+02:00"),
                ]),
            ]),
            Query::greater_than("duration", 1.5),
            Query::select(["status"]),
        ];
        let (c, params) = compiled(&queries);
        assert_eq!(
            c.filters,
            [
                "deleted = 0",
                "status IN ({p1:String}, {p2:String})",
                "(status IN ({p3:String}) OR (status IN ({p4:String}, {p5:String}) AND createdAt < {p6:String}))",
                "duration > {p7:Float64}",
            ]
        );
        assert_eq!((c.limit, c.offset), (1, 0));
        assert_eq!(params.0[6], ("p6".to_owned(), "2026-01-01 08:00:00.000".to_owned()));
        assert_eq!(params.0[7], ("p7".to_owned(), "1.5".to_owned()));
    }

    #[test]
    fn permissions_name_the_read_roles() {
        let mut params = Params::default();
        assert_eq!(permission_sql(None, &mut params).unwrap(), "");
        assert_eq!(permission_sql(Some(&[]), &mut params).unwrap(), " AND 0");
        let roles = ["any".to_owned(), "user:u1".to_owned()];
        assert_eq!(
            permission_sql(Some(&roles), &mut params).unwrap(),
            " AND hasAny(readRoles, [{p0:String}, {p1:String}])"
        );
    }

    /// `cursorSql()`: each order a branch, after the ones before it are equal.
    #[test]
    fn a_cursor_pages_after_its_execution() {
        let cursor = document(Some(&Json::String(
            r#"{"$id":"e2","$sequence":7,"$createdAt":"2026-01-01 00:00:00.000","status":"failed"}"#.to_owned(),
        )));
        assert_eq!(cursor.get("$createdAt"), Some(&Value::from("2026-01-01T00:00:00.000+00:00")));
        let (c, mut params) = compiled(&[]);
        let sql = cursor_sql(Method::CursorAfter, &cursor, &c.order, &mut params).unwrap();
        assert_eq!(sql, "((sequence < {p1:UInt64}) OR (sequence = {p1:UInt64} AND id < {p2:String}))");
        let order = [Some(("trigger".to_owned(), true))];
        let error = cursor_sql(Method::CursorAfter, &cursor, &order, &mut params).unwrap_err();
        assert_eq!(error.kind, ErrorType::DatabaseQueryOrderNull);
    }

    #[test]
    fn a_stored_document_that_is_not_one_is_empty() {
        assert!(document(None).is_empty());
        assert!(document(Some(&Json::String(String::new()))).is_empty());
        assert!(document(Some(&Json::String("[1".to_owned()))).is_empty());
        assert!(document(Some(&Json::String("3".to_owned()))).is_empty());
    }
}
