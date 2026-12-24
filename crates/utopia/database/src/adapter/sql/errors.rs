//! Driver errors as the library's.
//!
//! PHP: `processException()` and `processSelectException()` of `SQL`,
//! `Postgres`, `MariaDB`, `MySQL` and `SQLite`, `getViolatedKey()`,
//! `getViolatedColumns()`, `Postgres::isUndefinedAlias()`, `isTransient()`.

use php_std::pcre;

use super::{Engine, Sql};
use crate::adapter::Adapter;
use crate::error::{Error, Kind, Mark, UNIQUE_MESSAGE};
use crate::storage;

/// `MariaDB::INVALID_REGEX_ERRORS`: ER_REGEXP_ERROR, for a pattern PCRE
/// cannot compile or run (8.3.4).
const MARIADB_INVALID_REGEX_ERRORS: &[i64] = &[1139];

/// `MySQL::INVALID_REGEX_ERRORS`: ER_REGEXP_ERROR and the errors for a
/// pattern ICU cannot compile or run (8.3.4).
const MYSQL_INVALID_REGEX_ERRORS: &[i64] =
    &[1139, 3685, 3688, 3689, 3690, 3691, 3692, 3693, 3694, 3695, 3696, 3697, 3698, 3700, 3887];

/// `MariaDB::INVALID_GEOMETRY_ERRORS`: ER_GIS_INVALID_DATA (8.3.4).
const MARIADB_INVALID_GEOMETRY_ERRORS: &[i64] = &[3037];

/// `MySQL::INVALID_GEOMETRY_ERRORS`: ER_GIS_INVALID_DATA,
/// ER_LONGITUDE_OUT_OF_RANGE and ER_LATITUDE_OUT_OF_RANGE (8.3.4).
const MYSQL_INVALID_GEOMETRY_ERRORS: &[i64] = &[3037, 3616, 3617];

/// `MariaDB::SCHEMA_LIMIT_ERRORS`: ER_TOO_MANY_KEYS, ER_TOO_MANY_KEY_PARTS,
/// ER_TOO_BIG_FIELDLENGTH, ER_TOO_MANY_FIELDS and ER_TOO_BIG_ROWSIZE, a
/// table definition the engine refuses for exceeding one of its own limits
/// (10.2.3).
const SCHEMA_LIMIT_ERRORS: &[(i64, &str)] = &[
    (1069, "Index limit reached"),
    (1070, "Index attribute limit reached"),
    (1074, "Attribute size limit reached"),
    (1117, "Column limit reached"),
    (1118, "Row width limit reached"),
];

/// `Postgres::QUOTED_IDENTIFIER`.
const QUOTED_IDENTIFIER: &[u8] = "/[\"\u{AB}\u{BB}\u{201C}\u{201D}\u{201E}\u{300C}\u{300D}][\\s\u{A0}\u{202F}]*([^\"\u{AB}\u{BB}\u{201C}\u{201D}\u{201E}\u{300C}\u{300D}]+?)[\\s\u{A0}\u{202F}]*[\"\u{AB}\u{BB}\u{201C}\u{201D}\u{201E}\u{300C}\u{300D}]/u".as_bytes();

/// `Postgres::HASHED_IDENTIFIER`.
const HASHED_IDENTIFIER: &[u8] = b"/^[0-9a-f]{32}(?:_[A-Za-z0-9_-]+)?$/";

/// The first group `pattern` matches in `subject`, as `preg_match()`.
fn first_group(pattern: &[u8], subject: &[u8]) -> Option<Vec<u8>> {
    let result = pcre::preg_match(pattern, subject, 0, 0).ok()?;
    if !matches!(result.value.result, pcre::Value::Int(1)) {
        return None;
    }
    let matches = result.value.matches?;
    match matches.get(&pcre::Key::Int(1))? {
        pcre::Value::Str(group) => Some(group.clone()),
        _ => None,
    }
}

/// Whether `pattern` matches `subject` (`preg_match() === 1`).
fn matches(pattern: &[u8], subject: &[u8]) -> bool {
    pcre::preg_match(pattern, subject, 0, 0).is_ok_and(|r| matches!(r.value.result, pcre::Value::Int(1)))
}

/// `stripos($haystack, $needle) !== false`.
fn contains_ci(haystack: &str, needle: &str) -> bool {
    haystack.to_ascii_lowercase().contains(&needle.to_ascii_lowercase())
}

/// `MariaDB::getViolatedKey()`: the key a duplicate entry names, at the end of the message: the value
/// before it is printed unescaped, so it may hold the same words.
pub(crate) fn violated_key(message: &str) -> Option<String> {
    first_group(br"/for key '(?:[^'.]*\.)?([^']+)'$/D", message.as_bytes())
        .map(|g| String::from_utf8_lossy(&g).into_owned())
}

/// The columns, trimmed and sorted as `sort()` sorts strings.
fn sorted_columns(group: &[u8], trim: &[u8], after_dot: bool) -> Vec<String> {
    let mut columns: Vec<String> = group
        .split(|b| *b == b',')
        .map(|c| {
            let column = match (after_dot, c.iter().rposition(|b| *b == b'.')) {
                (true, Some(i)) => &c[i + 1..],
                _ => c,
            };
            String::from_utf8_lossy(php_std::string::trim(column, trim)).into_owned()
        })
        .collect();
    columns.sort_by(|a, b| php_std::string::strcmp(a.as_bytes(), b.as_bytes()).cmp(&0));
    columns
}

/// `Postgres::getViolatedColumns()`: the columns a unique violation names.
pub(crate) fn postgres_violated_columns(message: &str) -> Option<Vec<String>> {
    first_group(br"/Key \(([^)]+)\)=/", message.as_bytes()).map(|g| sorted_columns(&g, b" \t\"'", false))
}

/// `SQLite::getViolatedColumns()`.
pub(crate) fn sqlite_violated_columns(message: &str) -> Option<Vec<String>> {
    first_group(br"/UNIQUE constraint failed:\s*(.+)/", message.as_bytes()).map(|g| sorted_columns(&g, b" \t`\"", true))
}

/// Whether violated columns name only the document key.
fn is_document_key(columns: &Option<Vec<String>>) -> bool {
    match columns {
        None => true,
        Some(columns) => {
            columns == &[storage::UID.to_owned()] || columns == &[storage::TENANT.to_owned(), storage::UID.to_owned()]
        }
    }
}

impl Sql {
    /// `processException()`: a driver error ([`Kind::Driver`]) mapped to the
    /// library's error it means, carrying it as its previous error; any
    /// other error as it is.
    pub(crate) fn process_exception(&self, e: Error) -> Error {
        if e.kind() != Kind::Driver {
            return e;
        }
        let state = e.state().unwrap_or("").to_owned();
        let code = e.driver_code();
        let message = e.message().to_owned();
        let mapped = |kind: Kind, text: &str| -> Option<(Kind, String)> { Some((kind, text.to_owned())) };
        let is = |s: &str, c: i64| state == s && code == Some(c);
        // PostgreSQL reports no error number: its SQLSTATE says it all.
        let pg = |s: &str| state == s;
        let found: Option<(Kind, String)> = match self.engine {
            Engine::Postgres => {
                if pg("57014") {
                    mapped(Kind::Timeout, "Query timed out")
                } else if pg("42P07") {
                    mapped(Kind::Duplicate, "Collection already exists")
                } else if pg("42701") {
                    mapped(Kind::Duplicate, "Attribute already exists")
                } else if pg("23505") {
                    if is_document_key(&postgres_violated_columns(&message)) {
                        mapped(Kind::Duplicate, "Document already exists")
                    } else {
                        mapped(Kind::Unique, UNIQUE_MESSAGE)
                    }
                } else if pg("22001") {
                    mapped(Kind::Truncate, "Resize would result in data truncation")
                } else if pg("22003") {
                    mapped(Kind::Limit, "Numeric value out of range")
                } else if pg("2201B") {
                    mapped(Kind::Query, "Invalid regular expression")
                } else if pg("2201F") {
                    mapped(Kind::Limit, "Invalid argument for power function")
                } else if pg("22008") {
                    mapped(Kind::Limit, "Datetime field overflow")
                } else if pg("54011") {
                    mapped(Kind::Limit, "Column limit reached")
                } else if pg("54000") && message.contains("index row") {
                    mapped(Kind::Limit, "Index row size exceeds the maximum")
                } else if pg("42P01") {
                    if self.is_undefined_alias(&message) {
                        mapped(Kind::Query, "Query references an undefined table or alias")
                    } else {
                        mapped(Kind::NotFound, "Collection not found")
                    }
                } else if pg("42703") {
                    mapped(Kind::NotFound, "Attribute not found")
                } else if pg("42P10")
                    && message.contains("for SELECT DISTINCT, ORDER BY expressions must appear in select list")
                {
                    mapped(
                        Kind::Query,
                        "A distinct() query can only be ordered by a selected attribute on this database",
                    )
                } else if pg("40P01") {
                    mapped(Kind::Contention, "Deadlock detected")
                } else if pg("40001") {
                    mapped(Kind::Contention, "Could not serialize access due to a concurrent update")
                } else if pg("55P03") {
                    mapped(Kind::Contention, "Lock not available")
                } else if pg("22021") {
                    mapped(Kind::Character, "Invalid character")
                } else if pg("42883") {
                    mapped(Kind::Query, "Query applies a function or operator the attribute type does not support")
                } else {
                    None
                }
            }
            Engine::MariaDb | Engine::MySql => {
                let mysql = if self.engine == Engine::MySql {
                    if is("HY000", 1366) {
                        mapped(Kind::Character, "Invalid character")
                    } else if is("HY000", 3024) || is("HY000", 3699) {
                        mapped(Kind::Timeout, "Query timed out")
                    } else if is("HY000", 3837) {
                        mapped(Kind::Dependency, "Attribute cannot be deleted because it is used in an index")
                    } else if is("22004", 1138) {
                        mapped(Kind::Structure, "Attribute does not allow null values")
                    } else {
                        None
                    }
                } else {
                    None
                };
                mysql.or_else(|| self.mariadb_exception(&state, code, &message, self.engine == Engine::MySql))
            }
            Engine::Sqlite => {
                let sqlite = |c: i64| state == "HY000" && code == Some(c);
                if sqlite(1) && contains_ci(&message, "already exists") {
                    mapped(Kind::Duplicate, "Collection already exists")
                } else if sqlite(1) && contains_ci(&message, "no such table") {
                    mapped(Kind::NotFound, "Collection not found")
                } else if sqlite(1) && contains_ci(&message, "no such column") {
                    mapped(Kind::NotFound, "Attribute not found")
                } else if sqlite(1) && contains_ci(&message, "duplicate column name") {
                    mapped(Kind::Duplicate, "Attribute already exists")
                } else if sqlite(1) && contains_ci(&message, "integer overflow") {
                    mapped(Kind::Limit, "Value out of range")
                } else if ((sqlite(1) || sqlite(19)) || state == "23000")
                    && (code == Some(19)
                        || state == "23000"
                        || contains_ci(&message, "unique")
                        || contains_ci(&message, "duplicate"))
                {
                    if is_document_key(&sqlite_violated_columns(&message)) {
                        mapped(Kind::Duplicate, "Document already exists")
                    } else {
                        mapped(Kind::Unique, UNIQUE_MESSAGE)
                    }
                } else if sqlite(18) {
                    mapped(Kind::Limit, "Value too large")
                } else if sqlite(5) {
                    mapped(Kind::Contention, "Database is locked")
                } else {
                    None
                }
            }
        };
        match found {
            Some((kind, text)) => {
                let mut error = Error::new(kind, text).with_string_code(state.as_bytes()).with_previous(e);
                if kind == Kind::Duplicate && self.names_document_key(&message) {
                    error.mark(Mark::Identifier);
                }
                error
            }
            None => e,
        }
    }

    /// Whether a duplicate's `message` names the document key as the one it collided on. One that
    /// names no key the crate can read does not.
    fn names_document_key(&self, message: &str) -> bool {
        let columns = match self.engine {
            Engine::MariaDb | Engine::MySql => return violated_key(message).as_deref() == Some(storage::UID),
            Engine::Postgres => postgres_violated_columns(message),
            Engine::Sqlite => sqlite_violated_columns(message),
        };
        columns.is_some() && is_document_key(&columns)
    }

    /// `MariaDB::processException()`'s mappings, with MySQL's
    /// `INVALID_REGEX_ERRORS` and `INVALID_GEOMETRY_ERRORS` when `mysql`.
    fn mariadb_exception(&self, state: &str, code: Option<i64>, message: &str, mysql: bool) -> Option<(Kind, String)> {
        let (regex, geometry) = if mysql {
            (MYSQL_INVALID_REGEX_ERRORS, MYSQL_INVALID_GEOMETRY_ERRORS)
        } else {
            (MARIADB_INVALID_REGEX_ERRORS, MARIADB_INVALID_GEOMETRY_ERRORS)
        };
        let is = |s: &str, c: i64| state == s && code == Some(c);
        let found = |kind: Kind, text: &str| Some((kind, text.to_owned()));
        if is("22007", 1366) {
            found(Kind::Character, "Invalid character")
        } else if is("70100", 1969) {
            found(Kind::Timeout, "Query timed out")
        } else if is("42S01", 1050) {
            found(Kind::Duplicate, "Collection already exists")
        } else if is("42S21", 1060) {
            found(Kind::Duplicate, "Attribute already exists")
        } else if is("42000", 1061) {
            found(Kind::Duplicate, "Index already exists")
        } else if let Some((_, limit)) = SCHEMA_LIMIT_ERRORS.iter().find(|(c, _)| code == Some(*c)) {
            found(Kind::Limit, limit)
        } else if is("42000", 1071) {
            found(Kind::Index, "Index key length exceeds the maximum")
        } else if is("23000", 1062) {
            let key = violated_key(message);
            match key.as_deref() {
                Some(k) if k == storage::INDEX_1 => found(Kind::Duplicate, "Duplicate permissions for document"),
                Some(k) if k != storage::UID && k != "PRIMARY" => found(Kind::Unique, UNIQUE_MESSAGE),
                _ => found(Kind::Duplicate, "Document already exists"),
            }
        } else if is("22001", 1406) || is("01000", 1265) {
            found(Kind::Truncate, "Resize would result in data truncation")
        } else if is("22003", 1264) || is("22003", 1690) {
            found(Kind::Limit, "Value out of range")
        } else if is("HY000", 1690) {
            found(Kind::Limit, "Value is out of range")
        } else if code.is_some_and(|c| regex.contains(&c)) {
            found(Kind::Query, "Invalid regular expression")
        } else if code.is_some_and(|c| geometry.contains(&c)) {
            found(Kind::Query, "Invalid spatial value")
        } else if is("42000", 1049) {
            found(Kind::NotFound, "Database not found")
        } else if is("42S02", 1051) || is("42S02", 1146) {
            found(Kind::NotFound, "Collection not found")
        } else if is("42000", 1091) || is("42S22", 1054) || is("42000", 1072) {
            found(Kind::NotFound, "Attribute not found")
        } else if is("HY000", 1116) {
            found(Kind::Query, "Too many tables in a join")
        } else if is("HY000", 1191) {
            found(Kind::Query, "Searching requires a fulltext index on the searched attributes")
        } else if is("HY000", 3065) {
            found(Kind::Query, "A distinct() query can only be ordered by a selected attribute on this database")
        } else if is("40001", 1213) {
            found(Kind::Contention, "Deadlock detected")
        } else if is("HY000", 1205) {
            found(Kind::Contention, "Lock wait timeout exceeded")
        } else {
            None
        }
    }

    /// `processWriteException()`: the failure of a document write as this
    /// library's error: a driver error mapped by
    /// [`Sql::process_exception`], so that a lock conflict stays a retryable
    /// [`Kind::Contention`], an error of this library unchanged, and any
    /// other wrapped with its message and code.
    pub(crate) fn process_write_exception(&self, e: Error) -> Error {
        let e = self.process_exception(e);
        if e.is_a(Kind::Database) {
            return e;
        }
        let wrapped = Error::new(Kind::Database, e.message().to_owned());
        let wrapped = match e.state() {
            Some(state) => wrapped.with_string_code(state.as_bytes()),
            None => wrapped.with_code(e.code()),
        };
        wrapped.with_previous(e)
    }

    /// `MariaDB::executeUpsertBatch()`'s catch: the error
    /// `conflict_guard_expression()` raises means the unique value belongs to
    /// another document. Any other statement keeps that error.
    pub(crate) fn upsert_exception(&self, e: Error) -> Error {
        if matches!(self.engine, Engine::MariaDb | Engine::MySql)
            && e.kind() == Kind::Driver
            && e.state() == Some("21000")
            && e.driver_code() == Some(1242)
        {
            return Error::unique(UNIQUE_MESSAGE).with_string_code(b"21000").with_previous(e);
        }
        e
    }

    /// `processSelectException()`: Postgres also maps an unordered distinct
    /// select by its statement.
    pub(crate) fn process_select_exception(&self, e: Error, query: &str) -> Error {
        if self.engine == Engine::Postgres
            && e.kind() == Kind::Driver
            && e.state() == Some("42P10")
            && query.starts_with("SELECT DISTINCT ")
        {
            return Error::query("A distinct() query can only be ordered by a selected attribute on this database")
                .with_string_code(b"42P10")
                .with_previous(e);
        }
        self.process_exception(e)
    }

    /// `Postgres::isUndefinedAlias()`: whether a 42P01 names something
    /// other than a table of this namespace.
    fn is_undefined_alias(&self, message: &str) -> bool {
        let message = message.trim_end_matches([' ', '\t', '\n', '\r', '\0', '\x0b']);
        let first_line = message.split('\n').next().unwrap_or("");
        let Some(name) = first_group(QUOTED_IDENTIFIER, first_line.as_bytes()) else {
            return false;
        };
        let name = String::from_utf8_lossy(&name).into_owned();
        let separator = name.rfind('.');
        let relation = match separator {
            Some(i) => &name[i + 1..],
            None => name.as_str(),
        };
        if !relation.starts_with(&format!("{}_", self.namespace())) && !matches(HASHED_IDENTIFIER, relation.as_bytes())
        {
            return true;
        }
        separator.is_none() && message.contains('\n')
    }

    /// `isTransient()`: a lost connection, or a driver error mapped to a
    /// lock conflict.
    pub(crate) fn is_transient(&self, error: &Error) -> bool {
        crate::connection::is_lost(error)
            || (error.kind() == Kind::Driver && self.process_exception(error.clone()).kind() == Kind::Contention)
    }
}

#[cfg(all(test, feature = "sqlite"))]
mod tests {
    use super::*;

    async fn adapter(engine: Engine) -> Sql {
        Sql::new(
            engine,
            super::super::driver::Connection::connect(super::super::driver::Config::memory()).await.unwrap(),
        )
    }

    fn driver(state: &str, code: i64, message: &str) -> Error {
        Error::new(Kind::Driver, message).with_string_code(state.as_bytes()).with_driver_code(code)
    }

    fn mapped(sql: &Sql, error: Error) -> (Kind, String) {
        let error = sql.process_exception(error);
        (error.kind(), error.message().to_owned())
    }

    /// PHP 8.3.6 MariaDB.php:1622-1628, MySQL.php:120-131, Postgres.php:1949,
    /// SQLite.php:1721, Mongo.php:3890: a pattern the engine cannot compile
    /// is a query error, an invalid geometry too, and SQLite's integer
    /// overflow a limit.
    #[utopia_async::test]
    async fn engine_errors_of_8_3_4_map_to_the_library_errors() {
        let regex = (Kind::Query, "Invalid regular expression".to_owned());
        let spatial = (Kind::Query, "Invalid spatial value".to_owned());
        let mariadb = adapter(Engine::MariaDb).await;
        let mysql = adapter(Engine::MySql).await;
        assert_eq!(mapped(&mariadb, driver("42000", 1139, "Got error 'missing )' from regexp")), regex);
        assert_eq!(mapped(&mariadb, driver("22023", 3037, "Invalid GIS data")), spatial);
        assert_eq!(mapped(&mariadb, driver("HY000", 3692, "Mismatched parenthesis")).0, Kind::Driver);
        assert_eq!(mapped(&mysql, driver("HY000", 3692, "Mismatched parenthesis")), regex);
        assert_eq!(mapped(&mysql, driver("HY000", 3887, "invalid capture group name")), regex);
        assert_eq!(mapped(&mysql, driver("22S02", 3617, "Latitude 100 is out of range")), spatial);
        let postgres = adapter(Engine::Postgres).await;
        assert_eq!(
            mapped(&postgres, driver("22008", 7, "timestamp out of range")),
            (Kind::Limit, "Datetime field overflow".to_owned())
        );
        assert_eq!(
            mapped(&postgres, driver("2201B", 7, "invalid regular expression: parentheses () not balanced")),
            regex
        );
        let sqlite = adapter(Engine::Sqlite).await;
        assert_eq!(
            mapped(&sqlite, driver("HY000", 1, "SQLSTATE[HY000]: General error: 1 integer overflow")),
            (Kind::Limit, "Value out of range".to_owned())
        );
    }

    /// PHP: `EngineErrorMappingTest::testADuplicateNamesTheDocumentIdOnlyWhenTheEngineDoes`.
    #[utopia_async::test]
    async fn a_duplicate_names_the_document_id_only_when_the_engine_does() {
        let entry = |key: &str| driver("23000", 1062, &format!("Duplicate entry 'a' for key {key}"));
        let detail = |columns: &str| driver("23505", 7, &format!("DETAIL:  Key ({columns})=(a) already exists."));
        let constraint = |columns: &str| driver("23000", 19, &format!("19 UNIQUE constraint failed: {columns}"));
        let mut cases = Vec::new();
        for engine in [Engine::MariaDb, Engine::MySql] {
            cases.extend([
                (engine, entry("'orders._uid'"), Kind::Duplicate, true),
                (engine, entry("'_uid'"), Kind::Duplicate, true),
                (engine, entry("'orders.PRIMARY'"), Kind::Duplicate, false),
                (engine, entry("'orders_perms._index1'"), Kind::Duplicate, false),
                (engine, entry("'orders.slug'"), Kind::Unique, false),
                (
                    engine,
                    driver("23000", 1062, "Duplicate entry 'for key '_uid'' for key 'orders.slug'"),
                    Kind::Unique,
                    false,
                ),
                (engine, entry("?"), Kind::Duplicate, false),
            ]);
        }
        cases.extend([
            (Engine::Postgres, detail("_uid"), Kind::Duplicate, true),
            (Engine::Postgres, detail("_uid, _tenant"), Kind::Duplicate, true),
            (Engine::Postgres, detail("slug"), Kind::Unique, false),
            (Engine::Postgres, driver("23505", 7, "duplicate key"), Kind::Duplicate, false),
            (Engine::Sqlite, constraint("orders._uid"), Kind::Duplicate, true),
            (Engine::Sqlite, constraint("orders._uid, orders._tenant"), Kind::Duplicate, true),
            (Engine::Sqlite, constraint("orders.slug"), Kind::Unique, false),
            (Engine::Sqlite, driver("23000", 19, "19 constraint failed"), Kind::Duplicate, false),
        ]);
        for (engine, error, kind, identifier) in cases {
            let context = format!("{engine:?}: {}", error.message());
            let mapped = adapter(engine).await.process_exception(error);
            assert_eq!((mapped.kind(), mapped.is_marked(Mark::Identifier)), (kind, identifier), "{context}");
            assert_eq!(mapped.php_class().ends_with("\\Identifier"), identifier, "{context}");
        }
    }

    /// PHP 10.5.4 `MariaDB::executeUpsertBatch()`: a subquery of two rows is
    /// a unique error in an upsert only.
    #[utopia_async::test]
    async fn only_an_upsert_reads_a_subquery_of_two_rows_as_a_unique_error() {
        let rows = || driver("21000", 1242, "Subquery returns more than 1 row");
        for engine in [Engine::MariaDb, Engine::MySql] {
            let sql = adapter(engine).await;
            assert_eq!(mapped(&sql, rows()).0, Kind::Driver);
            assert_eq!(mapped(&sql, sql.upsert_exception(rows())), (Kind::Unique, UNIQUE_MESSAGE.to_owned()));
        }
    }

    /// PHP 10.5.2 `SQL::processWriteException()`: a deadlock stays a
    /// contention, an error of the library is not wrapped again, and
    /// anything else is wrapped.
    #[utopia_async::test]
    async fn a_failed_document_write_keeps_the_error_it_means() {
        for engine in [Engine::MariaDb, Engine::MySql] {
            let sql = adapter(engine).await;
            let deadlock = sql.process_write_exception(driver("40001", 1213, "Deadlock found"));
            assert_eq!((deadlock.kind(), deadlock.message()), (Kind::Contention, "Deadlock detected"));
            assert_eq!(deadlock.previous().map(Error::kind), Some(Kind::Driver));

            let library = sql.process_write_exception(Error::duplicate("Document already exists"));
            assert_eq!(library.kind(), Kind::Duplicate);
            assert!(library.previous().is_none(), "{library:?}");

            for other in [driver("HY000", 1, "unmapped"), Error::new(Kind::Runtime, "unmapped")] {
                let wrapped = sql.process_write_exception(other.clone());
                assert_eq!((wrapped.kind(), wrapped.message()), (Kind::Database, "unmapped"));
                assert_eq!(wrapped.previous(), Some(&other));
            }
        }
    }

    /// PHP 10.2.3 EngineErrorMappingTest::testTableDefinitionPastAnEngineLimitIsALimit
    /// (MariaDB.php:1606-1609, Postgres.php:2017-2019): a table definition
    /// past one of the engine's own limits is a limit.
    #[utopia_async::test]
    async fn table_definition_past_an_engine_limit_is_a_limit() {
        let errors = [
            (
                "42000",
                1118,
                "SQLSTATE[42000]: Syntax error or access violation: 1118 Row size too large. The maximum row size for the used table type, not counting BLOBs, is 8126. This includes storage overhead, check the manual. You have to change some columns to TEXT or BLOBs",
                "Row width limit reached",
            ),
            ("HY000", 1117, "SQLSTATE[HY000]: General error: 1117 Too many columns", "Column limit reached"),
            (
                "42000",
                1069,
                "SQLSTATE[42000]: Syntax error or access violation: 1069 Too many keys specified; max 64 keys allowed",
                "Index limit reached",
            ),
            (
                "42000",
                1070,
                "SQLSTATE[42000]: Syntax error or access violation: 1070 Too many key parts specified; max 16 parts allowed",
                "Index attribute limit reached",
            ),
            (
                "42000",
                1074,
                "SQLSTATE[42000]: Syntax error or access violation: 1074 Column length too big for column 'notes' (max = 16383); use BLOB or TEXT instead",
                "Attribute size limit reached",
            ),
        ];
        for engine in [Engine::MariaDb, Engine::MySql] {
            let sql = adapter(engine).await;
            for (state, code, message, expected) in errors {
                assert_eq!(mapped(&sql, driver(state, code, message)), (Kind::Limit, expected.to_owned()));
            }
        }
        let postgres = adapter(Engine::Postgres).await;
        assert_eq!(
            mapped(
                &postgres,
                driver("54011", 7, "SQLSTATE[54011]: Too many columns: 7 ERROR:  tables can have at most 1600 columns")
            ),
            (Kind::Limit, "Column limit reached".to_owned())
        );
        // testPostgresProgramLimitOtherThanAnIndexRowStaysRaw
        assert_eq!(
            mapped(
                &postgres,
                driver(
                    "54000",
                    7,
                    "SQLSTATE[54000]: Program limit exceeded: 7 ERROR:  row is too big: size 8168, maximum size 8160"
                )
            )
            .0,
            Kind::Driver
        );
    }
}
