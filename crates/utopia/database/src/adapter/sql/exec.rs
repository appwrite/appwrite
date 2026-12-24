//! Running statements: comments, transforms, bindings, timeouts, the
//! profiler.
//!
//! Every statement an adapter runs goes through [`Sql::prepare_statement`]
//! (the metadata comments, then the transforms of its event) and
//! [`Sql::execute`] (the engine's timeout for the event, the profiler).
//! A builder's statement is prepared and bound by [`Sql::execute_result`]
//! as PHP's `executeResult()` binds it; [`Sql::run_select`] runs a select
//! and reads its rows.
//!
//! PHP: `SQL::prepareStatement()`, `comments()`, `commentText()`,
//! `transformQuery()`, `executeResult()`, `execute()` (and
//! `Postgres::execute()`, `MariaDB::execute()`, `SQLite::execute()`),
//! `executeAndProfile()`, `describeStatement()`, `executeStatement()`
//! (and `MariaDB`'s), `executeSelect()`, `runSelect()`, `getPdoType()`,
//! `bind()`, `formatFloat()`, `setTimeout()`, `clearTimeout()`.
//!
//! The rows a statement returns are read as PHP's adapters read them
//! (`PDO::ATTR_STRINGIFY_FETCHES`): the drivers return typed values, which
//! [`Prepared`]'s readers hand over as strings (integers in decimal, floats
//! in the digits that read back as the double, booleans as `"1"` or `"0"`),
//! so the documents and results the adapters build from them are PHP's.

use std::collections::HashMap;
use std::time::Instant;

use php_std::json::Flags;
use utopia_query::builder::Statement;

use super::driver::{self, Param, Rows};
use super::{Engine, Sql};
use crate::adapter::Adapter;
use crate::capability::Capability;
use crate::error::{Error, Kind, Result};
use crate::event::Event;
use crate::hook::SqlBuilder;
use crate::value::{Array, ArrayKey, Str, Value};

/// `formatFloat()`: a decimal that reads back as exactly this double, in as
/// few digits as PHP writes it when they suffice, else 16 or 17 significant
/// digits (`%H` ignores the locale) (8.3.4).
pub(crate) fn format_float(value: f64) -> String {
    let formatted = php_std::number::to_string(value);
    if php_std::format::str_to_float(formatted.as_bytes()) == value {
        return formatted;
    }
    let digits = |precision: &[u8]| {
        php_std::format::sprintf(precision, &[php_std::format::Arg::Float(value)])
            .map(|out| String::from_utf8_lossy(&out).into_owned())
            .unwrap_or_default()
    };
    let formatted = digits(b"%.16H");
    if php_std::format::str_to_float(formatted.as_bytes()) == value { formatted } else { digits(b"%.17H") }
}

/// The connection an adapter runs on.
pub type Connection = utopia_async::sync::Mutex<driver::Connection>;

/// The setting MariaDB's and MySQL's session timeout is configured under
/// (`MariaDB::TIMEOUT_SETTING`).
const TIMEOUT_SETTING: &str = "timeout";

/// The type a value is bound as: the value is converted to it (a `null`
/// stays `null`).
///
/// PHP: the `PDO::PARAM_*` type the adapters bind each value with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ParamType {
    /// `NULL`.
    Null,
    /// An integer (`zval_get_long`).
    Int,
    /// A string: the value's PHP string (the default).
    #[default]
    Str,
    /// A boolean.
    Bool,
}

/// A value as a fetched value reads: integers, floats and booleans as PHP's
/// adapters read them, as strings.
pub(crate) fn fetched(value: &Value) -> Value {
    match value {
        Value::Int(i) => Value::Str(Str::from(i.to_string())),
        Value::Float(f) => Value::Str(Str::from(php_std::number::to_string(*f))),
        Value::Bool(b) => Value::Str(Str::from(if *b { "1" } else { "0" })),
        other => other.clone(),
    }
}

/// A statement prepared for the adapter's connection: its SQL, its bound
/// values, what the profiler and the timeouts need to know about it, and,
/// once it ran, its rows.
///
/// PHP: the `PDOStatement` `prepareStatement()` returns, and the
/// adapter's `$statementEvents`, `$statementBindings` and
/// `$statementCollections` entries for it.
#[derive(Debug)]
pub struct Prepared {
    /// The SQL, its metadata comments and transforms applied.
    pub sql: String,
    /// The values bound, in the order first bound ([`Prepared::bind_value`]).
    pub params: Vec<(Param, Value)>,
    /// Where each parameter is in `params`.
    slots: HashMap<Param, usize>,
    /// What it returned, once it ran.
    pub rows: Rows,
    /// The event it runs for.
    pub event: Option<Event>,
    /// The values bound, for the profiler.
    pub bindings: Array,
    /// The collection it reads or writes, for the profiler.
    pub collection: String,
    /// The statement the profiler records in place of this one's, as
    /// built (before comments and transforms): the statement it replaces
    /// and that statement's. See [`Sql::run_select_as`].
    pub profiled_as: Option<(String, String)>,
}

impl Prepared {
    /// A statement of `sql`, nothing bound.
    pub fn new(sql: String) -> Prepared {
        Prepared {
            sql,
            params: Vec::new(),
            slots: HashMap::new(),
            rows: Rows::default(),
            event: None,
            bindings: Array::new(),
            collection: String::new(),
            profiled_as: None,
        }
    }

    /// Binds `value` to a 1-based position or a `:name`, as `ty`; binding
    /// the same parameter again replaces its value.
    pub fn bind_value(&mut self, param: impl Into<Param>, value: Value, ty: ParamType) -> Result<()> {
        let param = param.into();
        if param == Param::Position(0) {
            return Err(Error::new(
                Kind::ValueError,
                "PDOStatement::bindValue(): Argument #1 ($param) must be greater than or equal to 1",
            ));
        }
        let value = match (ty, value) {
            (_, Value::Null) | (ParamType::Null, _) => Value::Null,
            (ParamType::Int, value) => Value::Int(crate::value::to_long(&value)),
            (ParamType::Bool, value) => Value::Bool(value.truthy()),
            (ParamType::Str, value @ Value::Str(_)) => value,
            (ParamType::Str, value) => Value::Str(value.to_php_string().map_err(Error::from)?),
        };
        match self.slots.get(&param) {
            Some(&slot) => self.params[slot].1 = value,
            None => {
                self.slots.insert(param.clone(), self.params.len());
                self.params.push((param, value));
            }
        }
        Ok(())
    }

    /// The SQL as prepared.
    pub fn query(&self) -> &str {
        &self.sql
    }

    /// The rows it changed (or returned).
    pub fn row_count(&self) -> i64 {
        i64::try_from(self.rows.affected).unwrap_or(i64::MAX)
    }

    fn name(column: &str) -> ArrayKey {
        ArrayKey::normalize(Str::from(column))
    }

    /// A value as it is read: as [`fetched`] reads it, unless the rows keep
    /// their types.
    fn read(&self, value: &Value) -> Value {
        if self.rows.native { value.clone() } else { fetched(value) }
    }

    fn assoc(&self, row: &[Value]) -> Array {
        let mut a = Array::with_capacity(row.len());
        for (name, value) in self.rows.columns.iter().zip(row) {
            a.set(Self::name(name), self.read(value));
        }
        a
    }

    /// Every row as column name => value (a later column of the same name
    /// overwriting an earlier one).
    pub fn all(&self) -> Vec<Array> {
        self.rows.rows.iter().map(|row| self.assoc(row)).collect()
    }

    /// [`Prepared::all`], yielding between rows inside [`crate::cooperative::cooperative`].
    pub(crate) async fn all_paced(&self) -> Vec<Array> {
        let mut pace = crate::cooperative::Pace::new();
        let mut rows = Vec::with_capacity(self.rows.rows.len());
        for row in &self.rows.rows {
            rows.push(self.assoc(row));
            pace.step().await;
        }
        rows
    }

    /// The first row as column name => value.
    pub fn first(&self) -> Option<Array> {
        self.rows.rows.first().map(|row| self.assoc(row))
    }

    /// Every row as a list of values.
    pub fn lists(&self) -> Vec<Array> {
        self.rows.rows.iter().map(|row| Array::from_list(row.iter().map(|v| self.read(v)).collect())).collect()
    }

    /// The value of column `column` (0-based) of every row.
    pub fn column(&self, column: usize) -> Result<Vec<Value>> {
        self.rows.rows.iter().map(|row| row.get(column).map(|v| self.read(v)).ok_or_else(invalid_column)).collect()
    }

    /// The value of column `column` (0-based) of the first row, `None`
    /// without rows.
    pub fn scalar(&self, column: usize) -> Result<Option<Value>> {
        match self.rows.rows.first() {
            Some(row) => row.get(column).map(|v| Some(self.read(v))).ok_or_else(invalid_column),
            None => Ok(None),
        }
    }

    /// Every row as first column => second column (a later key overwriting
    /// an earlier one); fails unless the rows have two columns.
    pub fn pairs(&self) -> Result<Array> {
        let mut out = Array::new();
        for row in &self.rows.rows {
            let [key, value] = row.as_slice() else {
                return Err(driver::error(
                    "HY000",
                    None,
                    "PDO::FETCH_KEY_PAIR fetch mode requires the result set to contain exactly 2 columns",
                ));
            };
            let key = match fetched(key) {
                Value::Str(s) => ArrayKey::normalize(s),
                _ => ArrayKey::Str(Str::from("")),
            };
            out.set(key, self.read(value));
        }
        Ok(out)
    }
}

fn invalid_column() -> Error {
    Error::new(Kind::ValueError, "Invalid column index")
}

/// `commentText()`: a metadata key or value as a comment shows it.
fn comment_text(value: &Value) -> String {
    let text: Vec<u8> = match value {
        Value::Null => Vec::new(),
        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Str(_) => {
            value.to_php_string().map(|s| s.as_bytes().to_vec()).unwrap_or_default()
        }
        _ => {
            let flags = Flags::UNESCAPED_SLASHES
                | Flags::UNESCAPED_UNICODE
                | Flags::INVALID_UTF8_SUBSTITUTE
                | Flags::PARTIAL_OUTPUT_ON_ERROR;
            match php_std::json::encode(value, flags, php_std::json::DEFAULT_DEPTH) {
                Ok(json) if !json.is_empty() => json.into_bytes(),
                _ => value.type_name().as_bytes().to_vec(),
            }
        }
    };
    let text = if text.iter().any(|b| !(0x20..=0x7e).contains(b)) {
        let scrubbed = php_std::mb::mb_scrub(&text).into_owned();
        match php_std::pcre::preg_replace(
            &php_std::pcre::StrOrArray::Str(br"/[\p{Cc}\p{Zl}\p{Zp}]/u"),
            &php_std::pcre::StrOrArray::Str(b" "),
            &php_std::pcre::StrOrArray::Str(&scrubbed),
            -1,
        ) {
            Ok(preg) => match preg.value.result {
                php_std::pcre::Value::Str(s) => s,
                _ => Vec::new(),
            },
            Err(_) => Vec::new(),
        }
    } else {
        text
    };
    let text = String::from_utf8_lossy(&text).into_owned();
    text.replace("/*", "/ *").replace("*/", "* /")
}

impl Sql {
    /// `comments()`: one `/* key: value */` line per metadata entry, cached
    /// while every value is scalar or null.
    fn comments(&self) -> String {
        let metadata = self.metadata();
        if let Some((cached, comments)) = &self.engine_state().comments
            && *cached == metadata
        {
            return comments.clone();
        }
        let mut comments = String::new();
        let mut scalar = true;
        for (key, value) in &metadata {
            comments.push_str("/* ");
            comments.push_str(&comment_text(&Value::Str(key.as_str().into())));
            comments.push_str(": ");
            comments.push_str(&comment_text(value));
            comments.push_str(" */\n");
            scalar = scalar
                && matches!(value, Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Str(_));
        }
        if scalar {
            self.engine_state().comments = Some((metadata, comments.clone()));
        }
        comments
    }

    /// `prepareStatement()`: the SQL with the metadata comments ahead of
    /// it and, for an event, through the transforms, ready to bind. A
    /// read-only adapter refuses it unless a read event labels it.
    pub(crate) async fn prepare_statement(&self, sql: &str, event: Option<Event>) -> Result<Prepared> {
        // The transforms first: one may refuse the statement itself.
        let prepared = self.prepare_unchecked(sql, event).await?;
        if !event.is_some_and(Event::reads) {
            self.require_writable(event)?;
        }
        Ok(prepared)
    }

    /// [`Sql::prepare_statement`] for a statement of this adapter's own, no
    /// event labels, that only reads (a ping, an introspection `PRAGMA`) or
    /// controls a transaction: a read-only adapter runs it too. Never for
    /// SQL a caller wrote.
    pub(crate) async fn prepare_read(&self, sql: &str) -> Result<Prepared> {
        self.prepare_unchecked(sql, None).await
    }

    /// Fails when the adapter is read-only ([`Adapter::set_read_only`]),
    /// after reporting the refusal of a statement of `event`.
    pub(crate) fn require_writable(&self, event: Option<Event>) -> Result<()> {
        let refused = self.state().lock().read_only.clone();
        if let Some(refused) = refused {
            refused(event);
            return Err(Error::new(Kind::Database, "The database is read-only: only reads may run"));
        }
        Ok(())
    }

    async fn prepare_unchecked(&self, sql: &str, event: Option<Event>) -> Result<Prepared> {
        let mut sql = self.comments() + sql;
        if let Some(event) = event {
            sql = self.state().transform(event, sql)?;
        }
        if sql.is_empty() {
            return Err(Error::new(Kind::ValueError, "PDO::prepare(): Argument #1 ($query) must not be empty"));
        }
        let mut prepared = Prepared::new(sql);
        prepared.event = event;
        Ok(prepared)
    }

    /// Runs a statement of the caller's as written (no comments, transforms,
    /// timeouts or profiling) and returns its rows as the adapter reads
    /// them.
    /// A read-only adapter refuses it: nothing says it only reads.
    pub async fn select(&self, sql: &str) -> Result<Vec<Array>> {
        self.require_writable(None)?;
        let mut prepared = Prepared::new(sql.to_owned());
        self.run(&mut prepared).await?;
        Ok(prepared.all())
    }

    /// Runs a prepared statement on the connection, keeping its rows,
    /// without the timeouts and the profiler.
    pub(crate) async fn run(&self, prepared: &mut Prepared) -> Result<bool> {
        let mut connection = self.connection.lock().await;
        prepared.rows = connection.query(&prepared.sql, &prepared.params).await?;
        // SQLite exposes the generated ID on the connection. Read it under
        // the statement lock, before another insert can change it.
        if self.engine == Engine::Sqlite
            && matches!(prepared.event, Some(Event::DocumentsCreate))
            && crate::database::readback::reports_inserted()
            && prepared.rows.affected == 1
            && let Ok(Value::Int(id)) = connection.last_insert_id().await
        {
            prepared.rows.last_insert_id = id.try_into().unwrap_or_default();
        }
        Ok(true)
    }

    /// `getPdoType()`: the parameter type a value binds as.
    pub(crate) fn pdo_type(&self, value: &Value) -> Result<ParamType> {
        Ok(match value {
            Value::Str(_) | Value::Float(_) => ParamType::Str,
            Value::Bool(_) if self.engine == Engine::Postgres => ParamType::Bool,
            Value::Int(_) | Value::Bool(_) => ParamType::Int,
            Value::Null => ParamType::Null,
            other => return Err(Error::database(format!("Unknown PDO Type for {}", php_type(other)))),
        })
    }

    /// `bind()`: a value with the parameter type it binds as, a double as
    /// its exact decimal ([`format_float`]): PDO would write it at the
    /// `precision` ini (8.3.4).
    pub(crate) fn bindable(&self, value: Value) -> Result<(Value, ParamType)> {
        match value {
            Value::Float(f) => Ok((Value::Str(format_float(f).into()), ParamType::Str)),
            other => {
                let ty = self.pdo_type(&other)?;
                Ok((other, ty))
            }
        }
    }

    /// `executeResult()`: a builder's statement prepared, with its
    /// positional bindings bound by [`Sql::bindable`] (booleans as integers
    /// on engines storing them so).
    pub(crate) async fn execute_result(
        &self,
        result: &Statement,
        event: Option<Event>,
        collection: &str,
    ) -> Result<Prepared> {
        let mut prepared = self.prepare_statement(&result.query, event).await?;
        let bindings: Vec<Value> = result.bindings.iter().map(crate::value::from_query).collect();
        if self.profiling() {
            prepared.bindings = bindings.iter().cloned().collect();
            prepared.collection = collection.to_owned();
        }
        let integer_booleans = self.supports(Capability::IntegerBooleans);
        for (i, value) in bindings.into_iter().enumerate() {
            let value = match value {
                Value::Bool(b) if integer_booleans => Value::Int(i64::from(b)),
                other => other,
            };
            let (value, ty) = match self.bindable(value) {
                Ok(bound) => bound,
                Err(e) => {
                    // pdo_sqlite prepares natively: a statement that does not compile fails first.
                    self.connection.lock().await.compile(&prepared.sql)?;
                    return Err(e);
                }
            };
            prepared.bind_value(i + 1, value, ty)?;
        }
        Ok(prepared)
    }

    /// Whether a profiler is recording.
    fn profiling(&self) -> bool {
        self.profiler().is_some_and(|p| p.is_enabled())
    }

    /// `describeStatement()`: keeps the values bound and the collection for
    /// the profiler, while one is recording.
    pub(crate) fn describe_statement(&self, prepared: &mut Prepared, bindings: Array, collection: &str) {
        if self.profiling() {
            prepared.bindings = bindings;
            prepared.collection = collection.to_owned();
        }
    }

    /// `execute()`: runs a prepared statement under the timeout of its
    /// event, as each engine applies it, and hands it to the profiler.
    /// Fails with the driver's error (a [`crate::Kind::Driver`]), which the
    /// caller maps with [`Sql::process_exception`].
    pub(crate) async fn execute(&self, prepared: &mut Prepared) -> Result<bool> {
        match self.engine {
            Engine::Sqlite => self.execute_and_profile(prepared).await,
            Engine::Postgres => self.execute_postgres(prepared).await,
            Engine::MariaDb | Engine::MySql => self.execute_mariadb(prepared).await,
        }
    }

    /// `executeAndProfile()`.
    pub(crate) async fn execute_and_profile(&self, prepared: &mut Prepared) -> Result<bool> {
        let profiler = self.profiler().filter(|p| p.is_enabled());
        let start = Instant::now();
        let result = self.run(prepared).await;
        if let Some(profiler) = profiler {
            let result = result?;
            let sql = match &prepared.profiled_as {
                Some((built, profiled)) => prepared.sql.replacen(built.as_str(), profiled, 1),
                None => prepared.sql.clone(),
            };
            profiler.log(
                &sql,
                prepared.bindings.clone(),
                start.elapsed().as_secs_f64() * 1000.0,
                &prepared.collection,
                prepared.event.map_or("", Event::as_str),
            );
            return Ok(result);
        }
        result
    }

    /// The timeout of a statement's event (`getTimeout($event)`).
    fn statement_timeout(&self, event: Option<Event>) -> i64 {
        self.timeouts.get(event.unwrap_or(Event::All))
    }

    /// `Postgres::execute()`: `SET LOCAL` in a transaction, else
    /// `SET statement_timeout` around the statement.
    async fn execute_postgres(&self, prepared: &mut Prepared) -> Result<bool> {
        let timeout = self.statement_timeout(prepared.event);
        if self.in_transaction() {
            self.apply_local_timeout(timeout).await?;
            return self.execute_and_profile(prepared).await;
        }
        self.engine_state().local_timeout = Some(0);
        if timeout == 0 {
            return self.execute_and_profile(prepared).await;
        }
        self.connection.lock().await.batch(&format!("SET statement_timeout = '{timeout}ms'")).await?;
        let result = self.execute_and_profile(prepared).await;
        let reset = self.connection.lock().await.batch("RESET statement_timeout").await;
        match (result, reset) {
            (Ok(r), Ok(_)) => Ok(r),
            (Ok(_), Err(e)) => Err(e),
            (Err(e), _) => Err(e),
        }
    }

    /// `Postgres::applyLocalTimeout()`.
    async fn apply_local_timeout(&self, milliseconds: i64) -> Result<()> {
        if self.engine_state().local_timeout == Some(milliseconds) {
            return Ok(());
        }
        let statement = if milliseconds == 0 {
            "SET LOCAL statement_timeout = DEFAULT".to_owned()
        } else {
            format!("SET LOCAL statement_timeout = '{milliseconds}ms'")
        };
        self.connection.lock().await.batch(&statement).await?;
        self.engine_state().local_timeout = Some(milliseconds);
        Ok(())
    }

    /// `MariaDB::execute()`: the event's session timeout around the
    /// statement, the baseline restored after.
    async fn execute_mariadb(&self, prepared: &mut Prepared) -> Result<bool> {
        let baseline = self.timeouts.get(Event::All);
        let timeout = match prepared.event {
            None => baseline,
            Some(event) => self.timeouts.get(event),
        };
        self.apply_timeout(timeout).await?;
        let result = self.execute_and_profile(prepared).await;
        if timeout != baseline {
            let restored = self.apply_timeout(baseline).await;
            if let (Ok(_), Err(e)) = (&result, restored) {
                return Err(e);
            }
        }
        result
    }

    /// `MariaDB::applyTimeout()`: the session timeout, configured on the
    /// connection so a reconnect replays it.
    pub(crate) async fn apply_timeout(&self, milliseconds: i64) -> Result<()> {
        let applied = self.engine_state().applied_timeout;
        if (milliseconds == 0 && applied == 0) || milliseconds == applied {
            return Ok(());
        }
        let statement = match self.engine {
            Engine::MySql => format!("SET SESSION MAX_EXECUTION_TIME = {milliseconds}"),
            _ => {
                let seconds =
                    php_std::format::sprintf(b"%.6F", &[php_std::format::Arg::Float(milliseconds as f64 / 1000.0)])
                        .map(|s| String::from_utf8_lossy(&s).into_owned())
                        .unwrap_or_default();
                format!("SET max_statement_time = {seconds}")
            }
        };
        self.connection.lock().await.configure(TIMEOUT_SETTING, &statement).await?;
        self.engine_state().applied_timeout = milliseconds;
        Ok(())
    }

    /// `executeStatement()`: prepares and runs SQL for an event, every
    /// statement of it (a later statement's failure fails the call).
    pub(crate) async fn execute_statement(&self, sql: &str, event: Event) -> Result<bool> {
        let mut prepared = self.prepare_statement(sql, Some(event)).await?;
        self.execute(&mut prepared).await
    }

    /// `executeSelect()`: builds the select, mapping the builder's
    /// validation errors to query errors, and runs it.
    pub(crate) async fn execute_select(
        &self,
        builder: &mut SqlBuilder,
        event: Event,
        collection: &str,
    ) -> Result<Vec<Array>> {
        let result = builder.build().map_err(crate::query::query_error)?;
        self.run_select(&result, event, collection).await
    }

    /// `runSelect()`: the rows a select reads (`FETCH_ASSOC`), its driver
    /// errors mapped by `processSelectException()`.
    pub(crate) async fn run_select(&self, result: &Statement, event: Event, collection: &str) -> Result<Vec<Array>> {
        let run = async {
            let mut prepared = self.execute_result(result, Some(event), collection).await?;
            self.execute(&mut prepared).await?;
            Ok::<_, Error>(prepared.all_paced().await)
        };
        run.await.map_err(|e| self.process_select_exception(e, &result.query))
    }

    /// [`Sql::run_select`] for `statement`, a statement Rust runs in place of
    /// `profiled`, the one PHP runs for the same read (a plan hint, a
    /// deferred page): the same rows, so the profiler records `profiled`
    /// and its values, as PHP's would.
    pub(crate) async fn run_select_as(
        &self,
        statement: &Statement,
        profiled: &Statement,
        event: Event,
        collection: &str,
    ) -> Result<Vec<Array>> {
        let run = async {
            let mut prepared = self.execute_result(statement, Some(event), collection).await?;
            if self.profiling() {
                prepared.profiled_as = Some((statement.query.clone(), profiled.query.clone()));
                prepared.bindings = profiled.bindings.iter().map(crate::value::from_query).collect();
            }
            self.execute(&mut prepared).await?;
            Ok::<_, Error>(prepared.all_paced().await)
        };
        run.await.map_err(|e| self.process_select_exception(e, &statement.query))
    }

    /// `setTimeout()`: fails for a timeout that is not positive. MariaDB
    /// and MySQL apply a global timeout to the session before the next
    /// statement runs.
    pub(crate) fn set_timeout(&self, milliseconds: i64, event: Event) -> Result<()> {
        if milliseconds <= 0 {
            return Err(Error::database("Timeout must be greater than 0"));
        }
        self.timeouts.set(milliseconds, event);
        Ok(())
    }

    /// `clearTimeout()`.
    pub(crate) fn clear_timeout(&self, event: Event) {
        self.timeouts.clear(event);
    }
}

/// `gettype()`.
fn php_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "NULL",
        Value::Bool(_) => "boolean",
        Value::Int(_) => "integer",
        Value::Float(_) => "double",
        Value::Str(_) => "string",
        Value::Array(_) => "array",
        _ => "object",
    }
}

#[cfg(test)]
mod tests {
    use super::{Param, ParamType, Prepared, format_float};
    use crate::value::Value;

    /// A scan of the values bound so far takes minutes at this size, a lookup well under a second.
    #[test]
    fn many_values_bind_in_one_pass() {
        let started = std::time::Instant::now();
        let mut prepared = Prepared::new(String::new());
        for n in 1..=200_000 {
            prepared.bind_value(n, Value::Int(1), ParamType::Int).unwrap();
        }
        assert_eq!(prepared.params.len(), 200_000);
        assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
    }

    #[test]
    fn binding_a_parameter_again_replaces_its_value_in_place() {
        let mut prepared = Prepared::new("SELECT ?, :a, ?".to_owned());
        prepared.bind_value(1, Value::Int(1), ParamType::Int).unwrap();
        prepared.bind_value(":a", Value::from("a"), ParamType::Str).unwrap();
        prepared.bind_value(2, Value::Int(2), ParamType::Int).unwrap();
        prepared.bind_value(1, Value::Int(10), ParamType::Int).unwrap();
        prepared.bind_value(":a", Value::Int(5), ParamType::Str).unwrap();
        assert_eq!(
            prepared.params,
            vec![
                (Param::Position(1), Value::Int(10)),
                (Param::from(":a"), Value::from("5")),
                (Param::Position(2), Value::Int(2)),
            ]
        );
    }

    /// PHP 8.3.6 Adapter/SQL.php:212-222 (`formatFloat()`) and
    /// FloatBindingTest::floats(): the digits PHP writes when they read back
    /// as the double, else 16 or 17 significant ones.
    #[test]
    fn a_double_binds_as_a_decimal_that_round_trips() {
        for (value, bound) in [
            (0.1 + 0.2, "0.30000000000000004"),
            (std::f64::consts::PI, "3.141592653589793"),
            (123456789.12345679, "123456789.12345679"),
            (5e-324, "5.0E-324"),
            (1e-300, "1.0E-300"),
            (-2.5e-20, "-2.5E-20"),
            (1.7976931348623157e308, "1.7976931348623157E+308"),
            (0.1, "0.1"),
        ] {
            assert_eq!(format_float(value), bound);
        }
    }
}
