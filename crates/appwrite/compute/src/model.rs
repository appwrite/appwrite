//! The response models of the Functions and Sites reads (`Response\Model\Func`, `Site`,
//! `Deployment`, `Execution`, `Variable`, `Headers` and their lists), rendered as `Response::output()` renders a model:
//! each rule in order, the document's value as it holds it or the rule's default, sensitive rules
//! blanked for callers who may not see them and dates given their offset. Then the client's
//! response format filters (`V16` to `V27`) and, for a list of deployments, its `select`
//! (`ListSelection`).

use php_std::types::ArrayKey;
use utopia_database::value::Ext;
use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::Context;
pub use appwrite_core::response::rules::output;
use appwrite_core::response::rules::{
    self, Content, Default, Plain, array, json, key, optional, rule, sensitive, unfiltered,
};
use appwrite_core::response::{ModelAttribute, Render};

/// `APP_COMPUTE_SPECIFICATION_DEFAULT`.
pub const SPECIFICATION_DEFAULT: &str = "s-1vcpu-512mb";

/// A model of these reads, tagged with the [`Kind`] its format filters match on.
pub type Model = rules::Model<Kind>;
type Rule = rules::Rule<Kind>;

const fn string(key: &'static str, default: &'static str) -> Rule {
    rule(key, "string", Default::Str(default))
}

const fn datetime(key: &'static str) -> Rule {
    rule(key, "datetime", Default::Str(""))
}

const fn boolean(key: &'static str, default: bool) -> Rule {
    rule(key, "boolean", Default::Bool(default))
}

const fn integer(key: &'static str, default: i64) -> Rule {
    rule(key, "integer", Default::Int(default))
}

const fn strings(key: &'static str) -> Rule {
    array(rule(key, "string", Default::List))
}

const fn models(key: &'static str, kind: &'static str, model: &'static Model) -> Rule {
    Rule { model: Some(model), ..array(rule(key, kind, Default::List)) }
}

/// `Response\Model\Variable`.
pub static VARIABLE: Model = Model {
    kind: Kind::Variable,
    list_key: "variables",
    rules: &[
        string("$id", ""),
        datetime("$createdAt"),
        datetime("$updatedAt"),
        string("key", ""),
        string("description", ""),
        string("value", ""),
        boolean("secret", false),
        string("resourceType", ""),
        string("resourceId", ""),
    ],
    filter: variable_filter,
};

/// `Variable::filter()`: a secret's value is not shown.
fn variable_filter(document: &mut Document) {
    if matches!(document.get("secret"), Some(Value::Bool(true))) {
        document.put("value", Value::Null);
    }
}

/// `Response\Model\Func`.
pub static FUNCTION: Model = Model {
    kind: Kind::Function,
    list_key: "functions",
    rules: &[
        string("$id", ""),
        datetime("$createdAt"),
        datetime("$updatedAt"),
        strings("execute"),
        string("name", ""),
        string("description", ""),
        boolean("enabled", true),
        boolean("live", true),
        boolean("logging", true),
        string("runtime", ""),
        integer("deploymentRetention", 0),
        string("deploymentId", ""),
        datetime("deploymentCreatedAt"),
        string("latestDeploymentId", ""),
        datetime("latestDeploymentCreatedAt"),
        string("latestDeploymentStatus", ""),
        strings("scopes"),
        models("vars", "variable", &VARIABLE),
        strings("events"),
        string("schedule", ""),
        optional(integer("interval", 0)),
        integer("timeout", 15),
        string("entrypoint", ""),
        string("commands", ""),
        string("framework", ""),
        string("version", "v5"),
        string("installationId", ""),
        string("providerRepositoryId", ""),
        string("providerBranch", ""),
        string("providerRootDirectory", ""),
        boolean("providerSilentMode", false),
        boolean("providerComments", true),
        boolean("providerDeployments", true),
        boolean("providerStatuses", true),
        strings("providerBranches"),
        strings("providerPaths"),
        string("buildSpecification", SPECIFICATION_DEFAULT),
        string("runtimeSpecification", SPECIFICATION_DEFAULT),
    ],
    filter: unfiltered,
};

/// `Response\Model\Site`.
pub static SITE: Model = Model {
    kind: Kind::Site,
    list_key: "sites",
    rules: &[
        string("$id", ""),
        datetime("$createdAt"),
        datetime("$updatedAt"),
        string("name", ""),
        string("description", ""),
        boolean("enabled", true),
        boolean("live", true),
        boolean("logging", true),
        string("framework", ""),
        integer("deploymentRetention", 0),
        string("deploymentId", ""),
        datetime("deploymentCreatedAt"),
        string("deploymentScreenshotLight", ""),
        string("deploymentScreenshotDark", ""),
        string("latestDeploymentId", ""),
        datetime("latestDeploymentCreatedAt"),
        string("latestDeploymentStatus", ""),
        strings("scopes"),
        models("vars", "variable", &VARIABLE),
        integer("timeout", 15),
        string("installCommand", ""),
        string("buildCommand", ""),
        string("startCommand", ""),
        string("outputDirectory", ""),
        string("installationId", ""),
        string("providerRepositoryId", ""),
        string("providerBranch", ""),
        string("providerRootDirectory", ""),
        boolean("providerSilentMode", false),
        boolean("providerComments", true),
        boolean("providerDeployments", true),
        boolean("providerStatuses", true),
        strings("providerBranches"),
        strings("providerPaths"),
        string("buildSpecification", SPECIFICATION_DEFAULT),
        string("runtimeSpecification", SPECIFICATION_DEFAULT),
        string("buildRuntime", ""),
        rule("adapter", "string", Default::Null),
        rule("fallbackFile", "string", Default::Null),
    ],
    filter: unfiltered,
};

/// `Response\Model\Deployment`.
pub static DEPLOYMENT: Model = Model {
    kind: Kind::Deployment,
    list_key: "deployments",
    rules: &[
        string("$id", ""),
        datetime("$createdAt"),
        datetime("$updatedAt"),
        string("type", ""),
        string("resourceId", ""),
        string("resourceType", ""),
        string("entrypoint", ""),
        integer("sourceSize", 0),
        integer("buildSize", 0),
        integer("totalSize", 0),
        string("buildId", ""),
        boolean("activate", false),
        string("screenshotLight", ""),
        string("screenshotDark", ""),
        rule("status", "enum", Default::Str("")),
        string("buildLogs", ""),
        integer("buildDuration", 0),
        optional(rule("buildStartedAt", "datetime", Default::Null)),
        string("providerRepositoryName", ""),
        string("providerRepositoryOwner", ""),
        string("providerRepositoryUrl", ""),
        string("providerCommitHash", ""),
        string("providerCommitAuthorUrl", ""),
        string("providerCommitAuthor", ""),
        string("providerCommitMessage", ""),
        string("providerCommitUrl", ""),
        string("providerBranch", ""),
        string("providerBranchUrl", ""),
    ],
    filter: unfiltered,
};

/// `Response\Model\Headers`.
static HEADERS: Model =
    Model { kind: Kind::Headers, list_key: "", rules: &[string("name", ""), string("value", "")], filter: unfiltered };

/// `Response\Model\Execution`.
pub static EXECUTION: Model = Model {
    kind: Kind::Execution,
    list_key: "executions",
    rules: &[
        string("$id", ""),
        datetime("$createdAt"),
        datetime("$updatedAt"),
        Rule { array: true, ..string("$permissions", "") },
        string("resourceId", ""),
        rule("resourceType", "enum", Default::Str("functions")),
        string("deploymentId", ""),
        rule("trigger", "enum", Default::Str("")),
        rule("status", "enum", Default::Str("")),
        string("requestMethod", ""),
        string("requestPath", ""),
        models("requestHeaders", "headers", &HEADERS),
        integer("responseStatusCode", 0),
        string("responseBody", ""),
        models("responseHeaders", "headers", &HEADERS),
        sensitive(string("logs", "")),
        sensitive(string("errors", "")),
        rule("duration", "double", Default::Int(0)),
        optional(rule("scheduledAt", "datetime", Default::Now)),
    ],
    filter: execution_filter,
};

/// `Execution::filter()`: each header's value as text.
fn execution_filter(document: &mut Document) {
    for attribute in ["requestHeaders", "responseHeaders"] {
        let mut headers =
            document.get(attribute).cloned().unwrap_or(Value::Array(utopia_database::value::Array::new()));
        let Value::Array(items) = &mut headers else { continue };
        crate_each_mut(items, |header| match header {
            Value::Ext(Ext::Document(header)) => {
                let text = stringify(header.get("value"));
                header.put("value", Value::from(text.as_str()));
            }
            Value::Array(header) => {
                let key = ArrayKey::from("value");
                if header.contains_key(&key) {
                    let text = stringify(header.get(&key).filter(|v| !matches!(v, Value::Null)));
                    header.set(key, Value::from(text.as_str()));
                }
            }
            _ => {}
        });
        document.put(attribute, headers);
    }
}

/// Each value of `array`, mutably, in order.
fn crate_each_mut(array: &mut utopia_database::value::Array, mut f: impl FnMut(&mut Value)) {
    let keys: Vec<ArrayKey> = array.keys().map(|key| key.to_owned()).collect();
    for key in keys {
        if let Some(value) = array.get_mut(&key) {
            f(value);
        }
    }
}

/// `Execution::stringify()`: a list joined by `, `, a boolean as `true` or `false`, a scalar
/// as PHP casts it, anything else empty.
fn stringify(value: Option<&Value>) -> String {
    match value {
        Some(Value::Array(items)) => items.values().map(|item| stringify(Some(item))).collect::<Vec<_>>().join(", "),
        Some(Value::Bool(b)) => if *b { "true" } else { "false" }.to_owned(),
        Some(value @ (Value::Int(_) | Value::Float(_) | Value::Str(_))) => utopia_database::value::to_text(value),
        _ => String::new(),
    }
}

/// A model the response format filters know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Function,
    Site,
    Deployment,
    Execution,
    Variable,
    Headers,
}

/// `isset($content[$key])`.
fn isset(content: &Content, name: &str) -> bool {
    content.get(&key(name)).is_some_and(|v| !matches!(v, Plain::Null))
}

/// `$content[$name] ?? $default`.
fn or(content: &Content, name: &str, default: Plain) -> Plain {
    content.get(&key(name)).filter(|v| !matches!(v, Plain::Null)).cloned().unwrap_or(default)
}

fn unset(content: &mut Content, names: &[&str]) {
    for name in names {
        content.remove(&key(name));
    }
}

/// `if (isset($content[$from])) { $content[$to] = $content[$from]; unset($content[$from]); }`
fn rename(content: &mut Content, from: &str, to: &str) {
    if isset(content, from) {
        let value = or(content, from, Plain::Null);
        content.set(key(to), value);
        content.remove(&key(from));
    }
}

/// The response format filters PHP adds for `render`'s format, newest first, on one model of
/// `kind` (`list`: an item of the model's list, which `V18` does not filter).
pub fn format(render: Render, kind: Kind, list: bool, content: &mut Content) {
    if render.before(2, 0, 0) && kind == Kind::Execution {
        // `V27::parseExecution()`.
        rename(content, "resourceId", "functionId");
        unset(content, &["resourceType"]);
    }
    if render.before(1, 9, 0) && matches!(kind, Kind::Function | Kind::Site) {
        // `V21::parseFunction()` and `V21::parseSite()`: `parseSpecs()`.
        let specification = match content.get(&key("buildSpecification")).filter(|v| !matches!(v, Plain::Null)) {
            Some(value) => value.clone(),
            None => or(content, "specification", Plain::Null),
        };
        content.set(key("specification"), specification);
        unset(content, &["buildSpecification", "runtimeSpecification"]);
    }
    if render.before(1, 7, 0) {
        // `V19`.
        match kind {
            Kind::Function => {
                let deployment = or(content, "deploymentId", Plain::from(""));
                content.set(key("deployment"), deployment);
                unset(
                    content,
                    &[
                        "deploymentId",
                        "deploymentCreatedAt",
                        "latestDeploymentId",
                        "latestDeploymentCreatedAt",
                        "latestDeploymentStatus",
                    ],
                );
            }
            Kind::Deployment => {
                let size = or(content, "sourceSize", Plain::from(""));
                content.set(key("size"), size);
                let build_time = or(content, "buildDuration", Plain::from(""));
                content.set(key("buildTime"), build_time);
                unset(
                    content,
                    &[
                        "sourceSize",
                        "buildDuration",
                        "buildStartedAt",
                        "totalSize",
                        "screenshotLight",
                        "screenshotDark",
                    ],
                );
            }
            Kind::Variable => unset(content, &["secret"]),
            Kind::Site | Kind::Execution | Kind::Headers => {}
        }
    }
    if render.before(1, 6, 0) && !list {
        // `V18`: `statusCode` is `V16`'s, which runs after it, so a status is never changed.
        match kind {
            Kind::Execution => unset(content, &["scheduledAt"]),
            Kind::Function => unset(content, &["scopes", "specification"]),
            _ => {}
        }
    }
    if render.before(1, 4, 0) {
        // `V16`; its functions are refused before they get here (`appwrite_functions::unported`).
        match kind {
            Kind::Deployment => {
                if isset(content, "buildLogs") {
                    let logs = or(content, "buildLogs", Plain::Null);
                    content.set(key("buildStderr"), Plain::from(""));
                    content.set(key("buildStdout"), logs);
                    unset(content, &["buildLogs"]);
                }
                if isset(content, "buildSize") {
                    let size = or(content, "size", Plain::Null);
                    let build = or(content, "buildSize", Plain::Null);
                    content.set(key("size"), add(&size, &build));
                    unset(content, &["buildSize"]);
                }
            }
            Kind::Execution => {
                rename(content, "responseStatusCode", "statusCode");
                rename(content, "responseBody", "response");
                rename(content, "logs", "stdout");
                rename(content, "errors", "stderr");
            }
            Kind::Variable => rename(content, "resourceId", "functionId"),
            Kind::Function | Kind::Site | Kind::Headers => {}
        }
    }
}

/// `$a + +$b` for the integers and floats a deployment's sizes are.
fn add(a: &Plain, b: &Plain) -> Plain {
    match (a, b) {
        (Plain::Int(a), Plain::Int(b)) => a.checked_add(*b).map_or(Plain::Float(*a as f64 + *b as f64), Plain::Int),
        _ => Plain::Float(a.to_double() + b.to_double()),
    }
}

/// `ListSelection::parse()`: each item of the list's `items` key keeps the attributes the
/// `select` queries name and every `$` attribute; a `*` keeps everything.
pub fn select(selected: &[String], items: &mut [Plain]) {
    if selected.is_empty() || selected.iter().any(|s| s == "*") {
        return;
    }
    for item in items {
        if let Plain::Array(item) = item {
            item.retain(|name, _| {
                let name = match name {
                    php_std::types::KeyRef::Str(name) => String::from_utf8_lossy(name).into_owned(),
                    php_std::types::KeyRef::Int(name) => name.to_string(),
                };
                name.starts_with('$') || selected.contains(&name)
            });
        }
    }
}

/// `$response->output($document, $model)` for an event: the model before any format filter.
pub fn payload(
    render: Render,
    model: &Model,
    document: &Document,
    attributes: &[ModelAttribute],
) -> Result<serde_json::Value> {
    Ok(Plain::Array(output(model, document, render.sensitive, attributes)?).to_json())
}

/// `$response->dynamic($document, $model)`: the model, through the client's format filters.
pub fn one(context: &Context, model: &Model, document: &Document, attributes: &[ModelAttribute]) -> Result<Response> {
    render_one(context.render(), model, document, attributes)
}

/// Render one model with the filters available to a typed action.
pub fn render_one(
    render: Render,
    model: &Model,
    document: &Document,
    attributes: &[ModelAttribute],
) -> Result<Response> {
    let mut content = output(model, document, render.sensitive, attributes)?;
    format(render, model.kind, false, &mut content);
    json(&content)
}

/// `$response->dynamic(new Document(['<items>' => $documents, 'total' => $total]), $listModel)`:
/// `total` then the items, each through the client's format filters; `selected` names the
/// attributes a `select` keeps (`ListSelection`).
pub fn list(
    context: &Context,
    model: &Model,
    total: i64,
    documents: &[Document],
    attributes: &[ModelAttribute],
    selected: &[String],
) -> Result<Response> {
    render_list(context.render(), model, total, documents, attributes, selected)
}

/// Keep the same format filters and selection order for typed actions.
pub fn render_list(
    render: Render,
    model: &Model,
    total: i64,
    documents: &[Document],
    attributes: &[ModelAttribute],
    selected: &[String],
) -> Result<Response> {
    let mut items = Vec::with_capacity(documents.len());
    for document in documents {
        let mut item = output(model, document, render.sensitive, attributes)?;
        format(render, model.kind, true, &mut item);
        items.push(Plain::Array(item));
    }
    select(selected, &mut items);
    json(&rules::list_content(model, total, items))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// The rules of a model schema in `app/config/models/<service>.json`:
    /// `(key, default, required, array, sensitive)`.
    fn schema_rules(service: &str, model_key: &str) -> Vec<(String, serde_json::Value, bool, bool, bool)> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../../app/config/models/{service}.json"));
        let schemas: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let schema = &schemas["$defs"][model_key];
        let required = schema["required"].as_array().unwrap();
        schema["properties"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, property)| {
                let flag = |option: &str| property["x-appwrite"][option] == true;
                let default = if flag("defaultNow") {
                    serde_json::Value::String("DateTime::now()".to_owned())
                } else {
                    property["default"].clone()
                };
                let required = required.iter().any(|key| key == name);
                (name.clone(), default, required, property.get("items").is_some(), flag("sensitive"))
            })
            .collect()
    }

    fn schema_default(default: Default) -> serde_json::Value {
        match default {
            Default::Str(s) => serde_json::Value::String(s.to_owned()),
            Default::Bool(b) => serde_json::Value::Bool(b),
            Default::Int(i) => serde_json::json!(i),
            Default::Null => serde_json::Value::Null,
            Default::List => serde_json::json!([]),
            Default::Now => serde_json::Value::String("DateTime::now()".to_owned()),
            Default::Strings(_) | Default::Object => unreachable!("no Functions or Sites rule uses {default:?}"),
        }
    }

    /// Each model's rules are the schema's, in its order, with its defaults and flags.
    #[test]
    fn the_models_are_php_s() {
        for (service, model_key, model) in [
            ("functions", "function", &FUNCTION),
            ("sites", "site", &SITE),
            ("functions", "deployment", &DEPLOYMENT),
            ("functions", "execution", &EXECUTION),
            ("functions", "variable", &VARIABLE),
            ("functions", "headers", &HEADERS),
        ] {
            let rust: Vec<(String, serde_json::Value, bool, bool, bool)> = model
                .rules
                .iter()
                .map(|r| (r.key.to_owned(), schema_default(r.default), r.required, r.array, r.sensitive))
                .collect();
            assert_eq!(rust, schema_rules(service, model_key), "{model_key}");
        }
    }

    fn document(pairs: &[(&str, Value)]) -> Document {
        let mut document = Document::default();
        for (name, value) in pairs {
            document.put(*name, value.clone());
        }
        document
    }

    fn keys(content: &Content) -> Vec<String> {
        content
            .keys()
            .map(|k| match k {
                php_std::types::KeyRef::Str(k) => String::from_utf8_lossy(k).into_owned(),
                php_std::types::KeyRef::Int(k) => k.to_string(),
            })
            .collect()
    }

    fn encode(content: &Content) -> String {
        php_std::json::encode(&Plain::Array(content.clone()), php_std::json::Flags::UNESCAPED_UNICODE, 512).unwrap()
    }

    /// `output()`: defaults for what the document lacks, `null` for an optional rule, the stored
    /// value otherwise, as stored.
    #[test]
    fn a_variable_renders_its_rules() {
        let secret = document(&[
            ("$id", Value::from("v1")),
            ("$createdAt", Value::from("2026-01-01 00:00:00.000")),
            ("key", Value::from("TOKEN")),
            ("value", Value::from("hidden")),
            ("secret", Value::Bool(true)),
            ("resourceInternalId", Value::from("3")),
        ]);
        let out = output(&VARIABLE, &secret, true, &[]).unwrap();
        assert_eq!(
            encode(&out),
            r#"{"$id":"v1","$createdAt":"2026-01-01T00:00:00.000+00:00","$updatedAt":"","key":"TOKEN","description":"","value":"","secret":true,"resourceType":"","resourceId":""}"#
        );
    }

    #[test]
    fn an_execution_stringifies_its_headers_and_hides_its_logs() {
        let mut headers = utopia_database::value::Array::new();
        let header = |name: &str, value: Value| {
            let mut h = utopia_database::value::Array::new();
            h.set(ArrayKey::from("name"), Value::from(name));
            h.set(ArrayKey::from("value"), value);
            Value::Array(h)
        };
        headers.push(header("x-count", Value::Int(3))).unwrap();
        headers.push(header("x-flag", Value::Bool(false))).unwrap();
        let execution = document(&[
            ("$id", Value::from("e1")),
            ("$permissions", Value::Array(utopia_database::value::Array::new())),
            ("requestHeaders", Value::Array(headers)),
            ("logs", Value::from("secret logs")),
            ("duration", Value::Float(1.0)),
        ]);
        let out = output(&EXECUTION, &execution, false, &[]).unwrap();
        let text = encode(&out);
        assert!(
            text.contains(r#""requestHeaders":[{"name":"x-count","value":"3"},{"name":"x-flag","value":"false"}]"#),
            "{text}"
        );
        assert!(text.contains(r#""logs":"","errors":"","duration":1,"scheduledAt":null"#), "{text}");
        assert!(text.contains(r#""resourceType":"functions""#), "{text}");
        let out = output(&EXECUTION, &execution, true, &[]).unwrap();
        assert!(encode(&out).contains(r#""logs":"secret logs""#));
        let missing = document(&[("$id", Value::from("e2"))]);
        assert!(output(&EXECUTION, &missing, true, &[]).is_err(), "`$permissions` must be an array");
    }

    /// An edition's attributes follow CE's rules.
    #[test]
    fn an_edition_s_attributes_follow() {
        let attributes = [ModelAttribute { key: "emailEnabled", default: serde_json::Value::Bool(false) }];
        let out = output(&FUNCTION, &document(&[("$id", Value::from("f1"))]), true, &attributes).unwrap();
        let keys = keys(&out);
        assert_eq!(keys.last().map(String::as_str), Some("emailEnabled"));
        assert_eq!(keys.len(), FUNCTION.rules.len() + 1);
        assert_eq!(out.get(&key("interval")), Some(&Plain::Null));
        assert_eq!(out.get(&key("timeout")), Some(&Plain::Int(15)));
    }

    fn format_of(version: &str, kind: Kind, list: bool, content: &mut Content) {
        let render = Render { format: appwrite_core::response::Version::from_format(version), ..Render::default() };
        format(render, kind, list, content);
    }

    /// `V27`, `V21`, `V19`, `V18` and `V16`, newest first.
    #[test]
    fn older_formats_rename_and_drop_attributes() {
        let deployment = document(&[
            ("$id", Value::from("d1")),
            ("sourceSize", Value::Int(10)),
            ("buildSize", Value::Int(5)),
            ("buildLogs", Value::from("ok")),
        ]);
        let mut content = output(&DEPLOYMENT, &deployment, true, &[]).unwrap();
        format_of("1.3.0", Kind::Deployment, false, &mut content);
        assert_eq!(content.get(&key("size")), Some(&Plain::Int(15)));
        assert_eq!(
            keys(&content).iter().rev().take(3).collect::<Vec<_>>(),
            ["buildStdout", "buildStderr", "buildTime"]
        );
        assert!(!isset(&content, "buildSize") && !isset(&content, "sourceSize") && !isset(&content, "buildLogs"));

        let function = document(&[("$id", Value::from("f1")), ("deploymentId", Value::from("d1"))]);
        let mut content = output(&FUNCTION, &function, true, &[]).unwrap();
        format_of("1.5.0", Kind::Function, false, &mut content);
        let names = keys(&content);
        assert_eq!(names.last().map(String::as_str), Some("deployment"));
        assert_eq!(content.get(&key("deployment")), Some(&Plain::from("d1")));
        let gone = ["scopes", "specification", "deploymentId", "buildSpecification", "runtimeSpecification"];
        assert!(!names.iter().any(|k| gone.contains(&k.as_str())), "{names:?}");

        let mut content = output(&FUNCTION, &function, true, &[]).unwrap();
        format_of("1.8.0", Kind::Function, true, &mut content);
        assert_eq!(content.get(&key("specification")), Some(&Plain::from(SPECIFICATION_DEFAULT)));
        assert!(isset(&content, "scopes") && isset(&content, "deploymentId"));

        let execution = document(&[
            ("$id", Value::from("e1")),
            ("$permissions", Value::Array(utopia_database::value::Array::new())),
            ("resourceId", Value::from("f1")),
            ("responseStatusCode", Value::Int(200)),
        ]);
        let mut content = output(&EXECUTION, &execution, true, &[]).unwrap();
        format_of("1.3.0", Kind::Execution, false, &mut content);
        let names = keys(&content);
        assert!(!names.iter().any(|k| k == "resourceType" || k == "scheduledAt" || k == "logs"));
        assert_eq!(&names[names.len() - 5..], ["functionId", "statusCode", "response", "stdout", "stderr"]);
    }

    #[test]
    fn a_selection_keeps_what_it_names() {
        let mut item = Content::new();
        item.set(key("$id"), Plain::from("d1"));
        item.set(key("status"), Plain::from("ready"));
        item.set(key("type"), Plain::from("manual"));
        let mut items = vec![Plain::Array(item)];
        select(&["status".to_owned()], &mut items);
        let Plain::Array(item) = &items[0] else { unreachable!() };
        assert_eq!(keys(item), ["$id", "status"]);
        let before = items.clone();
        select(&["*".to_owned()], &mut items);
        assert_eq!(items, before);
    }
}
