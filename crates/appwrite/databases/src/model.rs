//! The `document` and `row` response models (`Response\Model\Document` and `Model\Row`): any
//! attributes, as the document holds them, after `filter()`; their lists (`BaseList`: `total`,
//! then `documents` or `rows`); and the `V21` response filter, which formats before 1.9.0 read
//! `$sequence` as an integer.

use bytes::Bytes;
use http::StatusCode;
use php_std::json::Flags;
use utopia_database::value::{Ext, to_text};
use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::platform::Context;
use appwrite_core::response::Render;
use appwrite_core::{Error, Result};

use crate::Api;

/// `STORED_ATTRIBUTES`: what a document that is not stored (`$id` = `''`) does not answer with.
fn stored_attributes(api: Api) -> [&'static str; 7] {
    ["$id", "$sequence", api.context_attribute(), "$databaseId", "$createdAt", "$updatedAt", "$permissions"]
}

/// `LOCATION_ATTRIBUTES`: what an `Aggregate` row does not answer with.
fn location_attributes(api: Api) -> [&'static str; 2] {
    ["$databaseId", api.context_attribute()]
}

/// A row of results: a stored document, or an `Aggregate` (a row of an aggregation or of a
/// `distinct` read), which is not one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Document,
    Aggregate,
}

/// `filter()`: the internal attributes removed and the stored ones cast to strings, in the
/// document and in each related document nested in it.
pub(crate) fn filter(api: Api, document: &mut Document, kind: Kind) {
    document.remove("$collection");
    document.remove("$tenant");
    if matches!(document.raw("$id"), Some(Value::Str(id)) if id.is_empty()) {
        for attribute in stored_attributes(api) {
            document.remove(attribute);
        }
    } else if kind == Kind::Aggregate {
        for attribute in location_attributes(api) {
            document.remove(attribute);
        }
    } else if !document.is_empty() {
        for attribute in ["$sequence", "$createdAt", "$updatedAt"] {
            let value = document.get(attribute);
            if matches!(value, Some(Value::Str(s)) if s.as_str().is_some()) {
                continue;
            }
            let text = value.map(to_text).unwrap_or_default();
            document.put(attribute, Value::from(text.as_str()));
        }
    }
    document.as_array_mut().for_each_value_mut(|value| match value {
        Value::Array(items) => items.for_each_value_mut(|item| {
            if let Value::Ext(Ext::Document(related)) = item {
                filter(api, related, Kind::Document);
            }
        }),
        Value::Ext(Ext::Document(related)) => filter(api, related, Kind::Document),
        _ => {}
    });
}

/// `V21::castSequence()`: `$sequence` as an integer (`0` when it is not numeric), in the
/// document and in each document nested in it.
fn cast_sequence(content: &mut php_std::Array) {
    let key = php_std::types::ArrayKey::normalize(php_std::Str::from("$sequence"));
    if let Some(sequence) = content.get_mut(&key)
        && !matches!(sequence, php_std::Value::Null)
    {
        *sequence = php_std::Value::Int(match sequence {
            php_std::Value::Int(i) => *i,
            php_std::Value::Str(s) if php_std::value::numeric_bytes_ex(s.as_bytes()).is_some() => {
                php_std::format::str_to_int(s.as_bytes())
            }
            php_std::Value::Float(f) => php_std::format::dval_to_lval(*f),
            php_std::Value::Bool(b) => i64::from(*b),
            _ => 0,
        });
    }
    let identified =
        |array: &php_std::Array| array.get_str("$id").is_some_and(|id| !matches!(id, php_std::Value::Null));
    content.for_each_value_mut(|value| {
        let php_std::Value::Array(value) = value else {
            return;
        };
        if identified(value) {
            cast_sequence(value);
            return;
        }
        value.for_each_value_mut(|item| {
            if let php_std::Value::Array(item) = item
                && identified(item)
            {
                cast_sequence(item);
            }
        });
    });
}

/// `output($document, MODEL_DOCUMENT | MODEL_ROW)`: the filtered document, copied as an array.
fn content(api: Api, mut document: Document, kind: Kind) -> php_std::Array {
    filter(api, &mut document, kind);
    document.plain_copy()
}

/// The document as `$response->dynamic($document, MODEL_DOCUMENT | MODEL_ROW)` answers with it:
/// filtered, copied as an array, through the client's format filters, then `{}` when nothing is
/// left.
pub(crate) fn document(context: &Context, api: Api, document: Document) -> Result<Response> {
    render_document(context.render(), api, document)
}

pub(crate) fn render_document(render: Render, api: Api, document: Document) -> Result<Response> {
    let mut content = content(api, document, Kind::Document);
    if render.before(1, 9, 0) {
        cast_sequence(&mut content);
    }
    json(&content)
}

/// A stored write returns the same JSON it gives to events, except that
/// older clients receive integer sequences and an empty response is an
/// object while its event is an array.
pub(crate) fn written(context: &Context, api: Api, document: Document) -> Result<(Response, Bytes)> {
    render_written(context.render(), api, document)
}

pub(crate) fn render_written(render: Render, api: Api, document: Document) -> Result<(Response, Bytes)> {
    let content = content(api, document, Kind::Document);
    if render.before(1, 9, 0) {
        let mut legacy = content.clone();
        cast_sequence(&mut legacy);
        return Ok((json(&legacy)?, event_bytes(content)));
    }
    let body = json_body(&content)?;
    let event = if content.is_empty() { Bytes::from_static(b"[]") } else { body.clone() };
    Ok((Response::json_bytes(StatusCode::OK, body), event))
}

/// The document as `$response->output($document, MODEL_DOCUMENT | MODEL_ROW)` gives it to an
/// event (`setPayload()`): filtered, copied as an array, in the latest format.
pub(crate) fn payload(api: Api, document: Document) -> Bytes {
    event_bytes(content(api, document, Kind::Document))
}

fn event_bytes(content: php_std::Array) -> Bytes {
    Bytes::from(
        php_std::json::encode(&php_std::Value::Array(content), Flags::UNESCAPED_UNICODE, php_std::json::DEFAULT_DEPTH)
            .unwrap_or_else(|_| "[]".to_owned()),
    )
}

/// The list as `$response->dynamic(new Document(['total' => $total, <group> => $documents]),
/// MODEL_DOCUMENT_LIST | MODEL_ROW_LIST)` answers with it: `total`, then each document as
/// [`document`] renders it, through the client's format filters (`V21::handleList()`).
pub(crate) fn list(render: Render, api: Api, total: i64, documents: Vec<Document>, kind: Kind) -> Result<Response> {
    let cast = render.before(1, 9, 0);
    let body = list_body(api, total, documents, kind, cast).map_err(unencodable)?;
    Ok(Response::json_bytes(StatusCode::OK, Bytes::from(body)))
}

/// The JSON of [`list`], written one document at a time: each is converted and encoded on its
/// own and dropped before the next, and the body is allocated once at its final size. The
/// bytes are those of encoding the whole list as one array.
fn list_body(
    api: Api,
    total: i64,
    documents: Vec<Document>,
    kind: Kind,
    cast: bool,
) -> std::result::Result<Vec<u8>, php_std::json::Error> {
    let mut items = Vec::with_capacity(documents.len());
    let mut scratch = Vec::new();
    for document in documents {
        let mut content = content(api, document, kind);
        if cast {
            cast_sequence(&mut content);
        }
        scratch.clear();
        // Each document is two levels down: in the list, in the `{"total", <group>}` object.
        php_std::json::encode_into(
            &mut scratch,
            &php_std::Value::Array(content),
            Flags::UNESCAPED_UNICODE,
            php_std::json::DEFAULT_DEPTH,
            2,
        )?;
        items.push(scratch.as_slice().to_vec());
    }
    let mut head = b"{".to_vec();
    php_std::json::push_string(&mut head, b"total");
    head.push(b':');
    php_std::json::push_int(&mut head, total);
    head.push(b',');
    php_std::json::push_string(&mut head, api.sdk_group().as_bytes());
    head.extend_from_slice(b":[");
    let size = head.len() + items.iter().map(|item| item.len() + 1).sum::<usize>() + 2;
    let mut body = Vec::with_capacity(size);
    body.extend_from_slice(&head);
    for (i, item) in items.into_iter().enumerate() {
        if i > 0 {
            body.push(b',');
        }
        body.extend_from_slice(&item);
    }
    body.extend_from_slice(b"]}");
    Ok(body)
}

/// The `JsonException` of a content `json_encode()` refuses.
fn unencodable(error: php_std::json::Error) -> Error {
    Error::internal(format!("Failed to encode the response: {}", error.message()))
}

/// `json()`: `json_encode($content, JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR)`, `{}` for an
/// empty array.
pub(crate) fn json(content: &php_std::Array) -> Result<Response> {
    Ok(Response::json_bytes(StatusCode::OK, json_body(content)?))
}

fn json_body(content: &php_std::Array) -> Result<Bytes> {
    let body = if content.is_empty() {
        "{}".to_owned()
    } else {
        let value: php_std::Value = php_std::Value::Array(content.clone());
        let mut body = php_std::json::encode(&value, Flags::UNESCAPED_UNICODE, php_std::json::DEFAULT_DEPTH)
            .map_err(unencodable)?;
        // The body is held until the client has read it: not the encoder's spare capacity too.
        body.shrink_to_fit();
        body
    };
    Ok(Bytes::from(body))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(document: &Document) -> Vec<String> {
        document
            .keys()
            .map(|key| match key {
                php_std::types::KeyRef::Str(key) => String::from_utf8_lossy(key).into_owned(),
                php_std::types::KeyRef::Int(key) => key.to_string(),
            })
            .collect()
    }

    fn document(pairs: &[(&str, Value)]) -> Document {
        let mut document = Document::default();
        for (key, value) in pairs {
            document.put(*key, value.clone());
        }
        document
    }

    #[test]
    fn stored_attributes_become_text_and_internal_ones_go() {
        let mut doc = document(&[
            ("$id", Value::from("d1")),
            ("$sequence", Value::Int(7)),
            ("$collection", Value::from("database_1_collection_2")),
            ("$tenant", Value::Int(3)),
            ("$createdAt", Value::from("2026-01-01T00:00:00.000+00:00")),
            ("title", Value::from("a")),
        ]);
        filter(Api::Collections, &mut doc, Kind::Document);
        let keys = keys(&doc);
        assert_eq!(keys, ["$id", "$sequence", "$createdAt", "title", "$updatedAt"]);
        assert_eq!(doc.get("$sequence"), Some(&Value::from("7")));
        assert_eq!(doc.get("$updatedAt"), Some(&Value::from("")));
    }

    #[test]
    fn an_unstored_document_loses_its_stored_attributes() {
        let mut doc = document(&[
            ("$id", Value::from("")),
            ("$tableId", Value::from("t")),
            ("$collectionId", Value::from("c")),
            ("count", Value::Int(2)),
        ]);
        filter(Api::Tables, &mut doc, Kind::Document);
        let keys = keys(&doc);
        assert_eq!(keys, ["$collectionId", "count"]);
    }

    #[test]
    fn an_aggregate_loses_its_location_and_keeps_its_values() {
        let mut doc = document(&[
            ("$databaseId", Value::from("d")),
            ("$tableId", Value::from("t")),
            ("$sequence", Value::Int(3)),
            ("count", Value::Int(2)),
        ]);
        filter(Api::Tables, &mut doc, Kind::Aggregate);
        assert_eq!(keys(&doc), ["$sequence", "count"]);
        assert_eq!(doc.get("$sequence"), Some(&Value::Int(3)));
    }

    #[test]
    fn related_documents_are_filtered_too() {
        let related = document(&[("$id", Value::from("r")), ("$sequence", Value::Int(2))]);
        let mut doc = document(&[
            ("$id", Value::from("d")),
            ("one", Value::Ext(Ext::Document(Box::new(related.clone())))),
            ("many", Value::Array([(0.into(), Value::Ext(Ext::Document(Box::new(related))))].into_iter().collect())),
        ]);
        filter(Api::Collections, &mut doc, Kind::Document);
        let Some(Value::Ext(Ext::Document(one))) = doc.get("one") else { panic!() };
        assert_eq!(one.get("$sequence"), Some(&Value::from("2")));
        let Some(Value::Array(many)) = doc.get("many") else { panic!() };
        let Some(Value::Ext(Ext::Document(first))) = many.values().next() else { panic!() };
        assert_eq!(first.get("$createdAt"), Some(&Value::from("")));
    }

    /// The list as it was encoded before [`list_body`]: one array, encoded whole.
    fn whole(api: Api, total: i64, documents: Vec<Document>, kind: Kind, cast: bool) -> Vec<u8> {
        let items = documents.into_iter().map(|document| {
            let mut content = content(api, document, kind);
            if cast {
                cast_sequence(&mut content);
            }
            php_std::Value::Array(content)
        });
        let mut list = php_std::Array::new();
        list.set(php_std::types::ArrayKey::from("total"), php_std::Value::Int(total));
        list.set(
            php_std::types::ArrayKey::from(api.sdk_group()),
            php_std::Value::Array(php_std::Array::from_list(items.collect())),
        );
        php_std::json::encode(&php_std::Value::Array(list), Flags::UNESCAPED_UNICODE, php_std::json::DEFAULT_DEPTH)
            .map(String::into_bytes)
            .unwrap_or_else(|_| b"{}".to_vec())
    }

    fn nested(levels: usize) -> Value {
        let mut value = Value::from("x");
        for _ in 0..levels {
            value = utopia_database::value::list([value]);
        }
        value
    }

    #[test]
    fn a_list_is_written_as_the_whole_list_encodes() {
        let related = document(&[("$id", Value::from("r")), ("$sequence", Value::Int(2)), ("n", Value::Float(0.1))]);
        let rich = document(&[
            ("$id", Value::from("d1")),
            ("$sequence", Value::Int(7)),
            ("$createdAt", Value::from("2026-01-01T00:00:00.000+00:00")),
            ("title", Value::from("héllo \"wörld\" / \u{2028} <tag>")),
            ("score", Value::Float(1.5e-7)),
            ("big", Value::Float(1e20)),
            ("none", Value::Null),
            ("flag", Value::Bool(false)),
            ("tags", utopia_database::value::list([Value::from("a"), Value::Int(3)])),
            ("empty", utopia_database::value::list([])),
            ("one", Value::Ext(Ext::Document(Box::new(related)))),
        ]);
        let plain = document(&[("$id", Value::from("d2")), ("$sequence", Value::from("8"))]);
        let unstored = document(&[("$id", Value::from("")), ("count", Value::Int(4))]);
        let invalid =
            document(&[("$id", Value::from("d3")), ("bad", Value::Str(php_std::Str::from(&b"\xff\xfe"[..])))]);
        let infinite = document(&[("$id", Value::from("d4")), ("n", Value::Float(f64::INFINITY))]);
        // 512 levels encode; one more does not. The list and its wrapper are two of them, the
        // document a third.
        let deep_ok = document(&[("$id", Value::from("d5")), ("v", nested(509))]);
        let deep_bad = document(&[("$id", Value::from("d6")), ("v", nested(510))]);

        let cases: Vec<(Vec<Document>, Kind)> = vec![
            (vec![], Kind::Document),
            (vec![rich.clone(), plain.clone()], Kind::Document),
            (vec![unstored.clone(), plain.clone()], Kind::Document),
            (vec![rich.clone(), unstored], Kind::Aggregate),
            (vec![plain.clone(), invalid], Kind::Document),
            (vec![infinite, plain.clone()], Kind::Document),
            (vec![deep_ok.clone()], Kind::Document),
            (vec![plain, deep_bad.clone()], Kind::Document),
        ];
        for (documents, kind) in cases {
            for api in [Api::Collections, Api::Tables] {
                for cast in [false, true] {
                    let expected = whole(api, 42, documents.clone(), kind, cast);
                    let written = list_body(api, 42, documents.clone(), kind, cast).unwrap_or_else(|_| b"{}".to_vec());
                    assert_eq!(String::from_utf8_lossy(&written), String::from_utf8_lossy(&expected));
                }
            }
        }
        assert_ne!(whole(Api::Tables, 1, vec![deep_ok], Kind::Document, false), b"{}");
        assert_eq!(whole(Api::Tables, 1, vec![deep_bad], Kind::Document, false), b"{}");
        let expected = whole(Api::Collections, 0, vec![], Kind::Document, false);
        assert_eq!(expected, br#"{"total":0,"documents":[]}"#);
    }

    #[test]
    fn v21_reads_the_sequence_as_an_integer() {
        let json = br#"{"$id":"d","$sequence":"12","n":{"$id":"r","$sequence":"x"},"l":[{"$id":"q","$sequence":"3"}],"s":"4"}"#;
        let php_std::Value::Array(mut content) = php_std::json::decode(json, Some(true), 512, Flags::NONE).unwrap()
        else {
            panic!()
        };
        cast_sequence(&mut content);
        let out = php_std::json::encode(&php_std::Value::Array(content), Flags::NONE, 512).unwrap();
        assert_eq!(
            out,
            r#"{"$id":"d","$sequence":12,"n":{"$id":"r","$sequence":0},"l":[{"$id":"q","$sequence":3}],"s":"4"}"#
        );
    }
}
