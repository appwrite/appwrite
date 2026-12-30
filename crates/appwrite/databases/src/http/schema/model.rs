//! Public schema fields in Response\\Model order. Attribute models are selected by
//! type and format both for standalone reads and inside collections.

use appwrite_core::database::documents::Attributes;
use appwrite_core::database::filters::decode_format_options;
use appwrite_core::platform::ActionContext;
use appwrite_core::response::rules::{
    Content, Default::*, Model, Plain, Rule, array, key, optional, output, rule, unfiltered,
};
use appwrite_core::{Error, Result};
use utopia_database::value::{to_long, to_plain};
use utopia_database::{Collection, Database, Document, Value};

use crate::Api;
use crate::unported::Unported;

const fn string(name: &'static str) -> Rule {
    rule(name, "string", Str(""))
}
const CREATED: Rule = rule("$createdAt", "datetime", Str(""));
const UPDATED: Rule = rule("$updatedAt", "datetime", Str(""));
const ENABLED: Rule = rule("enabled", "boolean", Bool(true));

const DATABASE: Model = Model {
    kind: (),
    list_key: "databases",
    filter: unfiltered,
    rules: &[
        string("$id"),
        string("name"),
        string("description"),
        CREATED,
        UPDATED,
        ENABLED,
        rule("type", "string", Str("legacy")),
        optional(string("status")),
    ],
};

const COLLECTION: Model = Model {
    kind: (),
    list_key: "collections",
    filter: unfiltered,
    rules: &[
        string("$id"),
        CREATED,
        UPDATED,
        array(rule("$permissions", "string", List)),
        string("databaseId"),
        string("name"),
        string("description"),
        ENABLED,
    ],
};

const ATTRIBUTE: Model = Model {
    kind: (),
    list_key: "attributes",
    filter: unfiltered,
    rules: &[
        string("key"),
        string("description"),
        string("type"),
        string("status"),
        string("error"),
        rule("required", "boolean", Bool(false)),
        optional(rule("array", "boolean", Bool(false))),
        CREATED,
        UPDATED,
    ],
};

const fn index_rules(field: &'static str) -> [Rule; 11] {
    [
        string("$id"),
        CREATED,
        UPDATED,
        string("key"),
        string("description"),
        string("type"),
        string("status"),
        string("error"),
        array(rule(field, "string", List)),
        array(rule("lengths", "integer", List)),
        optional(array(rule("orders", "string", List))),
    ]
}

fn fields(api: Api) -> &'static str {
    match api {
        Api::Collections | Api::Documents | Api::Vectors => "attributes",
        Api::Tables => "columns",
    }
}

pub(super) fn database(doc: &Document) -> Result<Content> {
    output(&DATABASE, doc, false, &[])
}

pub(super) fn index(api: Api, doc: &Document) -> Result<Content> {
    const INDEX: Model = Model { kind: (), list_key: "indexes", rules: &index_rules("attributes"), filter: unfiltered };
    const COLUMN_INDEX: Model = Model {
        rules: &index_rules("columns"),
        filter: |doc| {
            doc.put("columns", Value::Array(doc.array("attributes")));
        },
        ..INDEX
    };
    output(if api == Api::Tables { &COLUMN_INDEX } else { &INDEX }, doc, false, &[])
}

pub(super) async fn collection(
    context: &mut ActionContext<'_>,
    db: &Database,
    api: Api,
    doc: &Document,
) -> Result<Content> {
    let mut out = unmeasured_collection(context, api, doc)?;
    let width = width(context, db, doc).await?;
    out.set(key("bytesMax"), Plain::Int(db.adapter().limits().document_size));
    out.set(key("bytesUsed"), Plain::Int(width));
    Ok(out)
}

/// The bytes a row of the collection takes (`getAttributeWidth()`).
pub(super) async fn width(context: &mut ActionContext<'_>, db: &Database, doc: &Document) -> Result<i64> {
    match Collection::from_document(doc) {
        Ok(collection) => measured(context, db, &collection).await,
        Err(_) => Err(context.refuse(Unported::SchemaModel)),
    }
}

/// [`width`] of a collection already read. The adapter measures on the last connection it used:
/// one that has used none waits for its first here.
pub(super) async fn measured(context: &mut ActionContext<'_>, db: &Database, collection: &Collection) -> Result<i64> {
    let adapter = db.adapter();
    if let Ok(width) = adapter.attribute_width(collection) {
        return Ok(width);
    }
    if let Some(connection) = adapter.connection() {
        connection.ping().await?;
    }
    adapter.attribute_width(collection).map_err(|_| context.refuse(Unported::SchemaModel))
}

/// A collection without `addRowBytesInfo()`, its bytes the model's defaults.
pub(super) fn unmeasured_collection(context: &mut ActionContext<'_>, api: Api, doc: &Document) -> Result<Content> {
    let attributes =
        doc.documents("attributes")?.into_iter().map(|item| attribute(context, api, item)).collect::<Result<_>>()?;
    described(api, doc, attributes)
}

/// The answer of a write, which hands nothing over: its attributes and `width` were shown
/// before the write.
pub(super) fn written_collection(db: &Database, api: Api, doc: &Document, width: Option<i64>) -> Result<Content> {
    let attributes =
        doc.documents("attributes")?.into_iter().map(|item| written_attribute(api, item)).collect::<Result<_>>()?;
    let mut out = described(api, doc, attributes)?;
    if let Some(width) = width {
        out.set(key("bytesMax"), Plain::Int(db.adapter().limits().document_size));
        out.set(key("bytesUsed"), Plain::Int(width));
    }
    Ok(out)
}

fn described(api: Api, doc: &Document, attributes: Vec<Content>) -> Result<Content> {
    let mut out = output(&COLLECTION, doc, false, &[])?;
    let security = if api == Api::Tables { "rowSecurity" } else { "documentSecurity" };
    out.set(key(security), Plain::Bool(doc.boolean("documentSecurity").unwrap_or(false)));
    let attributes = attributes.into_iter().map(Plain::Array).collect::<Vec<_>>();
    let indexes =
        doc.documents("indexes")?.iter().map(|item| index(api, item).map(Plain::Array)).collect::<Result<Vec<_>>>()?;
    out.set(key(fields(api)), Plain::Array(Content::from_list(attributes)));
    out.set(key("indexes"), Plain::Array(Content::from_list(indexes)));
    out.set(key("bytesMax"), Plain::Int(0));
    out.set(key("bytesUsed"), Plain::Int(0));
    if api == Api::Vectors {
        out.set(key("dimension"), Plain::Int(doc.get("dimension").map(to_long).unwrap_or_default()));
    }
    Ok(out)
}

pub(super) fn attribute(context: &mut ActionContext<'_>, api: Api, doc: Document) -> Result<Content> {
    shown(api, doc)?.ok_or_else(|| context.refuse(Unported::SchemaModel))
}

/// The attribute in the answer of a write, which hands nothing over: it was shown before the write.
pub(super) fn written_attribute(api: Api, doc: Document) -> Result<Content> {
    shown(api, doc)?.ok_or_else(|| Error::internal("The attribute changed while it was written."))
}

/// The attribute's model, or none for one this process does not show.
fn shown(api: Api, mut doc: Document) -> Result<Option<Content>> {
    decode_format_options(&mut doc);
    if doc.string("type").as_deref() == Some("biginteger") {
        doc.put("type", Value::from("bigint"));
    }
    let mut out = output(&ATTRIBUTE, &doc, false, &[])?;
    let kind = doc.string_or_empty("type");
    let format = doc.string_or_empty("format");
    let field = |name| doc.get(name).map(to_plain).unwrap_or(Plain::Null);
    match kind.as_str() {
        "relationship" => {
            let options = doc.array("options");
            for (name, default) in [
                ("relatedCollection", Null),
                ("relationType", Str("")),
                ("twoWay", Bool(false)),
                ("twoWayKey", Str("")),
                ("onDelete", Str("restrict")),
                ("side", Str("")),
            ] {
                let value = options
                    .get_str(name)
                    .or_else(|| doc.get(name))
                    .map(to_plain)
                    .unwrap_or_else(|| to_plain(&default.value()));
                let name = if name == "relatedCollection" && api == Api::Tables { "relatedTable" } else { name };
                out.set(key(name), value);
            }
            return Ok(Some(out));
        }
        "integer" | "bigint" | "double" | "float" => {
            out.set(key("min"), field("min"));
            out.set(key("max"), field("max"));
        }
        "string" if matches!(format.as_str(), "ip" | "url" | "email" | "enum") => {
            if format == "enum" {
                if !matches!(doc.get("elements"), Some(Value::Array(_))) {
                    return Ok(None);
                }
                out.set(key("elements"), field("elements"));
            }
            out.set(key("format"), field("format"));
        }
        "string" | "varchar" | "text" | "mediumtext" | "longtext" => {
            if matches!(kind.as_str(), "string" | "varchar") {
                out.set(key("size"), doc.get("size").map(to_plain).unwrap_or(Plain::Int(0)));
            }
            out.set(key("default"), field("default"));
            let encrypt = doc.strings("filters").iter().any(|f| f == "encrypt");
            out.set(key("encrypt"), Plain::Bool(encrypt));
            return Ok(Some(out));
        }
        "datetime" => {
            out.set(key("format"), doc.get("format").map(to_plain).unwrap_or_else(|| Plain::from("datetime")));
        }
        "boolean" | "point" | "linestring" | "polygon" => {}
        "object" if api == Api::Vectors => return Ok(Some(out)),
        "vector" if api == Api::Vectors => {
            out.set(key("size"), doc.get("size").map(to_plain).unwrap_or(Plain::Int(0)));
            return Ok(Some(out));
        }
        _ => return Ok(None),
    }
    out.set(key("default"), field("default"));
    Ok(Some(out))
}
