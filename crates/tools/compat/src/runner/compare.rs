//! Strict comparison of results, and the substitutions applied to arguments.
//!
//! Comparison is exact: integers and floats differ (`1` vs `1.0`), object key
//! order matters, strings compare byte for byte. The only rewrites are the
//! per-run namespace (`${ns}`), handle ids, and masks a spec or case declares
//! with a reason. The line number that ends a PHP error raised in `vendor/` does
//! not count (`same_but_line`).

use std::collections::HashMap;

use serde_json::{Map, Value};

/// Rewrites a side's result into the comparable form.
pub fn normalize(value: &Value, ns: &str) -> Value {
    match value {
        Value::String(s) => Value::String(replace_ns(s, ns)),
        Value::Array(a) => Value::Array(a.iter().map(|v| normalize(v, ns)).collect()),
        Value::Object(o) => {
            if o.len() == 1 && o.get("$handle").is_some_and(Value::is_string) {
                let mut h = Map::new();
                h.insert("$handle".into(), Value::String("*".into()));
                return Value::Object(h);
            }
            Value::Object(o.iter().map(|(k, v)| (replace_ns(k, ns), normalize(v, ns))).collect())
        }
        other => other.clone(),
    }
}

fn replace_ns(s: &str, ns: &str) -> String {
    let mut out = if ns.is_empty() || !s.contains(ns) { s.to_owned() } else { s.replace(ns, "${ns}") };
    // libpq's error position cuts the statement line to `...` and a tail
    // of the namespace (`LINE 1: ...005399p"."t" ...`): the tail is the
    // namespace too, however short, up to the identifier's closing quote.
    // A one-character tail is only the runtime's tag letter, which also ends
    // plenty of column names (`...r" NOT ILIKE`), so it must name a schema.
    if !ns.is_empty() && out.contains("...") {
        'cut: for i in 1..ns.len() {
            for quote in ['"', '`'] {
                let schema = if i + 1 == ns.len() { format!(".{quote}") } else { String::new() };
                let tail = format!("...{}{quote}{schema}", &ns[i..]);
                if out.contains(&tail) {
                    out = out.replace(&tail, &format!("...${{ns}}{quote}{schema}"));
                    break 'cut;
                }
            }
        }
    }
    out
}

/// Replaces the values at `paths` (JSON pointers; `*` matches any key or
/// index) with `"<masked>"`.
pub fn mask(value: &mut Value, paths: &[String]) {
    for path in paths {
        let segments: Vec<&str> = path.split('/').skip(1).collect();
        mask_at(value, &segments);
    }
}

/// Sorts the elements of the lists at `paths` by their JSON, so the order of
/// rows no longer counts there.
pub fn sort_rows(value: &mut Value, paths: &[String]) {
    for path in paths {
        let target = if path.is_empty() || path == "/" { Some(&mut *value) } else { value.pointer_mut(path) };
        if let Some(Value::Array(rows)) = target {
            rows.sort_by_cached_key(|row| row.to_string());
        }
    }
}

/// Sorts the keys of the objects at `paths` (recursively below them), so key
/// order no longer counts there.
pub fn sort_keys(value: &mut Value, paths: &[String]) {
    for path in paths {
        let segments: Vec<&str> = path.split('/').skip(1).filter(|s| !s.is_empty()).collect();
        sort_at(value, &segments);
    }
}

fn sort_at(value: &mut Value, segments: &[&str]) {
    match segments.split_first() {
        None => sort_all(value),
        Some((first, rest)) => match value {
            Value::Object(o) => {
                if *first == "*" {
                    o.values_mut().for_each(|v| sort_at(v, rest));
                } else if let Some(v) = o.get_mut(&unescape(first)) {
                    sort_at(v, rest);
                }
            }
            Value::Array(a) => {
                if *first == "*" {
                    a.iter_mut().for_each(|v| sort_at(v, rest));
                } else if let Some(v) = first.parse::<usize>().ok().and_then(|i| a.get_mut(i)) {
                    sort_at(v, rest);
                }
            }
            _ => {}
        },
    }
}

fn sort_all(value: &mut Value) {
    match value {
        Value::Object(o) => {
            let mut entries: Vec<(String, Value)> = std::mem::take(o).into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            for (k, mut v) in entries {
                sort_all(&mut v);
                o.insert(k, v);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(sort_all),
        _ => {}
    }
}

fn mask_at(value: &mut Value, segments: &[&str]) {
    let Some((first, rest)) = segments.split_first() else {
        *value = Value::String("<masked>".into());
        return;
    };
    match value {
        Value::Object(o) => {
            if *first == "*" {
                o.values_mut().for_each(|v| mask_at(v, rest));
            } else if let Some(v) = o.get_mut(&unescape(first)) {
                mask_at(v, rest);
            }
        }
        Value::Array(a) => {
            if *first == "*" {
                a.iter_mut().for_each(|v| mask_at(v, rest));
            } else if let Some(v) = first.parse::<usize>().ok().and_then(|i| a.get_mut(i)) {
                mask_at(v, rest);
            }
        }
        _ => {}
    }
}

/// Replaces each float at `paths` in `expect` with the one at the same place
/// in `got` when they are within `tolerance` of each other (relative to the
/// larger), so only a difference beyond it is reported.
pub fn settle(expect: &mut Value, got: &Value, paths: &[String], tolerance: f64) {
    for path in paths {
        let segments: Vec<&str> = path.split('/').skip(1).collect();
        settle_at(expect, got, &segments, tolerance);
    }
}

fn settle_at(expect: &mut Value, got: &Value, segments: &[&str], tolerance: f64) {
    let Some((first, rest)) = segments.split_first() else {
        if let (Some(e), Some(g)) = (expect.as_f64(), got.as_f64())
            && expect.is_f64()
            && got.is_f64()
            && (e - g).abs() <= tolerance * e.abs().max(g.abs())
        {
            *expect = got.clone();
        }
        return;
    };
    match (expect, got) {
        (Value::Object(e), Value::Object(g)) => {
            if *first == "*" {
                for (k, v) in e.iter_mut() {
                    if let Some(w) = g.get(k) {
                        settle_at(v, w, rest, tolerance);
                    }
                }
            } else {
                let key = unescape(first);
                if let (Some(v), Some(w)) = (e.get_mut(&key), g.get(&key)) {
                    settle_at(v, w, rest, tolerance);
                }
            }
        }
        (Value::Array(e), Value::Array(g)) => {
            if *first == "*" {
                e.iter_mut().zip(g).for_each(|(v, w)| settle_at(v, w, rest, tolerance));
            } else if let Some(i) = first.parse::<usize>().ok()
                && let (Some(v), Some(w)) = (e.get_mut(i), g.get(i))
            {
                settle_at(v, w, rest, tolerance);
            }
        }
        _ => {}
    }
}

fn unescape(segment: &str) -> String {
    segment.replace("~1", "/").replace("~0", "~")
}

/// The first difference between `a` and `b`, as `path: a vs b`.
pub fn diff(a: &Value, b: &Value) -> Option<String> {
    diff_at(a, b, &mut String::new()).map(|(path, what)| format!("{path}: {what}"))
}

/// Where the first difference between `a` and `b` is, as a JSON pointer (`/` for the root).
/// Read from here, not from [`diff`]'s text: a key can hold `: `.
pub fn diff_path(a: &Value, b: &Value) -> Option<String> {
    diff_at(a, b, &mut String::new()).map(|(path, _)| path)
}

/// The first difference's path and what differs there.
fn diff_at(a: &Value, b: &Value, path: &mut String) -> Option<(String, String)> {
    let here = |path: &str, what: String| Some((if path.is_empty() { "/" } else { path }.to_owned(), what));
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let kind = |n: &serde_json::Number| if n.is_f64() { "float" } else { "int" };
            if kind(x) != kind(y) {
                return here(path, format!("{x} ({}) vs {y} ({})", kind(x), kind(y)));
            }
            let same = match (x.as_f64(), y.as_f64()) {
                (Some(p), Some(q)) if x.is_f64() => p.to_bits() == q.to_bits() || p == q,
                _ => x == y,
            };
            if same { None } else { here(path, format!("{x} vs {y}")) }
        }
        (Value::Array(x), Value::Array(y)) => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                let len = path.len();
                path.push_str(&format!("/{i}"));
                if let Some(d) = diff_at(p, q, path) {
                    return Some(d);
                }
                path.truncate(len);
            }
            if x.len() != y.len() {
                return here(path, format!("{} items vs {} items", x.len(), y.len()));
            }
            None
        }
        (Value::Object(x), Value::Object(y)) => {
            let kx: Vec<&String> = x.keys().collect();
            let ky: Vec<&String> = y.keys().collect();
            if kx != ky {
                let mut sx = kx.clone();
                let mut sy = ky.clone();
                sx.sort();
                sy.sort();
                return if sx == sy {
                    here(path, format!("same keys in another order: {kx:?} vs {ky:?}"))
                } else {
                    here(path, format!("keys {kx:?} vs {ky:?}"))
                };
            }
            for (k, p) in x {
                let len = path.len();
                path.push('/');
                path.push_str(&k.replace('~', "~0").replace('/', "~1"));
                if let Some(d) = diff_at(p, &y[k], path) {
                    return Some(d);
                }
                path.truncate(len);
            }
            None
        }
        (Value::String(x), Value::String(y)) if same_but_line(x, y) => None,
        _ if a == b => None,
        _ => here(path, format!("{} vs {}", short(a), short(b))),
    }
}

/// Whether `a` and `b` are one PHP error raised in a file of `vendor/`, whatever the line it
/// names: every release of a library moves its lines.
fn same_but_line(a: &str, b: &str) -> bool {
    fn unlined(message: &str) -> Option<&str> {
        let (rest, line) = message.rsplit_once(".php on line ")?;
        let numbered = !line.is_empty() && line.bytes().all(|b| b.is_ascii_digit());
        (numbered && rest.contains("/vendor/")).then_some(rest)
    }
    unlined(a).is_some_and(|rest| unlined(b) == Some(rest))
}

/// A one-line rendering of a value, truncated.
pub fn short(v: &Value) -> String {
    let s = v.to_string();
    if s.len() > 300 {
        let mut end = 300;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        format!("{}…", &s[..end])
    } else {
        s
    }
}

/// Resolves `{"$ref": name, "path": "/pointer"}` against earlier bindings,
/// joins `{"$concat": [parts]}` into a string, and replaces `${ns}` in strings.
pub fn substitute(args: &Value, bindings: &HashMap<String, Value>, ns: &str) -> Result<Value, String> {
    Ok(match args {
        Value::String(s) => Value::String(s.replace("${ns}", ns)),
        Value::Array(a) => Value::Array(a.iter().map(|v| substitute(v, bindings, ns)).collect::<Result<_, _>>()?),
        Value::Object(o) => {
            if let Some(name) = o.get("$ref").and_then(Value::as_str) {
                let bound = bindings.get(name).ok_or_else(|| format!("`$ref` to unknown binding `{name}`"))?;
                return match o.get("path").and_then(Value::as_str) {
                    Some(p) => match (bound.pointer(p), o.get("default")) {
                        (Some(v), _) => Ok(v.clone()),
                        // The value recorded, when the binding has none
                        // there (the producing step failed on replay).
                        (None, Some(default)) => Ok(default.clone()),
                        (None, None) => Err(format!("`{name}` has nothing at `{p}`")),
                    },
                    None => Ok(bound.clone()),
                };
            }
            if let Some(Value::Array(parts)) = o.get("$concat") {
                let mut joined = String::new();
                for part in parts {
                    match substitute(part, bindings, ns)? {
                        Value::String(s) => joined.push_str(&s),
                        Value::Number(n) => joined.push_str(&n.to_string()),
                        other => return Err(format!("`$concat` of a non-string `{other}`")),
                    }
                }
                return Ok(Value::String(joined));
            }
            Value::Object(
                o.iter()
                    .map(|(k, v)| Ok((k.replace("${ns}", ns), substitute(v, bindings, ns)?)))
                    .collect::<Result<_, String>>()?,
            )
        }
        other => other.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn settle_accepts_floats_within_the_tolerance() {
        let got = json!([{ "d": 0.06812198497764155 }, { "d": 0.5 }]);
        let mut expect = json!([{ "d": 0.06812206267745391 }, { "d": 0.6 }]);
        settle(&mut expect, &got, &["/*/d".to_owned()], 1e-4);
        assert_eq!(expect, json!([{ "d": 0.06812198497764155 }, { "d": 0.6 }]));
    }

    #[test]
    fn ints_and_floats_differ() {
        assert!(diff(&json!(1), &json!(1.0)).is_some());
        assert!(diff(&json!(1.5), &json!(1.5)).is_none());
    }

    #[test]
    fn sorted_keys_ignore_order() {
        let mut a: Value = serde_json::from_str(r#"{"x":{"b":2,"a":1},"y":{"d":1,"c":2}}"#).unwrap();
        sort_keys(&mut a, &["/x".to_owned()]);
        assert_eq!(serde_json::to_string(&a).unwrap(), r#"{"x":{"a":1,"b":2},"y":{"d":1,"c":2}}"#);
        sort_keys(&mut a, &["/".to_owned()]);
        assert_eq!(serde_json::to_string(&a).unwrap(), r#"{"x":{"a":1,"b":2},"y":{"c":2,"d":1}}"#);
    }

    #[test]
    fn key_order_matters() {
        let a: Value = serde_json::from_str(r#"{"a":1,"b":2}"#).unwrap();
        let b: Value = serde_json::from_str(r#"{"b":2,"a":1}"#).unwrap();
        assert!(diff(&a, &b).unwrap().contains("another order"));
    }

    #[test]
    fn reports_the_path() {
        let d = diff(&json!({"x": [1, {"y": "a"}]}), &json!({"x": [1, {"y": "b"}]})).unwrap();
        assert!(d.starts_with("/x/1/y:"), "{d}");
    }

    #[test]
    fn ignores_only_the_line_of_a_vendored_file() {
        let error = |file: &str, line: &str| json!({"message": format!("null given, called in {file} on line {line}")});
        let vendored = error("/usr/src/code/vendor/utopia-php/database/SQL.php", "4303");
        assert!(diff(&vendored, &error("/usr/src/code/vendor/utopia-php/database/SQL.php", "4330")).is_none());
        assert!(diff(&vendored, &error("/usr/src/code/vendor/utopia-php/database/Mongo.php", "4303")).is_some());
        assert!(diff(&vendored, &error("/usr/src/code/vendor/utopia-php/database/SQL.php", "")).is_some());
        assert!(diff(&error("/app/src/Values.php", "230"), &error("/app/src/Values.php", "231")).is_some());
    }

    #[test]
    fn reports_a_path_whose_key_holds_a_colon() {
        let path = diff_path(&json!({"x: y": 1}), &json!({"x: y": 2}));
        assert_eq!(path.as_deref(), Some("/x: y"));
        assert_eq!(diff_path(&json!(1), &json!(2)).as_deref(), Some("/"));
    }

    #[test]
    fn normalizes_namespaces_and_handles() {
        let v = normalize(&json!({"cxab:key": "cxab:v", "h": {"$handle": "h9"}}), "cxab");
        assert_eq!(v, json!({"${ns}:key": "${ns}:v", "h": {"$handle": "*"}}));
        let cut = normalize(&json!("LINE 1: ...005399p\".\"t\" WHERE"), "cx7005399p");
        assert_eq!(cut, json!("LINE 1: ...${ns}\".\"t\" WHERE"));
        let cut = normalize(&json!("LINE 1: ...p\".\"t\" WHERE ...p"), "cx7005399p");
        assert_eq!(cut, json!("LINE 1: ...${ns}\".\"t\" WHERE ...p"));
        let column = normalize(&json!("LINE 1: ...r\" NOT ILIKE 'x'"), "cx7005399r");
        assert_eq!(column, json!("LINE 1: ...r\" NOT ILIKE 'x'"));
    }

    #[test]
    fn sorts_rows() {
        let mut v = json!([{"k": "b"}, {"k": "a"}]);
        sort_rows(&mut v, &[String::new()]);
        assert_eq!(v, json!([{"k": "a"}, {"k": "b"}]));
    }

    #[test]
    fn masks_with_wildcards() {
        let mut v = json!({"items": [{"id": 1, "n": 2}, {"id": 3, "n": 4}]});
        mask(&mut v, &["/items/*/id".to_owned()]);
        assert_eq!(v, json!({"items": [{"id": "<masked>", "n": 2}, {"id": "<masked>", "n": 4}]}));
    }

    #[test]
    fn substitutes_refs_and_ns() {
        let b = HashMap::from([("l".to_owned(), json!({"$handle": "h1", "x": [5]}))]);
        let v = substitute(
            &json!({"a": {"$ref": "l"}, "k": "${ns}:1", "p": {"$ref": "l", "path": "/x/0"},
                "c": {"$concat": ["_", {"$ref": "l", "path": "/$handle"}, "_", {"$ref": "l", "path": "/x/0"}]}}),
            &b,
            "n1",
        )
        .unwrap();
        assert_eq!(v, json!({"a": {"$handle": "h1", "x": [5]}, "k": "n1:1", "p": 5, "c": "_h1_5"}));
    }
}
