//! The adapters' placeholders in the engine's own syntax.
//!
//! The adapters write statements with positional (`?`) and named (`:name`)
//! placeholders, as PHP's adapters do. MySQL and SQLite prepare their own
//! `?`; on PostgreSQL the values are written into the statement as
//! literals, as PHP's `pdo_pgsql` does with emulated prepares. [`bind`]
//! finds the placeholders of a statement (outside quoted strings, quoted
//! identifiers, comments, PostgreSQL's dollar quotes and `::` casts),
//! rewrites them and lists the value each one takes, in order.

use std::borrow::Cow;

use super::{Param, invalid_parameter};
use crate::error::Result;
use crate::value::Value;

/// Whose quoting and comment rules apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dialect {
    /// `'...'` (backslash escapes only in `E'...'`), `"identifiers"`,
    /// `$tag$...$tag$`, nested `/* */` and `--` comments; `??` is a `?`.
    Postgres,
    /// `'...'` and `"..."` with backslash escapes, `` `identifiers` ``,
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
/// quote opening at `i`, or `None` when none opens there.
fn skip(sql: &[u8], i: usize, dialect: Dialect) -> Option<usize> {
    let next = sql.get(i + 1).copied();
    Some(match sql[i] {
        b'\'' => {
            let backslash = match dialect {
                Dialect::Mysql => true,
                Dialect::Postgres => i > 0 && matches!(sql[i - 1], b'E' | b'e') && (i < 2 || !is_name(sql[i - 2])),
                Dialect::Sqlite => false,
            };
            quoted(sql, i, b'\'', backslash)
        }
        b'"' => quoted(sql, i, b'"', dialect == Dialect::Mysql),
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
fn scan(sql: &[u8], dialect: Dialect) -> Vec<Found> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < sql.len() {
        if let Some(end) = skip(sql, i, dialect) {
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
        if let Some(end) = skip(sql, i, dialect) {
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

/// `sql` with its placeholders in the engine's syntax, and the value each
/// takes, in order (none on PostgreSQL, where they are written as
/// [`literal`]s, a backslash doubled unless `standard` strings are on).
/// `None` when a value cannot be written in: `pdo_pgsql` then fails the
/// statement without an error, and it does not run.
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
) -> Result<Option<(Cow<'a, str>, Vec<Value>)>> {
    if params.is_empty() {
        return Ok(Some((Cow::Borrowed(sql), Vec::new())));
    }
    let found = scan(sql.as_bytes(), dialect);
    let named = found.iter().any(|p| p.kind == Kind::Named);
    let positional = found.iter().any(|p| p.kind == Kind::Positional);
    if named && positional {
        return Err(invalid_parameter("mixed named and positional parameters"));
    }
    let mut values = Vec::with_capacity(found.len());
    let mut used = vec![false; params.len()];
    let mut out = String::with_capacity(sql.len() + 8);
    let mut last = 0;
    let mut position = 0;
    for placeholder in &found {
        out.push_str(&sql[last..placeholder.start]);
        last = placeholder.end;
        if placeholder.kind == Kind::Escaped {
            out.push('?');
            continue;
        }
        let slot = match placeholder.kind {
            Kind::Positional => {
                position += 1;
                params.iter().position(|(p, _)| *p == Param::Position(position))
            }
            _ => {
                let name = &sql[placeholder.start..placeholder.end];
                params.iter().position(|(p, _)| matches!(p, Param::Name(n) if n == name))
            }
        };
        let Some(slot) = slot else {
            return Err(invalid_parameter("parameter was not defined"));
        };
        used[slot] = true;
        let value = &params[slot].1;
        match dialect {
            Dialect::Postgres => match literal(value, standard) {
                Some(literal) => out.push_str(&literal),
                None => return Ok(None),
            },
            Dialect::Mysql | Dialect::Sqlite => {
                out.push('?');
                values.push(value.clone());
            }
        }
    }
    out.push_str(&sql[last..]);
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

/// `sql` (as [`bind`] wrote it for MySQL) with each `?` replaced by the
/// literal of its value, in order; `None` when its placeholders are not
/// exactly one `?` per literal.
#[cfg_attr(not(feature = "mariadb"), allow(dead_code))]
pub(crate) fn inline(sql: &str, literals: &[String]) -> Option<String> {
    let found = scan(sql.as_bytes(), Dialect::Mysql);
    if found.len() != literals.len() || found.iter().any(|p| p.kind != Kind::Positional) {
        return None;
    }
    let mut out = String::with_capacity(sql.len() + literals.iter().map(String::len).sum::<usize>());
    let mut last = 0;
    for (placeholder, literal) in found.iter().zip(literals) {
        out.push_str(&sql[last..placeholder.start]);
        out.push_str(literal);
        last = placeholder.end;
    }
    out.push_str(&sql[last..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mysql_literals_replace_only_placeholders() {
        let sql = "/* project: a?b */ SELECT '?', \"?\", `?` FROM t WHERE a = ? AND b IN (?, ?) -- ?";
        let literals = ["'x'".to_owned(), "1".to_owned(), "NULL".to_owned()];
        assert_eq!(
            inline(sql, &literals).unwrap(),
            "/* project: a?b */ SELECT '?', \"?\", `?` FROM t WHERE a = 'x' AND b IN (1, NULL) -- ?"
        );
        assert_eq!(inline(sql, &literals[..2]), None, "a placeholder without a literal");
        assert_eq!(inline("SELECT :a", &["1".to_owned()]), None, "a named placeholder");
    }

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
            sql,
            "/* url: http://x:8080 */ SELECT ':a', \"b:c\", x::text, $$:d$$ FROM t WHERE a = 'it''s' AND b = 't' OR c = 'it''s' -- :e"
        );
        assert!(values.is_empty());
    }

    #[test]
    fn positional_placeholders_keep_their_order() {
        let params = [(Param::Position(2), Value::Int(2)), (Param::Position(1), Value::Int(1))];
        let (sql, values) = bind("SELECT ? , '?', `?`, ? # ?", Dialect::Mysql, &params, true).unwrap().unwrap();
        assert_eq!(sql, "SELECT ? , '?', `?`, ? # ?");
        assert_eq!(values, vec![Value::Int(1), Value::Int(2)]);
        let (sql, _) = bind("SELECT ?? , ?", Dialect::Postgres, &params[1..], true).unwrap().unwrap();
        assert_eq!(sql, "SELECT ? , 1");
    }

    #[test]
    fn mysql_strings_take_backslash_escapes() {
        let (sql, values) = bind(r"SELECT 'it\'s :x', :y", Dialect::Mysql, &[named(":y", "v")], true).unwrap().unwrap();
        assert_eq!(sql, r"SELECT 'it\'s :x', ?");
        assert_eq!(values.len(), 1);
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
        assert_eq!(sql, "SELECT :a, ?");
        assert!(values.is_empty());
    }
}
