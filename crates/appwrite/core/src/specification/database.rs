//! Database SDK contracts. Both APIs share field rules while keeping their published terminology,
//! type names, examples and discriminator order.
use super::{Model, Models};
use serde_json::{Value, json};
const DATETIME: &str = "2020-10-15T06:38:00.000+00:00";

#[derive(Clone, Copy)]
enum Layout {
    Collections,
    Tables,
}

impl Layout {
    fn choose<T>(self, collection: T, table: T) -> T {
        match self {
            Self::Collections => collection,
            Self::Tables => table,
        }
    }
    fn members(self) -> Value {
        // Broad string conditions follow the more specific string formats.
        let prefix = self.choose("attribute", "column");
        [
            "Boolean",
            "Bigint",
            "Integer",
            "Float",
            "Email",
            "Enum",
            "Url",
            "Ip",
            "Datetime",
            "Relationship",
            "Point",
            "Line",
            "Polygon",
            "Varchar",
            "Text",
            "Mediumtext",
            "Longtext",
            "String",
        ]
        .into_iter()
        .map(|suffix| Value::String(format!("{prefix}{suffix}")))
        .collect()
    }
}

fn database() -> Model {
    let mut model = Model::named("Database");
    model.required("$id", "string", "Database ID.", "", "5e5ea5c16897e");
    model.required("name", "string", "Database name.", "", "My Database");
    model.required(
        "description",
        "string",
        "Optional description for the database.",
        "",
        "Customer orders and invoices.",
    );
    model.required("$createdAt", "datetime", "Database creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Database update date in ISO 8601 format.", "", DATETIME);
    model.required("enabled","boolean","If database is enabled. Can be 'enabled' or 'disabled'. When disabled, the database is inaccessible to users, but remains accessible to Server SDKs using API keys.",true,false);
    model.required("type", "enum", "Database type.", "legacy", "legacy");
    model.rules["type"]["enum"] = json!(["legacy", "tablesdb", "documentsdb", "vectorsdb"]);
    model.optional(
        "status",
        "enum",
        "Database status. Possible values: `provisioning`, `ready` or `failed`",
        "ready",
        "ready",
    );
    model.rules["status"]["enum"] = json!(["provisioning", "ready", "failed"]);
    model.rules["status"]["enumSDKName"] = json!("DatabaseStatus");
    model
}

fn embedding() -> Model {
    let mut model = Model::named("Embedding");
    model.required("model", "string", "Embedding model used to generate embeddings.", "", "nomic-embed-text");
    model.required("dimension", "integer", "Number of dimensions for each embedding vector.", 0, 768);
    model.required(
        "embedding",
        "double",
        "Embedding vector values. If an error occurs, this will be an empty array.",
        json!([]),
        json!([0.01, 0.02, 0.03]),
    );
    model.rules["embedding"]["array"] = json!(true);
    model.required(
        "error",
        "string",
        "Error message if embedding generation fails. Empty string if no error.",
        "",
        "Error message",
    );
    model
}

fn container(layout: Layout) -> Model {
    let mut model = Model::named(layout.choose("Collection", "Table"));
    model.required("$id", "string", layout.choose("Collection ID.", "Table ID."), "", "5e5ea5c16897e");
    model.required(
        "$createdAt",
        "datetime",
        layout.choose("Collection creation date in ISO 8601 format.", "Table creation date in ISO 8601 format."),
        "",
        DATETIME,
    );
    model.required(
        "$updatedAt",
        "datetime",
        layout.choose("Collection update date in ISO 8601 format.", "Table update date in ISO 8601 format."),
        "",
        DATETIME,
    );
    model.required(
        "$permissions",
        "string",
        layout.choose(
            "Collection permissions. [Learn more about permissions](https://appwrite.io/docs/permissions).",
            "Table permissions. [Learn more about permissions](https://appwrite.io/docs/permissions).",
        ),
        "",
        json!(["read(\"any\")"]),
    );
    model.rules["$permissions"]["array"] = json!(true);
    model.required("databaseId", "string", "Database ID.", "", "5e5ea5c16897e");
    model.required(
        "name",
        "string",
        layout.choose("Collection name.", "Table name."),
        "",
        layout.choose("My Collection", "My Table"),
    );
    model.required(
        "description",
        "string",
        layout.choose("Optional description for the collection.", "Optional description for the table."),
        "",
        "Movies available in the catalog.",
    );
    model.required("enabled","boolean",layout.choose("Collection enabled. Can be 'enabled' or 'disabled'. When disabled, the collection is inaccessible to users, but remains accessible to Server SDKs using API keys.", "Table enabled. Can be 'enabled' or 'disabled'. When disabled, the table is inaccessible to users, but remains accessible to Server SDKs using API keys."),true,false);
    model.required(layout.choose("documentSecurity", "rowSecurity"),"boolean",layout.choose("Whether document-level permissions are enabled. [Learn more about permissions](https://appwrite.io/docs/permissions).", "Whether row-level permissions are enabled. [Learn more about permissions](https://appwrite.io/docs/permissions)."),false,true);
    model.required(
        layout.choose("attributes", "columns"),
        layout.members(),
        layout.choose("Collection attributes.", "Table columns."),
        json!([]),
        json!({}),
    );
    model.rules[layout.choose("attributes", "columns")]["array"] = json!(true);
    model.required(
        "indexes",
        layout.choose("index", "columnIndex"),
        layout.choose("Collection indexes.", "Table indexes."),
        json!([]),
        json!({}),
    );
    model.rules["indexes"]["array"] = json!(true);
    model.required(
        "bytesMax",
        "integer",
        layout.choose(
            "Maximum document size in bytes. Returns 0 when no limit applies.",
            "Maximum row size in bytes. Returns 0 when no limit applies.",
        ),
        0,
        65535,
    );
    model.required(
        "bytesUsed",
        "integer",
        layout.choose(
            "Currently used document size in bytes based on defined attributes.",
            "Currently used row size in bytes based on defined columns.",
        ),
        0,
        1500,
    );
    model
}

fn field_list(layout: Layout) -> Model {
    let mut model = Model::named(layout.choose("Attributes List", "Columns List"));
    model.required(
        "total",
        "integer",
        layout.choose(
            "Total number of attributes in the given collection.",
            "Total number of columns in the given table.",
        ),
        0,
        5,
    );
    model.required(
        layout.choose("attributes", "columns"),
        layout.members(),
        layout.choose("List of attributes.", "List of columns."),
        json!([]),
        "",
    );
    model.rules[layout.choose("attributes", "columns")]["array"] = json!(true);
    model
}

fn index(layout: Layout) -> Model {
    let mut model = Model::named("Index");
    model.required("$id", "string", "Index ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Index creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Index update date in ISO 8601 format.", "", DATETIME);
    model.required("key", "string", layout.choose("Index key.", "Index Key."), "", "index1");
    model.required("description", "string", "Optional description for the index.", "", "Speeds up lookups by email.");
    model.required("type", "string", "Index type.", "", "primary");
    model.required(
        "status",
        layout.choose("enum", "string"),
        "Index status. Possible values: `available`, `processing`, `deleting`, `stuck`, or `failed`",
        "",
        "available",
    );
    if matches!(layout, Layout::Collections) {
        model.rules["status"]["enum"] = json!(["available", "processing", "deleting", "stuck", "failed"]);
    }
    model.required(
        "error",
        "string",
        "Error message. Displays error generated on failure of creating or deleting an index.",
        "",
        "string",
    );
    model.required(
        layout.choose("attributes", "columns"),
        "string",
        layout.choose("Index attributes.", "Index columns."),
        json!([]),
        json!([]),
    );
    model.rules[layout.choose("attributes", "columns")]["array"] = json!(true);
    model.required(
        "lengths",
        "integer",
        layout.choose("Index attributes length.", "Index columns length."),
        json!([]),
        json!([]),
    );
    model.rules["lengths"]["array"] = json!(true);
    model.optional("orders", "string", "Index orders.", json!([]), json!([]));
    model.rules["orders"]["array"] = json!(true);
    model
}

fn record(layout: Layout) -> Model {
    let mut model = Model::named(layout.choose("Document", "Row"));
    model.additional_properties = true;
    if matches!(layout, Layout::Collections) {
        model.sample.extend([
            ("username".into(), "john.doe".into()),
            ("email".into(), "john.doe@example.com".into()),
            ("fullName".into(), "John Doe".into()),
            ("age".into(), 30.into()),
            ("isAdmin".into(), false.into()),
        ]);
    }
    model.required("$id", "string", layout.choose("Document ID.", "Row ID."), "", "5e5ea5c16897e");
    model.required("$sequence", "id", layout.choose("Document sequence ID.", "Row sequence ID."), "", "1");
    model.rules["$sequence"]["readOnly"] = json!(true);
    model.required(
        layout.choose("$collectionId", "$tableId"),
        "string",
        layout.choose("Collection ID.", "Table ID."),
        "",
        "5e5ea5c15117e",
    );
    model.rules[layout.choose("$collectionId", "$tableId")]["readOnly"] = json!(true);
    model.required("$databaseId", "string", "Database ID.", "", "5e5ea5c15117e");
    model.rules["$databaseId"]["readOnly"] = json!(true);
    model.required(
        "$createdAt",
        "datetime",
        layout.choose("Document creation date in ISO 8601 format.", "Row creation date in ISO 8601 format."),
        "",
        DATETIME,
    );
    model.required(
        "$updatedAt",
        "datetime",
        layout.choose("Document update date in ISO 8601 format.", "Row update date in ISO 8601 format."),
        "",
        DATETIME,
    );
    model.required(
        "$permissions",
        "string",
        layout.choose(
            "Document permissions. [Learn more about permissions](https://appwrite.io/docs/permissions).",
            "Row permissions. [Learn more about permissions](https://appwrite.io/docs/permissions).",
        ),
        "",
        json!(["read(\"any\")"]),
    );
    model.rules["$permissions"]["array"] = json!(true);
    model
}

fn vector_collection() -> Model {
    let mut model = container(Layout::Collections);
    model.name = "VectorsDB Collection".into();
    model.rules["attributes"]["type"] = json!(["attributeObject", "attributeVector"]);
    model.required("dimension", "integer", "Embedding dimension.", 0, 1536);
    model
}

fn field(layout: Layout, title: &str, key_example: &str, type_example: &str) -> Model {
    let mut model = Model::named(title);
    model.required("key", "string", layout.choose("Attribute Key.", "Column Key."), "", key_example);
    model.required(
        "description",
        "string",
        layout.choose("Optional description for the attribute.", "Optional description for the column."),
        "",
        "Name shown on the public profile.",
    );
    model.required("type", "string", layout.choose("Attribute type.", "Column type."), "", type_example);
    model.required(
        "status",
        "enum",
        layout.choose(
            "Attribute status. Possible values: `available`, `processing`, `deleting`, `stuck`, or `failed`",
            "Column status. Possible values: `available`, `processing`, `deleting`, `stuck`, or `failed`",
        ),
        "",
        "available",
    );
    model.rules["status"]["enum"] = json!(["available", "processing", "deleting", "stuck", "failed"]);
    model.rules["status"]["enumSDKName"] = json!(layout.choose("AttributeStatus", "ColumnStatus"));
    model.required(
        "error",
        "string",
        layout.choose(
            "Error message. Displays error generated on failure of creating or deleting an attribute.",
            "Error message. Displays error generated on failure of creating or deleting an column.",
        ),
        "",
        "string",
    );
    model.required("required", "boolean", layout.choose("Is attribute required?", "Is column required?"), false, true);
    model.optional("array", "boolean", layout.choose("Is attribute an array?", "Is column an array?"), false, false);
    model.required(
        "$createdAt",
        "datetime",
        layout.choose("Attribute creation date in ISO 8601 format.", "Column creation date in ISO 8601 format."),
        "",
        DATETIME,
    );
    model.required(
        "$updatedAt",
        "datetime",
        layout.choose("Attribute update date in ISO 8601 format.", "Column update date in ISO 8601 format."),
        "",
        DATETIME,
    );
    model
}

fn register_fields(models: &mut Models, layout: Layout) {
    let prefix = layout.choose("attribute", "column");
    let title = layout.choose("Attribute", "Column");
    models.insert(prefix.into(), field(layout, title, "fullName", "string"));
    models.insert(format!("{prefix}List"), field_list(layout));
    let default_description = layout.choose(
        "Default value for attribute when not provided. Cannot be set when attribute is required.",
        "Default value for column when not provided. Cannot be set when column is required.",
    );
    let text_model = |suffix: &str, kind: &str, sized: bool| {
        let mut model = field(layout, &format!("{title}{suffix}"), "fullName", "string");
        model.conditions.insert("type".into(), kind.into());
        if sized {
            model.required("size", "integer", layout.choose("Attribute size.", "Column size."), 0, 128);
        }
        model.optional("default", "string", default_description, Value::Null, "default");
        model.optional(
            "encrypt",
            "boolean",
            layout.choose(
                "Defines whether this attribute is encrypted or not.",
                "Defines whether this column is encrypted or not.",
            ),
            false,
            false,
        );
        model
    };
    models.insert(format!("{prefix}String"), text_model("String", "string", true));
    for (suffix, kind) in [("Integer", "integer"), ("BigInt", "bigint")] {
        let mut model = field(layout, &format!("{title}{suffix}"), "count", kind);
        model.conditions.insert("type".into(), kind.into());
        model.optional("min", "integer", "Minimum value to enforce for new documents.", Value::Null, 1);
        model.rules["min"]["format"] = json!("int64");
        model.optional("max", "integer", "Maximum value to enforce for new documents.", Value::Null, 10);
        model.rules["max"]["format"] = json!("int64");
        model.optional("default", "integer", default_description, Value::Null, 10);
        if kind == "bigint" {
            model.rules["default"]["format"] = json!("int64");
        }
        let key = if kind == "bigint" { "Bigint" } else { "Integer" };
        models.insert(format!("{prefix}{key}"), model);
    }
    let mut model = field(layout, &format!("{title}Float"), "percentageCompleted", "double");
    model.conditions.insert("type".into(), json!("double"));
    model.optional("min", "double", "Minimum value to enforce for new documents.", Value::Null, 1.5);
    model.optional("max", "double", "Maximum value to enforce for new documents.", Value::Null, 10.5);
    model.optional("default", "double", default_description, Value::Null, 2.5);
    models.insert(format!("{prefix}Float"), model);
    let mut model = field(layout, &format!("{title}Boolean"), "isEnabled", "boolean");
    model.conditions.insert("type".into(), json!("boolean"));
    model.optional("default", "boolean", default_description, Value::Null, false);
    models.insert(format!("{prefix}Boolean"), model);
    let mut model = field(layout, &format!("{title}Email"), "userEmail", "string");
    model.conditions.insert("type".into(), json!("string"));
    model.conditions.insert("format".into(), json!("email"));
    model.required("format", "string", "String format.", "email", "email");
    model.optional("default", "string", default_description, Value::Null, "default@example.com");
    models.insert(format!("{prefix}Email"), model);
    let mut model = field(layout, &format!("{title}Enum"), "status", "string");
    model.conditions.insert("type".into(), json!("string"));
    model.conditions.insert("format".into(), json!("enum"));
    model.required("elements", "string", "Array of elements in enumerated type.", Value::Null, "element");
    model.rules["elements"]["array"] = json!(true);
    model.required("format", "string", "String format.", "enum", "enum");
    model.optional("default", "string", default_description, Value::Null, "element");
    models.insert(format!("{prefix}Enum"), model);
    let mut model = field(layout, &format!("{title}IP"), "ipAddress", "string");
    model.conditions.insert("type".into(), json!("string"));
    model.conditions.insert("format".into(), json!("ip"));
    model.required("format", "string", "String format.", "ip", "ip");
    model.optional("default", "string", default_description, Value::Null, "192.0.2.0");
    models.insert(format!("{prefix}Ip"), model);
    let mut model = field(layout, &format!("{title}URL"), "githubUrl", "string");
    model.conditions.insert("type".into(), json!("string"));
    model.conditions.insert("format".into(), json!("url"));
    model.required("format", "string", "String format.", "url", "url");
    model.optional(
        "default",
        "string",
        default_description,
        Value::Null,
        layout.choose("http://example.com", "https://example.com"),
    );
    models.insert(format!("{prefix}Url"), model);
    let mut model = field(layout, &format!("{title}Datetime"), "birthDay", "datetime");
    model.conditions.insert("type".into(), json!("datetime"));
    model.required("format", "datetime", "ISO 8601 format.", "datetime", "datetime");
    model.optional(
        "default",
        "string",
        layout.choose(
            "Default value for attribute when not provided. Only null is optional",
            "Default value for column when not provided. Only null is optional",
        ),
        Value::Null,
        DATETIME,
    );
    models.insert(format!("{prefix}Datetime"), model);
    let mut model = field(layout, &format!("{title}Relationship"), "fullName", "string");
    model.conditions.insert("type".into(), json!("relationship"));
    model.required(
        layout.choose("relatedCollection", "relatedTable"),
        "string",
        layout.choose("The ID of the related collection.", "The ID of the related table."),
        Value::Null,
        layout.choose("collection", "table"),
    );
    model.required(
        "relationType",
        "string",
        "The type of the relationship.",
        "",
        "oneToOne|oneToMany|manyToOne|manyToMany",
    );
    model.required("twoWay", "boolean", "Is the relationship two-way?", false, false);
    model.required("twoWayKey", "string", "The key of the two-way relationship.", "", "string");
    model.required(
        "onDelete",
        "string",
        "How deleting the parent document will propagate to child documents.",
        "restrict",
        "restrict|cascade|setNull",
    );
    model.required(
        "side",
        "string",
        "Whether this is the parent or child side of the relationship",
        "",
        "parent|child",
    );
    models.insert(format!("{prefix}Relationship"), model);
    let mut model = field(layout, &format!("{title}Point"), "fullName", "string");
    model.conditions.insert("type".into(), json!("point"));
    model.optional("default", "array", default_description, Value::Null, json!([0, 0]));
    models.insert(format!("{prefix}Point"), model);
    let mut model = field(layout, &format!("{title}Line"), "fullName", "string");
    model.conditions.insert("type".into(), json!("linestring"));
    model.optional("default", "array", default_description, Value::Null, json!([[0, 0], [1, 1]]));
    models.insert(format!("{prefix}Line"), model);
    let mut model = field(layout, &format!("{title}Polygon"), "fullName", "string");
    model.conditions.insert("type".into(), json!("polygon"));
    model.optional(
        "default",
        "array",
        default_description,
        Value::Null,
        json!([[[0, 0], [0, 10]], [[10, 10], [0, 0]]]),
    );
    models.insert(format!("{prefix}Polygon"), model);
    for (suffix, kind) in
        [("Varchar", "varchar"), ("Text", "text"), ("Mediumtext", "mediumtext"), ("Longtext", "longtext")]
    {
        models.insert(format!("{prefix}{suffix}"), text_model(suffix, kind, kind == "varchar"));
    }
}

/// Register the database models in the order expected by SDK generators.
pub fn register_database_models(models: &mut Models) {
    models.insert("database".into(), database());
    models.insert("embedding".into(), embedding());
    models.insert("collection".into(), container(Layout::Collections));
    register_fields(models, Layout::Collections);
    models.insert("vectorsdbCollection".into(), vector_collection());
    let mut object = field(Layout::Collections, "AttributeObject", "fullName", "string");
    object.conditions.insert("type".into(), "object".into());
    models.insert("attributeObject".into(), object);
    let mut model = field(Layout::Collections, "AttributeVector", "fullName", "string");
    model.conditions.insert("type".into(), "vector".into());
    model.required("size", "integer", "Vector dimensions.", 0, 1536);
    models.insert("attributeVector".into(), model);
    models.insert("table".into(), container(Layout::Tables));
    register_fields(models, Layout::Tables);
    models.insert("index".into(), index(Layout::Collections));
    models.insert("columnIndex".into(), index(Layout::Tables));
    models.insert("row".into(), record(Layout::Tables));
    models.insert("document".into(), record(Layout::Collections));
}

#[test]
fn containers_and_field_lists_use_the_same_ordered_variants() {
    let mut models = Models::new();
    register_database_models(&mut models);
    for (container, list, key, prefix) in
        [("collection", "attributeList", "attributes", "attribute"), ("table", "columnList", "columns", "column")]
    {
        let variants = &models[container].rules[key]["type"];
        assert_eq!(variants, &models[list].rules[key]["type"]);
        let variants = variants.as_array().unwrap();
        assert_eq!(variants.last().unwrap(), &format!("{prefix}String"));
        for variant in variants {
            let name = variant.as_str().unwrap();
            assert!(name.starts_with(prefix) && models.contains_key(name), "{name}");
        }
    }
    assert_eq!(
        models["vectorsdbCollection"].rules["attributes"]["type"],
        json!(["attributeObject", "attributeVector"])
    );
}
