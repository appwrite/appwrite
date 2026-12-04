//! SQLite over `rusqlite`.
//!
//! A statement is prepared (its first statement: text after it is
//! ignored) and its values bound natively: `null`, integers (booleans as
//! `0`/`1`), doubles and text; without values, its placeholders are `NULL`. Fetched values keep SQLite's storage class:
//! integers, reals, text and blobs (as bytes), `NULL`.
//!
//! Errors carry SQLite's primary result code and the SQLSTATE it stands
//! for (`23000` for a constraint, `HY000` for most others).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use rusqlite::fallible_iterator::FallibleIterator;
use rusqlite::functions::FunctionFlags;
use rusqlite::types::{ToSqlOutput, ValueRef};
use rusqlite::{Batch, Connection, OpenFlags, ffi};

use super::{Config, Rows, connect_error, error};
use crate::error::{Error, Result};
use crate::value::{Str, Value};

/// `SQLite::REGEXP_MAX_PATTERN_LENGTH`: longer patterns never match.
const REGEXP_MAX_PATTERN_LENGTH: usize = 512;

/// The SQLSTATE of a primary result code.
fn sqlstate(code: i32) -> &'static str {
    match code {
        ffi::SQLITE_NOTFOUND => "42S02",
        ffi::SQLITE_INTERRUPT => "01002",
        ffi::SQLITE_NOLFS => "HYC00",
        ffi::SQLITE_TOOBIG => "22001",
        ffi::SQLITE_CONSTRAINT => "23000",
        _ => "HY000",
    }
}

/// An error SQLite reported, by its primary result code.
fn failure(code: i32, message: &str) -> Error {
    let code = code & 0xff;
    error(sqlstate(code), Some(i64::from(code)), message)
}

/// A `rusqlite` error.
fn from_rusqlite(e: rusqlite::Error) -> Error {
    match e {
        rusqlite::Error::SqliteFailure(f, message) => {
            let message = message.unwrap_or_else(|| f.to_string());
            failure(f.extended_code, &message)
        }
        rusqlite::Error::SqlInputError { error: f, msg, .. } => failure(f.extended_code, &msg),
        rusqlite::Error::InvalidParameterCount(..) | rusqlite::Error::InvalidParameterName(_) => {
            failure(ffi::SQLITE_RANGE, "column index out of range")
        }
        other => failure(ffi::SQLITE_ERROR, &other.to_string()),
    }
}

/// One database connection.
pub(crate) struct Conn {
    conn: Connection,
    /// Set by the `REGEXP` function when a pattern does not compile, which
    /// fails the statement as an invalid query.
    invalid_regex: Arc<AtomicBool>,
    /// [`Config::stringify`].
    stringify: bool,
}

impl Conn {
    /// Opens (or creates) the configured file (`:memory:` for an in-memory
    /// database, `file:` for a URI), with the timeout as the busy timeout.
    pub(crate) fn open(config: &Config) -> Result<Conn> {
        let path = config.database.as_deref().unwrap_or(":memory:");
        let mut flags =
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        if path.starts_with("file:") {
            flags |= OpenFlags::SQLITE_OPEN_URI;
        }
        let conn = Connection::open_with_flags(path, flags).map_err(|e| {
            let (code, message) = match e {
                // The code's own description (rusqlite appends the path).
                rusqlite::Error::SqliteFailure(f, _) => {
                    let text = f.to_string();
                    let description = text.split_once(": ").map_or(text.as_str(), |(_, d)| d).to_owned();
                    (f.extended_code & 0xff, description)
                }
                other => (ffi::SQLITE_ERROR, other.to_string()),
            };
            connect_error(sqlstate(code), i64::from(code), &message)
        })?;
        conn.busy_timeout(config.timeout).map_err(from_rusqlite)?;
        Ok(Conn { conn, invalid_regex: Arc::new(AtomicBool::new(false)), stringify: config.stringify })
    }

    /// A statement's failure: the `REGEXP` function's refusal of a pattern,
    /// or SQLite's error.
    fn failed(&self, e: rusqlite::Error) -> Error {
        if self.invalid_regex.swap(false, Ordering::Relaxed) {
            return Error::query("Invalid regular expression");
        }
        from_rusqlite(e)
    }

    /// Whether SQLite is outside autocommit mode.
    pub(crate) fn in_transaction(&self) -> bool {
        !self.conn.is_autocommit()
    }

    /// The first statement of `sql` with its values: its rows, or the rows
    /// it changed.
    pub(crate) fn query(&self, sql: &str, values: Vec<Value>) -> Result<Rows> {
        let mut batch = Batch::new(&self.conn, sql);
        let Some(mut stmt) = batch.next().map_err(from_rusqlite)? else {
            return Ok(Rows::default());
        };
        if !values.is_empty() && values.len() != stmt.parameter_count() {
            return Err(failure(ffi::SQLITE_RANGE, "column index out of range"));
        }
        for (i, value) in values.iter().enumerate() {
            let bound = match value {
                Value::Null => stmt.raw_bind_parameter(i + 1, rusqlite::types::Null),
                Value::Bool(b) => stmt.raw_bind_parameter(i + 1, i64::from(*b)),
                Value::Int(n) => stmt.raw_bind_parameter(i + 1, *n),
                Value::Float(f) => stmt.raw_bind_parameter(i + 1, *f),
                Value::Str(s) => stmt.raw_bind_parameter(i + 1, ToSqlOutput::Borrowed(ValueRef::Text(s.as_bytes()))),
                other => stmt.raw_bind_parameter(i + 1, crate::value::to_text(other)),
            };
            bound.map_err(from_rusqlite)?;
        }
        let columns: Vec<String> = stmt.column_names().map(str::to_owned).collect();
        let mut out = Vec::new();
        {
            let mut rows = stmt.raw_query();
            while let Some(row) = rows.next().map_err(|e| self.failed(e))? {
                let mut values = Vec::with_capacity(columns.len());
                for i in 0..columns.len() {
                    values.push(fetch(row.get_ref(i).map_err(from_rusqlite)?));
                }
                out.push(values);
            }
        }
        let affected = if columns.is_empty() { self.conn.changes() } else { out.len() as u64 };
        Ok(Rows { columns, rows: out, affected, last_insert_id: 0, native: !self.stringify })
    }

    /// Compiles the first statement of `sql` without running it.
    pub(crate) fn compile(&self, sql: &str) -> Result<()> {
        Batch::new(&self.conn, sql).next().map(|_| ()).map_err(from_rusqlite)
    }

    /// Every statement of `sql`: the rows the last one changed.
    pub(crate) fn batch(&self, sql: &str) -> Result<u64> {
        let mut batch = Batch::new(&self.conn, sql);
        while let Some(mut stmt) = batch.next().map_err(from_rusqlite)? {
            let mut rows = stmt.raw_query();
            while rows.next().map_err(|e| self.failed(e))?.is_some() {}
        }
        Ok(self.conn.changes())
    }

    /// The last inserted row id.
    pub(crate) fn last_insert_id(&self) -> i64 {
        self.conn.last_insert_rowid()
    }

    /// `SQLite::registerUserFunctions()`: the `REGEXP` function, matching
    /// with PHP's `preg_match` (a `null` operand, a pattern longer than 512
    /// bytes, or one that fails to run, never matches). A pattern that does
    /// not compile fails the statement as an invalid query. Returns whether
    /// it was registered.
    pub(crate) fn register_regexp(&self) -> bool {
        let invalid = self.invalid_regex.clone();
        let regexp = move |ctx: &rusqlite::functions::Context<'_>| -> rusqlite::Result<i64> {
            let (Some(pattern), Some(value)) = (udf_string(ctx.get_raw(0)), udf_string(ctx.get_raw(1))) else {
                return Ok(0);
            };
            if pattern.len() > REGEXP_MAX_PATTERN_LENGTH {
                return Ok(0);
            }
            let mut delimited = Vec::with_capacity(pattern.len() + 3);
            delimited.push(0x01);
            delimited.extend_from_slice(&pattern);
            delimited.extend_from_slice(b"\x01u");
            match crate::adapter::regex_matched(php_std::pcre::preg_match_bare(&delimited, &value)) {
                Ok(matched) => Ok(i64::from(matched)),
                Err(error) => {
                    invalid.store(true, Ordering::Relaxed);
                    Err(rusqlite::Error::UserFunctionError(error.message().into()))
                }
            }
        };
        self.conn.create_scalar_function("REGEXP", 2, FunctionFlags::SQLITE_UTF8, regexp).is_ok()
    }
}

/// A UDF argument as a PHP closure's `?string` parameter receives it.
fn udf_string(value: ValueRef<'_>) -> Option<Vec<u8>> {
    match value {
        ValueRef::Null => None,
        ValueRef::Integer(i) => Some(i.to_string().into_bytes()),
        ValueRef::Real(f) => Some(php_std::number::to_string(f).into_bytes()),
        ValueRef::Text(t) | ValueRef::Blob(t) => Some(t.to_vec()),
    }
}

/// A fetched value, by its storage class.
fn fetch(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => Value::Int(i),
        ValueRef::Real(f) => Value::Float(f),
        ValueRef::Text(t) | ValueRef::Blob(t) => Value::Str(Str::from(t.to_vec())),
    }
}
