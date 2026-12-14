//! The adapters' placeholders in the engine's own syntax.
//!
//! The adapters write statements with positional (`?`) and named (`:name`)
//! placeholders, as PHP's adapters do. SQLite prepares its own `?`; on
//! PostgreSQL and MariaDB/MySQL the values are written into the statement
//! as literals, as PHP's `pdo_pgsql` and `pdo_mysql` do with emulated
//! prepares. [`bind`]
//! finds the placeholders of a statement (outside quoted strings, quoted
//! identifiers, comments, PostgreSQL's dollar quotes and `::` casts),
//! rewrites them and lists the value each one takes, in order.

use std::borrow::Cow;
use std::collections::HashMap;

use super::{Param, invalid_parameter};
use crate::error::Result;
use crate::value::Value;

/// Whose quoting and comment rules apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dialect {
    /// `'...'` (backslash escapes only in `E'...'`), `"identifiers"`,
    /// `$tag$...$tag$`, nested `/* */` and `--` comments; `??` is a `?`.
    Postgres,
    /// `'...'` and `"..."` with backslash escapes (but under
    /// `NO_BACKSLASH_ESCAPES`), `` `identifiers` ``,
    /// `/* */`, `-- ` and `#` comments.
    Mysql,
    /// `'...'`, `"identifiers"`, `` `identifiers` ``, `[identifiers]`,
    /// `/* */` and `--` comments.
    Sqlite,
}

/// What a placeholder is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Named,
    Positional,
    /// `??` on PostgreSQL: a literal `?` (an operator), written as `?`.
    Escaped,
}

/// A placeholder: its byte range and kind.
#[derive(Clone, Copy, Debug)]
struct Found {
    start: usize,
    end: usize,
    kind: Kind,
}

fn is_name(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// The end of a quoted run opening at `i` (`quote` doubled inside it is
/// part of it; with `backslash`, so is any escaped byte), or the end of
/// `s` when it is not closed.
fn quoted(s: &[u8], i: usize, quote: u8, backslash: bool) -> usize {
    let mut j = i + 1;
    while j < s.len() {
        let c = s[j];
        if backslash && c == b'\\' {
            j += 2;
            continue;
        }
        if c == quote {
            if s.get(j + 1) == Some(&quote) {
                j += 2;
                continue;
            }
            return j + 1;
        }
        j += 1;
    }
    s.len()
}

/// The end of a `/* */` comment opening at `i` (nested on PostgreSQL).
fn block_comment(s: &[u8], i: usize, nested: bool) -> usize {
    let mut depth = 0usize;
    let mut j = i;
    while j + 1 < s.len() {
        if s[j] == b'/' && s[j + 1] == b'*' {
            depth += 1;
            j += 2;
            if !nested && depth > 1 {
                depth = 1;
            }
            continue;
        }
        if s[j] == b'*' && s[j + 1] == b'/' {
            depth -= 1;
            j += 2;
            if depth == 0 {
                return j;
            }
            continue;
        }
        j += 1;
    }
    s.len()
}

/// The end of the line a comment opening at `i` runs to.
fn line_comment(s: &[u8], i: usize) -> usize {
    s[i..].iter().position(|c| *c == b'\n').map_or(s.len(), |n| i + n)
}

/// A PostgreSQL dollar quote opening at `i` (`$$` or `$tag$`): the end of
/// the quoted run, or `None` when `$` does not open one.
fn dollar_quote(s: &[u8], i: usize) -> Option<usize> {
    let tag_end = i + 1 + s[i + 1..].iter().take_while(|c| is_name(**c) || **c >= 0x80).count();
    if s.get(tag_end) != Some(&b'$') {
        return None;
    }
    if s.get(i + 1).is_some_and(u8::is_ascii_digit) {
        return None;
    }
    let tag = &s[i..=tag_end];
    let body = tag_end + 1;
    let close = s[body..].windows(tag.len()).position(|w| w == tag);
    Some(close.map_or(s.len(), |n| body + n + tag.len()))
}

/// The end of the quoted string, quoted identifier, comment or dollar
/// quote opening at `i`, or `None` when none opens there. MySQL's quotes take
/// backslash escapes unless `standard` strings are on (`NO_BACKSLASH_ESCAPES`),
/// so a value is never written where the server reads a quoted run.
fn skip(sql: &[u8], i: usize, dialect: Dialect, standard: bool) -> Option<usize> {
    let next = sql.get(i + 1).copied();
    Some(match sql[i] {
        b'\'' => {
            let backslash = match dialect {
                Dialect::Mysql => !standard,
                Dialect::Postgres => i > 0 && matches!(sql[i - 1], b'E' | b'e') && (i < 2 || !is_name(sql[i - 2])),
                Dialect::Sqlite => false,
            };
            quoted(sql, i, b'\'', backslash)
        }
        b'"' => quoted(sql, i, b'"', dialect == Dialect::Mysql && !standard),
        b'`' if dialect != Dialect::Postgres => quoted(sql, i, b'`', false),
        b'[' if dialect == Dialect::Sqlite => quoted(sql, i, b']', false),
        b'/' if next == Some(b'*') => block_comment(sql, i, dialect == Dialect::Postgres),
        b'-' if next == Some(b'-') => {
            let comment = dialect != Dialect::Mysql
                || sql.get(i + 2).is_none_or(|c| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c));
            if !comment {
                return None;
            }
            line_comment(sql, i)
        }
        b'#' if dialect == Dialect::Mysql => line_comment(sql, i),
        b'$' if dialect == Dialect::Postgres => return dollar_quote(sql, i),
        _ => return None,
    })
}

/// The placeholders of `sql`.
fn scan(sql: &[u8], dialect: Dialect, standard: bool) -> Vec<Found> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < sql.len() {
        if let Some(end) = skip(sql, i, dialect, standard) {
            i = end;
            continue;
        }
        i = match sql[i] {
            b':' => {
                let run = sql[i..].iter().take_while(|c| **c == b':').count();
                if run > 1 {
                    i + run
                } else {
                    let name = sql[i + 1..].iter().take_while(|c| is_name(**c)).count();
                    if name > 0 && (i == 0 || !sql[i - 1].is_ascii_alphanumeric()) {
                        found.push(Found { start: i, end: i + 1 + name, kind: Kind::Named });
                    }
                    i + 1 + name
                }
            }
            b'?' => {
                let run = sql[i..].iter().take_while(|c| **c == b'?').count();
                if run == 1 {
                    found.push(Found { start: i, end: i + 1, kind: Kind::Positional });
                } else if dialect == Dialect::Postgres {
                    for pair in 0..run / 2 {
                        found.push(Found { start: i + pair * 2, end: i + pair * 2 + 2, kind: Kind::Escaped });
                    }
                    if run % 2 == 1 {
                        found.push(Found { start: i + run - 1, end: i + run, kind: Kind::Positional });
                    }
                }
                i + run
            }
            _ => i + 1,
        };
    }
    found
}

/// Whether `sql` holds more than one statement: a `;` outside quotes and
/// comments followed by more than whitespace, comments and `;`.
#[cfg_attr(not(feature = "postgres"), allow(dead_code))]
pub(crate) fn several_statements(sql: &str, dialect: Dialect) -> bool {
    let sql = sql.as_bytes();
    let mut ended = false;
    let mut i = 0;
    while i < sql.len() {
        if let Some(end) = skip(sql, i, dialect, false) {
            let comment = matches!(sql[i], b'/' | b'-' | b'#');
            if ended && !comment {
                return true;
            }
            i = end;
            continue;
        }
        match sql[i] {
            b';' => ended = true,
            c if c.is_ascii_whitespace() => {}
            _ if ended => return true,
            _ => {}
        }
        i += 1;
    }
    false
}

/// A statement as [`bind`] writes it: its SQL and the values left to bind.
pub(crate) type Bound<'a> = (Cow<'a, [u8]>, Vec<Value>);

/// `sql` with its placeholders in the engine's syntax, and the value each
/// takes, in order (none on PostgreSQL and MariaDB/MySQL, where they are
/// written as [`literal`]s and [`mysql_literal`]s; `standard` is whether a
/// backslash is plain text in a quoted literal: `standard_conforming_strings`
/// on PostgreSQL, `NO_BACKSLASH_ESCAPES` on MariaDB/MySQL). `None` when a
/// value cannot be written in: `pdo_pgsql` then fails the statement without
/// an error, and it does not run.
///
/// Without bound values the statement is sent as written (it may hold no
/// placeholder, or text that only looks like one). Otherwise a statement
/// may not mix named and positional placeholders, every placeholder needs
/// a value (a name may repeat), and every value a placeholder.
pub(crate) fn bind<'a>(
    sql: &'a str,
    dialect: Dialect,
    params: &[(Param, Value)],
    standard: bool,
) -> Result<Option<Bound<'a>>> {
    if params.is_empty() {
        return Ok(Some((Cow::Borrowed(sql.as_bytes()), Vec::new())));
    }
    let found = scan(sql.as_bytes(), dialect, standard);
    let named = found.iter().any(|p| p.kind == Kind::Named);
    let positional = found.iter().any(|p| p.kind == Kind::Positional);
    if named && positional {
        return Err(invalid_parameter("mixed named and positional parameters"));
    }
    // Each parameter's first slot, so a statement of many values is written in one pass.
    let mut positions: HashMap<usize, usize> = HashMap::with_capacity(params.len());
    let mut names: HashMap<&str, usize> = HashMap::new();
    for (slot, (param, _)) in params.iter().enumerate() {
        match param {
            Param::Position(n) => positions.entry(*n).or_insert(slot),
            Param::Name(name) => names.entry(name.as_str()).or_insert(slot),
        };
    }
    let mut values = Vec::with_capacity(found.len());
    let mut used = vec![false; params.len()];
    let mut out = Vec::with_capacity(sql.len() + 8);
    let mut last = 0;
    let mut position = 0;
    for placeholder in &found {
        out.extend_from_slice(&sql.as_bytes()[last..placeholder.start]);
        last = placeholder.end;
        if placeholder.kind == Kind::Escaped {
            out.push(b'?');
            continue;
        }
        crate::macros::step!();
        let slot = match placeholder.kind {
            Kind::Positional => {
                position += 1;
                positions.get(&position).copied()
            }
            _ => names.get(&sql[placeholder.start..placeholder.end]).copied(),
        };
        let Some(slot) = slot else {
            return Err(invalid_parameter("parameter was not defined"));
        };
        used[slot] = true;
        let value = &params[slot].1;
        match dialect {
            Dialect::Postgres => match literal(value, standard) {
                Some(literal) => out.extend_from_slice(literal.as_bytes()),
                None => return Ok(None),
            },
            Dialect::Mysql => mysql_literal(value, standard, &mut out),
            Dialect::Sqlite => {
                out.push(b'?');
                values.push(value.clone());
            }
        }
    }
    out.extend_from_slice(&sql.as_bytes()[last..]);
    if used.iter().any(|u| !u) {
        return Err(invalid_parameter("number of bound variables does not match number of tokens"));
    }
    Ok(Some((Cow::Owned(out), values)))
}

/// A value as `pdo_pgsql` writes it into a statement, by the type PHP's
/// adapter binds it as: `NULL`, an integer as its digits, anything else
/// quoted as `PQescapeStringConn` quotes it (quotes doubled, backslashes
/// too unless `standard` strings are on, cut at a NUL byte), a boolean as
/// `'t'` or `'f'`; `None` for text that is not UTF-8, which
/// `PQescapeStringConn` refuses.
fn literal(value: &Value, standard: bool) -> Option<String> {
    let text = match value {
        Value::Null => return Some("NULL".to_owned()),
        Value::Bool(b) => return Some(if *b { "'t'" } else { "'f'" }.to_owned()),
        Value::Int(i) => return Some(i.to_string()),
        Value::Float(f) => crate::adapter::sql::exec::format_float(*f).into_bytes(),
        Value::Str(s) => s.as_bytes().to_vec(),
        other => crate::value::to_text(other).into_bytes(),
    };
    let end = text.iter().position(|c| *c == 0).unwrap_or(text.len());
    let text = std::str::from_utf8(&text[..end]).ok()?;
    let mut out = String::with_capacity(text.len() + 2);
    out.push('\'');
    for c in text.chars() {
        if c == '\'' || (c == '\\' && !standard) {
            out.push(c);
        }
        out.push(c);
    }
    out.push('\'');
    Some(out)
}

/// A value as `pdo_mysql` writes it into a statement, by the type PHP's
/// adapter binds it as: `NULL`, an integer as its digits, a boolean as `1`
/// or `0`, anything else quoted as mysqlnd's `mysql_real_escape_string_quote()`
/// quotes it for utf8mb4. Without `standard` strings a NUL, `\n`, `\r`,
/// `\`, `'`, `"` and `\x1a` are escaped with a backslash (`\0`, `\n`,
/// `\r`, `\\`, `\'`, `\"`, `\Z`), and so is the first byte of a broken
/// multibyte character; with them (`NO_BACKSLASH_ESCAPES`) only `'` is
/// doubled. Valid multibyte characters are copied as they are.
fn mysql_literal(value: &Value, standard: bool, out: &mut Vec<u8>) {
    let text: Cow<'_, [u8]> = match value {
        Value::Null => return out.extend_from_slice(b"NULL"),
        Value::Bool(b) => return out.push(if *b { b'1' } else { b'0' }),
        Value::Int(i) => return out.extend_from_slice(i.to_string().as_bytes()),
        Value::Float(f) => Cow::Owned(crate::adapter::sql::exec::format_float(*f).into_bytes()),
        Value::Str(s) => Cow::Borrowed(s.as_bytes()),
        other => Cow::Owned(crate::value::to_text(other).into_bytes()),
    };
    out.reserve(text.len() + 2);
    out.push(b'\'');
    let mut i = 0;
    while i < text.len() {
        let c = text[i];
        if c >= 0x80 {
            let len = utf8_length(&text[i..]);
            if len > 1 {
                out.extend_from_slice(&text[i..i + len]);
                i += len;
                continue;
            }
            if !standard && (0xc2..0xf8).contains(&c) {
                out.push(b'\\');
            }
            out.push(c);
            i += 1;
            continue;
        }
        if standard {
            if c == b'\'' {
                out.push(c);
            }
            out.push(c);
        } else {
            let escaped = match c {
                0 => Some(b'0'),
                b'\n' => Some(b'n'),
                b'\r' => Some(b'r'),
                b'\\' | b'\'' | b'"' => Some(c),
                0x1a => Some(b'Z'),
                _ => None,
            };
            match escaped {
                Some(e) => out.extend_from_slice(&[b'\\', e]),
                None => out.push(c),
            }
        }
        i += 1;
    }
    out.push(b'\'');
}

/// The length of the valid UTF-8 multibyte character `s` starts with, or
/// 0, as mysqlnd's `check_mb_utf8_valid()` reads it (surrogates pass).
fn utf8_length(s: &[u8]) -> usize {
    let continuation = |i: usize| s.get(i).is_some_and(|c| c ^ 0x80 < 0x40);
    let lead = s[0];
    match lead {
        0xc2..=0xdf if continuation(1) => 2,
        0xe0..=0xef if continuation(1) && continuation(2) && (lead >= 0xe1 || s[1] >= 0xa0) => 3,
        0xf0..=0xf4
            if continuation(1)
                && continuation(2)
                && continuation(3)
                && (lead >= 0xf1 || s[1] >= 0x90)
                && (lead <= 0xf3 || s[1] <= 0x8f) =>
        {
            4
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, value: &str) -> (Param, Value) {
        (Param::from(name), Value::from(value))
    }

    #[test]
    fn named_placeholders_become_literals_on_postgres() {
        let (sql, values) = bind(
            "/* url: http://x:8080 */ SELECT ':a', \"b:c\", x::text, $$:d$$ FROM t WHERE a = :a AND b = :b OR c = :a -- :e",
            Dialect::Postgres,
            &[named(":a", "it's"), (Param::from(":b"), Value::Bool(true))],
            true,
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            &*sql,
            b"/* url: http://x:8080 */ SELECT ':a', \"b:c\", x::text, $$:d$$ FROM t WHERE a = 'it''s' AND b = 't' OR c = 'it''s' -- :e"
        );
        assert!(values.is_empty());
    }

    #[test]
    fn positional_placeholders_keep_their_order() {
        let params = [(Param::Position(2), Value::Int(2)), (Param::Position(1), Value::Int(1))];
        let (sql, values) = bind("SELECT ? , '?', `?`, ? -- ?", Dialect::Sqlite, &params, true).unwrap().unwrap();
        assert_eq!(&*sql, b"SELECT ? , '?', `?`, ? -- ?");
        assert_eq!(values, vec![Value::Int(1), Value::Int(2)]);
        let (sql, _) = bind("SELECT ?? , ?", Dialect::Postgres, &params[1..], true).unwrap().unwrap();
        assert_eq!(&*sql, b"SELECT ? , 1");
    }

    #[test]
    fn mysql_strings_take_backslash_escapes() {
        let (sql, values) =
            bind(r"SELECT 'it\'s :x', :y", Dialect::Mysql, &[named(":y", "v")], false).unwrap().unwrap();
        assert_eq!(&*sql, br"SELECT 'it\'s :x', 'v'");
        assert!(values.is_empty());
        let params = [
            (Param::Position(1), Value::Null),
            (Param::Position(2), Value::Int(-3)),
            (Param::Position(3), Value::Bool(true)),
            (Param::Position(4), Value::Str(b"a'b\"\\\0\n\r\x1a\xc3\xa9\xed\xa0\x80\xe9\x80".as_slice().into())),
        ];
        let (sql, _) = bind("SELECT ?, ?, ?, ?", Dialect::Mysql, &params, false).unwrap().unwrap();
        assert_eq!(&*sql, b"SELECT NULL, -3, 1, 'a\\'b\\\"\\\\\\0\\n\\r\\Z\xc3\xa9\xed\xa0\x80\\\xe9\x80'".as_slice());
        let (sql, _) = bind("SELECT ?, ?, ?, ?", Dialect::Mysql, &params, true).unwrap().unwrap();
        assert_eq!(&*sql, b"SELECT NULL, -3, 1, 'a''b\"\\\0\n\r\x1a\xc3\xa9\xed\xa0\x80\xe9\x80'".as_slice());
        // Under NO_BACKSLASH_ESCAPES `'a\'` ends at its second quote, so `'?'` is a string.
        let (sql, _) =
            bind(r"SELECT 'a\' AS a, '?' AS b, ? AS c", Dialect::Mysql, &[(Param::Position(1), Value::Int(-3))], true)
                .unwrap()
                .unwrap();
        assert_eq!(&*sql, br"SELECT 'a\' AS a, '?' AS b, -3 AS c");
    }

    // Not in PHP: a relationship filter matching many documents becomes an
    // `IN` of every id, one placeholder each. Each placeholder finds its
    // value without scanning the others.
    #[test]
    fn many_placeholders_are_written_in_one_pass() {
        let count = 200_000;
        let sql = format!("SELECT * FROM t WHERE a IN ({})", vec!["?"; count].join(", "));
        let params: Vec<(Param, Value)> = (1..=count).map(|n| (Param::Position(n), Value::Int(n as i64))).collect();
        let started = std::time::Instant::now();
        let (written, _) = bind(&sql, Dialect::Mysql, &params, true).unwrap().unwrap();
        assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
        assert!(written.ends_with(b", 199999, 200000)"));
        let named: Vec<(Param, Value)> = (0..count).map(|n| named(&format!(":v{n}"), "x")).collect();
        let sql = format!("SELECT {}", (0..count).map(|n| format!(":v{n}")).collect::<Vec<_>>().join(", "));
        let started = std::time::Instant::now();
        bind(&sql, Dialect::Mysql, &named, true).unwrap().unwrap();
        assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
    }

    #[test]
    fn many_placeholders_bind_in_linear_work() {
        let steps = |count: usize| {
            let sql = format!("SELECT * FROM t WHERE a IN ({})", vec!["?"; count].join(", "));
            let params: Vec<(Param, Value)> = (1..=count).map(|n| (Param::Position(n), Value::Int(n as i64))).collect();
            crate::macros::steps();
            bind(&sql, Dialect::Mysql, &params, true).unwrap().unwrap();
            crate::macros::steps()
        };
        let (small, large) = (steps(1000), steps(2000));
        assert!(small > 0 && large * 10 <= small * 22, "steps grew from {small} to {large} at twice the size");
    }

    #[test]
    fn mismatched_placeholders_fail() {
        assert!(bind("SELECT ?, :a", Dialect::Mysql, &[named(":a", "1")], true).is_err());
        assert!(bind("SELECT :a", Dialect::Mysql, &[named(":b", "1")], true).is_err());
        assert!(bind("SELECT :a", Dialect::Sqlite, &[named(":a", "1"), named(":b", "2")], true).is_err());
    }

    #[test]
    fn scripts_are_told_from_statements() {
        assert!(several_statements("CREATE TABLE a (x int); CREATE INDEX i ON a (x)", Dialect::Postgres));
        assert!(!several_statements("SELECT ';'; -- done\n ;", Dialect::Postgres));
        assert!(!several_statements("SELECT $$a;b$$", Dialect::Postgres));
        assert!(several_statements("SELECT 1; SELECT 2", Dialect::Mysql));
    }

    #[test]
    fn without_values_the_statement_is_sent_as_written() {
        let (sql, values) = bind("SELECT :a, ?", Dialect::Postgres, &[], true).unwrap().unwrap();
        assert_eq!(&*sql, b"SELECT :a, ?");
        assert!(values.is_empty());
    }
}
