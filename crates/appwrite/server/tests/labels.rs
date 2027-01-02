//! Each route a Rust module serves against the PHP action that serves it
//! (`src/Appwrite/Platform/Modules/**`): the labels PHP's hooks read, plus the
//! name, SDK method, groups and aliases. A label PHP adds or changes on a
//! ported route fails here until the Rust route matches, or until the
//! difference is listed in [`DIFFERENCES`] with the reason.
//!
//! Not compared: `usage.metric`, `usage.params` and `audits.userId`, which
//! nothing in this repository or in Cloud reads (`getLabel()`); `docs`, which
//! only spec generation reads; `cache.params`, which only retired modules
//! set; and `cache.negotiate`, whose formats PHP reads from its configuration
//! (`avatars/tests/remote.rs` covers them).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use appwrite_core::platform::{Limit, Route};
use appwrite_server::{MODULES, RETIRED, is_retired_route};

/// Labels that differ on purpose: `(method, path, label)`, each with why.
const DIFFERENCES: &[(&str, &str, &str)] = &[];

/// Routes PHP declares in `app/controllers/general.php`, which has no action class to compare.
const CONTROLLERS: &[(&str, &str)] = &[("GET", "/v1/ping")];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// A PHP value, as far as a label needs one.
#[derive(Debug, Clone, PartialEq)]
enum Value {
    Text(String),
    Number(i64),
    Bool(bool),
    List(Vec<Value>),
    /// `Limit::attempts(...)`, `new Method(...)`: the callee and its arguments, named or not.
    Call(String, Vec<(Option<String>, Value)>),
    /// Anything evaluated at runtime, as written.
    Dynamic(String),
}

/// A PHP action: its file, its source and its constructor's declarations.
struct Action {
    file: PathBuf,
    source: String,
    method: String,
    path: String,
    aliases: Vec<String>,
    labels: BTreeMap<String, String>,
}

/// The byte length of the PHP expression at the start of `source`: up to the first `,` or
/// closing bracket outside brackets, strings and heredocs.
fn expression(source: &str) -> usize {
    let bytes = source.as_bytes();
    let mut depth = 0usize;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            quote @ (b'\'' | b'"') => {
                index += 1;
                while index < bytes.len() && bytes[index] != quote {
                    index += if bytes[index] == b'\\' { 2 } else { 1 };
                }
            }
            b'<' if source[index..].starts_with("<<<") => {
                let rest = &source[index + 3..];
                let line = rest.split_once('\n').map_or(rest, |(line, _)| line);
                let marker = line.trim().trim_matches(|c| c == '\'' || c == '"');
                index += 3 + line.len();
                for line in source[index..].split_inclusive('\n') {
                    let indent = line.len() - line.trim_start().len();
                    if line.trim_start().starts_with(marker) {
                        index += indent + marker.len();
                        break;
                    }
                    index += line.len();
                }
                continue;
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' if depth == 0 => return index,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => return index,
            _ => {}
        }
        index += 1;
    }
    index.min(bytes.len())
}

/// The comma-separated expressions of `source` up to its closing bracket, and that bracket's
/// offset.
fn arguments(source: &str) -> (Vec<&str>, usize) {
    let mut found = Vec::new();
    let mut offset = 0;
    loop {
        let end = offset + expression(&source[offset..]);
        let argument = source[offset..end].trim();
        if !argument.is_empty() {
            found.push(argument);
        }
        if !source[end..].starts_with(',') {
            return (found, end);
        }
        offset = end + 1;
    }
}

/// The global constants `app/init/constants.php` declares, as written.
fn constants() -> BTreeMap<String, String> {
    let source = std::fs::read_to_string(root().join("app/init/constants.php")).unwrap();
    source
        .lines()
        .filter_map(|line| line.trim().strip_prefix("const "))
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| {
            let value = value.trim();
            let value = match value.strip_prefix('\'').and_then(|rest| rest.split_once('\'')) {
                Some((text, _)) => format!("'{text}'"),
                None => value.split_once(';').map_or(value, |(value, _)| value).trim().to_owned(),
            };
            (name.trim().to_owned(), value)
        })
        .collect()
}

/// The string a method of the action's own class returns, for `self::getName()` and the like.
fn returned(source: &str, method: &str) -> Option<String> {
    let (_, body) = source.split_once(&format!("function {method}("))?;
    let (_, rest) = body.split_once("return '")?;
    rest.split_once('\'').map(|(value, _)| value.to_owned())
}

fn evaluate(source: &str, action: &str, constants: &BTreeMap<String, String>) -> Value {
    let source = source.trim();
    if source == "$this->getSDKNamespace()" {
        for (namespace, sdk) in [(r"Databases\Http\Databases", "databases"), (r"Databases\Http\TablesDB", "tablesDB")] {
            if action.contains(&format!(r"namespace Appwrite\Platform\Modules\{namespace}")) {
                return Value::Text(sdk.to_owned());
            }
        }
    }
    if let Some(text) = source.strip_prefix('\'').and_then(|rest| rest.strip_suffix('\''))
        && !text.contains('\'')
    {
        return Value::Text(text.replace("\\\\", "\\"));
    }
    if let Some(list) = source.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
        return Value::List(arguments(list).0.into_iter().map(|item| evaluate(item, action, constants)).collect());
    }
    match source {
        "true" => return Value::Bool(true),
        "false" => return Value::Bool(false),
        _ => {}
    }
    if let Ok(number) = source.parse() {
        return Value::Number(number);
    }
    if let Some(value) = constants.get(source) {
        return evaluate(value, action, constants);
    }
    if let Some((left, right)) = source.split_once(" * ")
        && let (Value::Number(left), Value::Number(right)) =
            (evaluate(left, action, constants), evaluate(right, action, constants))
    {
        return Value::Number(left * right);
    }
    for prefix in ["self::", "static::", "$this->"] {
        if let Some(method) = source.strip_prefix(prefix).and_then(|rest| rest.strip_suffix("()"))
            && let Some(value) = returned(action, method)
        {
            return Value::Text(value);
        }
    }
    if let Some((callee, rest)) = source.split_once('(') {
        let callee = callee.trim();
        let simple = callee.chars().all(|c| c.is_alphanumeric() || c == ':' || c == ' ' || c == '_' || c == '\\');
        let (arguments, end) = arguments(rest);
        if simple && end + 1 == rest.len() {
            let arguments = arguments
                .into_iter()
                .map(|argument| match argument.split_once(':') {
                    Some((name, value))
                        if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric()) && !value.starts_with(':') =>
                    {
                        (Some(name.to_owned()), evaluate(value, action, constants))
                    }
                    _ => (None, evaluate(argument, action, constants)),
                })
                .collect();
            return Value::Call(callee.trim_start_matches("new ").trim_start_matches('\\').to_owned(), arguments);
        }
    }
    Value::Dynamic(source.to_owned())
}

/// Every module action under `directory` that declares an HTTP path.
fn actions(directory: &Path, found: &mut Vec<Action>) {
    for entry in std::fs::read_dir(directory).unwrap() {
        let file = entry.unwrap().path();
        if file.is_dir() {
            actions(&file, found);
            continue;
        }
        if file.extension().is_none_or(|extension| extension != "php") {
            continue;
        }
        let source = std::fs::read_to_string(&file).unwrap();
        // A comment on its own line may stand between the methods of a label's list.
        let code: Vec<&str> = source.lines().filter(|line| !line.trim_start().starts_with("//")).collect();
        let source = code.join("\n");
        // S3 actions (`Get`, `Create`, `Delete`) inherit their path, alias and labels from `Base.php`.
        let effective = if source.contains("extends Base")
            && file.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()) == Some("S3")
        {
            let base = std::fs::read_to_string(file.parent().unwrap().join("Base.php")).unwrap();
            let prefix = base
                .split_once("const PREFIX = '")
                .and_then(|(_, rest)| rest.split_once('\''))
                .map(|(v, _)| v)
                .unwrap_or("");
            let expanded = base
                .replace("self::PREFIX . '/*'", &format!("'{prefix}/*'"))
                .replace("self::PREFIX", &format!("'{prefix}'"));
            format!("{source}\n{expanded}")
        } else if source.contains(r"use Appwrite\Platform\Modules\VCS\Http\Authorize\Base;")
            && source.contains("extends Base")
        {
            let provider = returned(&source, "getProvider").expect("authorize action must supply a provider key");
            let name = returned(&source, "getProviderName").expect("authorize action must supply a provider name");
            let base =
                std::fs::read_to_string(root().join("src/Appwrite/Platform/Modules/VCS/Http/Authorize/Base.php"))
                    .unwrap();
            let expanded = base.replace("' . $key . '", &provider).replace("' . $name . '", &name);
            format!("{source}\n{expanded}")
        } else if source.contains(r"namespace Appwrite\Platform\Modules\Project\Http\Project\OAuth2\")
            && file.file_name().is_some_and(|name| name == "Update.php")
        {
            let provider = returned(&source, "getProviderId").expect("OAuth2 action must supply a provider ID");
            let label = returned(&source, "getProviderLabel").expect("OAuth2 action must supply a provider label");
            let base = std::fs::read_to_string(
                root().join("src/Appwrite/Platform/Modules/Project/Http/Project/OAuth2/Base.php"),
            )
            .unwrap();
            // Always inherit the action name. Only inherit the constructor if the provider has none.
            let inherited = if source.contains("function __construct(") {
                base.split_once("public function __construct(").unwrap().0
            } else {
                &base
            };
            format!("{source}\n{inherited}")
                .replace("'/v1/project/oauth2/' . $providerId", &format!("'/v1/project/oauth2/{provider}'"))
                .replace("' . static::getProviderLabel();", &format!("{label}';"))
        } else {
            source
        };
        let quoted = |marker: &str| -> Vec<String> {
            effective
                .split(marker)
                .skip(1)
                .filter_map(|rest| rest.split_once('\'').map(|(value, _)| value.to_owned()))
                .collect()
        };
        let Some(path) = quoted("->setHttpPath('").into_iter().next() else { continue };
        let methods: Vec<String> = if let Some((_, rest)) = effective.split_once("->setHttpMethods([") {
            let list = rest.split_once(']').map_or(rest, |(l, _)| l);
            list.split("HTTP_REQUEST_METHOD_")
                .skip(1)
                .filter_map(|m| m.split(|c: char| !c.is_ascii_uppercase()).next().map(str::to_owned))
                .collect()
        } else {
            let method = effective
                .split_once("HTTP_REQUEST_METHOD_")
                .and_then(|(_, rest)| rest.split(|c: char| !c.is_ascii_uppercase()).next())
                .map(str::to_owned)
                .unwrap_or_default();
            vec![method]
        };
        let mut labels = BTreeMap::new();
        for rest in effective.split("->label(").skip(1) {
            let Some((name, rest)) = rest.trim_start().strip_prefix('\'').and_then(|rest| rest.split_once("',")) else {
                continue;
            };
            labels.insert(name.to_owned(), rest[..expression(rest)].trim().to_owned());
        }
        if let Some((_, rest)) = effective.split_once("->groups(") {
            labels.insert("groups".to_owned(), rest[..expression(rest)].trim().to_owned());
        }
        let aliases = quoted("->httpAlias('");
        for method in methods {
            found.push(Action {
                file: file.clone(),
                source: effective.clone(),
                method,
                path: path.clone(),
                aliases: aliases.clone(),
                labels: labels.clone(),
            });
        }
    }
}

fn texts(value: &Value) -> Vec<String> {
    match value {
        Value::Text(text) => vec![text.clone()],
        Value::List(items) => items.iter().flat_map(texts).collect(),
        other => vec![format!("{other:?}")],
    }
}

/// `Limit::attempts($by, $limit, $seconds = 3600, $everyone = false)`, `failures` and `successes`.
fn limit(value: &Value) -> String {
    let Value::Call(callee, arguments) = value else { return format!("{value:?}") };
    let parameters = ["by", "limit", "seconds", "everyone"];
    let argument = |position: usize| {
        arguments
            .iter()
            .enumerate()
            .find(|(index, (name, _))| name.as_deref().map_or(*index == position, |name| name == parameters[position]))
            .map(|(_, (_, value))| value.clone())
    };
    let kind = callee.trim_start_matches("Limit::");
    let by = argument(0).map(|by| texts(&by)).unwrap_or_default();
    let count = argument(1).unwrap_or(Value::Dynamic(String::new()));
    let seconds = argument(2).unwrap_or(Value::Number(3600));
    let everyone = argument(3).unwrap_or(Value::Bool(false));
    format!("{kind}({by:?}, {count:?}, {seconds:?}, everyone: {everyone:?})")
}

fn rust_limit(limit: &Limit) -> String {
    let kind = if limit.failures {
        "failures"
    } else if limit.successes {
        "successes"
    } else {
        "attempts"
    };
    let by: Vec<String> = limit.by.iter().map(ToString::to_string).collect();
    format!(
        "{kind}({by:?}, {:?}, {:?}, everyone: {:?})",
        Value::Number(limit.limit),
        Value::Number(limit.seconds),
        Value::Bool(limit.everyone)
    )
}

/// `EmailPassword` as PHP writes it: `email-password`, or `mfaProtected` with `separator` empty.
fn php_case(name: &str, separator: &str) -> String {
    let mut out = String::new();
    for (index, character) in name.chars().enumerate() {
        if character.is_uppercase() && index > 0 {
            out.push_str(separator);
            if separator.is_empty() {
                out.push(character);
                continue;
            }
        }
        out.extend(character.to_lowercase());
    }
    out
}

/// The labels PHP declares and Rust serves for one route, label by label.
fn compare(route: &Route, action: &Action, constants: &BTreeMap<String, String>) -> Vec<(String, String, String)> {
    let php = |name: &str| action.labels.get(name).map(|value| evaluate(value, &action.source, constants));
    let text = |name: &str| php(name).map(|value| texts(&value).join(","));
    let mut pairs: Vec<(&str, String, String)> = Vec::new();
    let name = returned(&action.source, "getName").unwrap_or_default();
    pairs.push(("getName", name, route.name().to_owned()));
    let mut aliases = action.aliases.clone();
    aliases.sort();
    let mut rust_aliases: Vec<String> = route.aliases().iter().map(|alias| alias.to_string()).collect();
    rust_aliases.sort();
    pairs.push(("httpAlias", aliases.join(","), rust_aliases.join(",")));
    let methods: Vec<(String, String)> = php("sdk")
        .map(|sdk| match sdk {
            Value::List(items) => items,
            single => vec![single],
        })
        .unwrap_or_default()
        .iter()
        .map(|method| {
            let Value::Call(_, arguments) = method else { return (format!("{method:?}"), String::new()) };
            let named = |key: &str| {
                arguments
                    .iter()
                    .find(|(name, _)| name.as_deref() == Some(key))
                    .map(|(_, value)| texts(value).join(","))
                    .unwrap_or_default()
            };
            (named("namespace"), named("name"))
        })
        .collect();
    let declared =
        methods.iter().find(|(_, name)| name == route.sdk_method()).or(methods.first()).cloned().unwrap_or_default();
    pairs.push(("sdk.namespace", declared.0, route.namespace().to_owned()));
    pairs.push(("sdk.name", declared.1, route.sdk_method().to_owned()));
    let groups = text("groups").unwrap_or_default();
    let rust_groups: Vec<String> = route.groups().iter().map(|group| php_case(&format!("{group:?}"), "")).collect();
    pairs.push(("groups", groups, rust_groups.join(",")));
    pairs.push(("scope", text("scope").unwrap_or_default(), route.scopes().join(",")));
    pairs.push(("event", text("event").unwrap_or_default(), route.event().unwrap_or_default().to_owned()));
    let audit = route.audit();
    pairs.push((
        "audits.event",
        text("audits.event").unwrap_or_default(),
        audit.map(|audit| audit.event).unwrap_or_default().to_owned(),
    ));
    pairs.push((
        "audits.resource",
        text("audits.resource").unwrap_or_default(),
        audit.map(|audit| audit.resource).unwrap_or_default().to_owned(),
    ));
    let labels = route.labels();
    pairs.push((
        "resourceType",
        text("resourceType").unwrap_or_default(),
        labels.resource_type.unwrap_or_default().to_owned(),
    ));
    pairs.push(("usage.resource", text("usage.resource").unwrap_or_default(), labels.usage_resource.to_owned()));
    let abuse = match php("abuse") {
        Some(Value::List(limits)) => limits.iter().map(limit).collect(),
        Some(other) => vec![format!("{other:?}")],
        None => Vec::new(),
    };
    pairs.push(("abuse", abuse.join("; "), labels.abuse.iter().map(rust_limit).collect::<Vec<_>>().join("; ")));
    let authentication = labels.authentication.map(|kind| php_case(&format!("{kind:?}"), "-")).unwrap_or_default();
    pairs.push(("auth.type", text("auth.type").unwrap_or_default(), authentication));
    let impersonation = labels.impersonation.map(|kind| php_case(&format!("{kind:?}"), "-")).unwrap_or_default();
    pairs.push(("impersonation", text("impersonation").unwrap_or_default(), impersonation));
    let admin_mode = if labels.admin_mode { "allow" } else { "" };
    pairs.push(("adminMode", text("adminMode").unwrap_or_default(), admin_mode.to_owned()));
    // A flag PHP leaves out is `false`; any value but a literal bool is a mismatch.
    let flag = |name: &str| match php(name) {
        None => "false".to_owned(),
        Some(Value::Bool(value)) => value.to_string(),
        Some(other) => format!("{other:?}"),
    };
    pairs.push(("session.allowActive", flag("session.allowActive"), labels.session_allow_active.to_string()));
    // `error_page` renders `app/views/general/error.phtml`, the only template Rust has.
    let page = if labels.error_page { "APP_VIEWS_DIR . '/general/error.phtml'" } else { "" };
    pairs.push(("error", action.labels.get("error").cloned().unwrap_or_default(), page.to_owned()));
    let origin = if labels.any_origin { "*" } else { "" };
    pairs.push(("origin", text("origin").unwrap_or_default(), origin.to_owned()));
    pairs.push(("services", text("services").unwrap_or_default(), labels.services.join(",")));
    pairs.push(("cache", flag("cache"), labels.cache.to_string()));
    pairs.push(("cache.resource", text("cache.resource").unwrap_or_default(), labels.cache_resource.to_owned()));
    pairs.push((
        "cache.resourceType",
        text("cache.resourceType").unwrap_or_default(),
        labels.cache_resource_type.to_owned(),
    ));
    pairs
        .into_iter()
        .filter(|(_, php, rust)| php != rust)
        .map(|(label, php, rust)| (label.to_owned(), php, rust))
        .collect()
}

#[test]
fn every_rust_route_keeps_its_php_labels() {
    let constants = constants();
    let mut php = Vec::new();
    actions(&root().join("src/Appwrite/Platform/Modules"), &mut php);
    let mut found = BTreeSet::new();
    let mut report = Vec::new();
    // A retired module's Rust routes are the only source of its labels.
    let modules = MODULES.iter().filter(|(module, _)| !RETIRED.contains(&module.name()));
    let routes = modules.flat_map(|(module, _)| module.routes());
    for route in routes.filter(|route| (route.is_rust() || route.is_ready()) && !is_retired_route(route)) {
        let method = route.method().as_str();
        if CONTROLLERS.contains(&(method, route.path())) {
            continue;
        }
        let matches: Vec<&Action> =
            php.iter().filter(|action| action.method == method && action.path == route.path()).collect();
        let [action] = matches[..] else {
            report.push(format!("{method} {}: {} PHP actions", route.path(), matches.len()));
            continue;
        };
        for (label, php, rust) in compare(&route, action, &constants) {
            found.insert((method.to_owned(), route.path().to_owned(), label.clone()));
            let file = action.file.strip_prefix(root()).unwrap_or(&action.file).display().to_string();
            report.push(format!("{method} {} {label}: PHP ({file}) {php:?}, Rust {rust:?}", route.path()));
        }
    }
    let allowed: BTreeSet<(String, String, String)> = DIFFERENCES
        .iter()
        .map(|(method, path, label)| (method.to_string(), path.to_string(), label.to_string()))
        .collect();
    let unexpected: Vec<&String> = report
        .iter()
        .filter(|line| {
            !allowed.iter().any(|(method, path, label)| line.starts_with(&format!("{method} {path} {label}:")))
        })
        .collect();
    let stale: Vec<_> = allowed.difference(&found).collect();
    assert!(unexpected.is_empty() && stale.is_empty(), "differences:\n{unexpected:#?}\nstale allowances:\n{stale:#?}");
}

/// The PHP API sends on what it receives for a retired module (`Appwrite\Platform\Retired`): its
/// list is this crate's.
#[test]
fn php_forwards_the_retired_modules() {
    let source = std::fs::read_to_string(root().join("src/Appwrite/Platform/Retired.php")).unwrap();
    let declared = source.lines().find_map(|line| line.trim().strip_prefix("public const array MODULES = ")).unwrap();
    let modules: Vec<&str> =
        declared.trim_matches(['[', ']', ';']).split(',').map(|module| module.trim().trim_matches('\'')).collect();
    assert_eq!(modules, RETIRED);
}
