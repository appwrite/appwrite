//! Request parameters and bodies. SDK method parameters can override route optionality.

use std::io;

use serde_json::{Map, Value, json};

use super::Operation;

fn required(method: &str, name: &str, optional: bool) -> bool {
    !optional
        || matches!(
            (method, name),
            ("project.createWebPlatform" | "project.updateWebPlatform", "hostname")
                | ("account.createEmailToken" | "account.createPhoneToken" | "account.createMagicURLToken", "userId")
                | ("account.createSession" | "account.updateRecoveryOTP", "tokenId")
        )
}

fn placeholder(name: &str) -> String {
    let mut result = String::from("<");
    let bytes = name.as_bytes();
    for (index, &c) in bytes.iter().enumerate() {
        if c.is_ascii_uppercase()
            && index > 0
            && (!bytes[index - 1].is_ascii_uppercase() || bytes.get(index + 1).is_some_and(u8::is_ascii_lowercase))
        {
            result.push('_');
        }
        result.push(c.to_ascii_uppercase() as char);
    }
    result.push('>');
    result
}

pub(super) fn valid_default(schema: &Value, default: &Value) -> bool {
    if schema["enum"].as_array().is_some_and(|choices| !choices.contains(default)) {
        return false;
    }
    for composition in ["oneOf", "anyOf"] {
        if let Some(branches) = schema[composition].as_array() {
            let count = branches.iter().filter(|branch| valid_default(branch, default)).count();
            if count == 0 || (composition == "oneOf" && count != 1) {
                return false;
            }
        }
    }
    if let Some(items) = schema.get("items") {
        return default.as_array().is_some_and(|values| values.iter().all(|value| valid_default(items, value)));
    }
    true
}

pub(super) fn example(value: &Value, kind: &str) -> io::Result<Value> {
    let Some(text) = value.as_str() else { return Ok(value.clone()) };
    Ok(match kind {
        "integer" => json!(text.parse::<i64>().map_err(io::Error::other)?),
        "number" => json!(text.parse::<f64>().map_err(io::Error::other)?),
        "boolean" => match text.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "on" | "yes" => Value::Bool(true),
            "" | "0" | "false" | "off" | "no" => Value::Bool(false),
            _ => Value::Null,
        },
        "object" => Value::Object(serde_json::from_str(text)?),
        "array" => match serde_json::from_str::<Value>(text) {
            Ok(items @ Value::Array(_)) => items,
            Ok(item @ Value::Object(_)) => json!([item]),
            _ => json!([text]),
        },
        _ => value.clone(),
    })
}

fn choices(p: &Value, values: &[Value]) -> Value {
    let mut item = json!({"type":"string"});
    if let Some(metadata) = p.get("enum") {
        let mut branches = Vec::new();
        for value in values {
            if metadata["exclude"].as_array().is_some_and(|items| items.contains(value)) {
                continue;
            }
            let key = value.as_str().unwrap_or_default();
            let title = metadata["map"].get(key).and_then(Value::as_str).unwrap_or(key);
            let mut branch = json!({"type":"string","enum":[value]});
            if !title.is_empty() {
                branch["title"] = title.into();
            }
            branches.push(branch);
        }
        if let Some(title) = metadata["name"].as_str().filter(|title| !title.is_empty()) {
            item = json!({"title":title,"type":"string"});
        }
        item["oneOf"] = Value::Array(branches);
        // Cloud Usage accepts known metric names and custom strings in the same list.
        if metadata["open"] == true {
            item = json!({"type":"string","anyOf":[item,{"type":"string"}]});
        }
    }
    if p.get("arrayMax").is_some() {
        json!({"type":"array","items":item})
    } else {
        let mut scalar = json!({"type":"string","example":values.first()});
        if let Some(fields) = item.as_object() {
            for (key, value) in fields {
                scalar[key] = value.clone();
            }
        }
        scalar
    }
}

fn spatial(validator: &str) -> Value {
    let (levels, example) = match validator {
        "Point" => (0, json!([1, 2])),
        "Line" => (1, json!([[1, 2], [3, 4], [5, 6]])),
        _ => (2, json!([[[1, 2], [3, 4], [5, 6], [1, 2]]])),
    };
    let mut items = json!({"type":"number","format":"double"});
    for _ in 0..levels {
        items = json!({"type":"array","items":items});
    }
    json!({"type":"array","items":items,"example":example})
}

fn schema(name: &str, p: &Value, catalogs: &Map<String, Value>) -> io::Result<Value> {
    let validator = p["validator"].as_str().unwrap_or_default();
    let registered = |kind: &str| {
        catalogs.get(kind).and_then(Value::as_array).is_some_and(|names| names.iter().any(|name| name == validator))
    };
    let mut schema = if let Some(values) = p["values"]
        .as_array()
        .filter(|_| validator == "WhiteList")
        .or_else(|| catalogs.get(validator).and_then(Value::as_array))
    {
        // These catalogs use the case-insensitive WhiteList constructor default.
        if matches!(validator, "Timezone" | "Region" | "LocaleCodes") || p["strict"] == false {
            let normalized: Vec<Value> = values
                .iter()
                .map(|value| {
                    Value::String(value.as_str().map(str::to_ascii_lowercase).unwrap_or_else(|| value.to_string()))
                })
                .collect();
            choices(p, &normalized)
        } else {
            choices(p, values)
        }
    } else if p.get("arrayMax").is_some() {
        let items = match validator {
            "Float" => json!({"type":"number","format":"double"}),
            "JSONObject" | "JSON" => json!({"type":"object"}),
            "IndexLength" | "Integer" => json!({"type":"integer"}),
            "Domain" | "Text" | "UID" | "Email" | "CompoundUID" | "IndexAttribute" | "Event" | "FunctionEvent"
            | "AlertRoles" | "Fingerprint" => json!({"type":"string"}),
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    format!("Unsupported array validator {validator}"),
                ));
            }
        };
        json!({"type":"array","items":items})
    } else {
        match validator {
            "UID" | "Key" | "Text" | "ProjectId" | "Directory" | "CustomId" | "VariableKey" => {
                json!({"type":"string","example":placeholder(name)})
            }
            "Boolean" => json!({"type":"boolean","example":false}),
            "Range" | "FileSize" => json!({"type":"integer","format":"int32","example":p["min"]}),
            "Integer" if p["unsigned"] == true => json!({"type":"integer","format":"uint32"}),
            "Integer" => json!({"type":"integer","format":"int32"}),
            "Int64" => json!({"type":"integer","format":"int64"}),
            "Numeric" | "Float" => json!({"type":"number","format":"float"}),
            "FloatRange" => json!({"type":"number","format":"float","example":p["min"]}),
            "Email" => json!({"type":"string","format":"email","example":"email@example.com"}),
            "Phone" => json!({"type":"string","format":"phone","example":"+12065550100"}),
            "Redirect" | "URL" | "InjectedPublicURL" => {
                json!({"type":"string","format":"url","example":"https://example.com"})
            }
            "PublicURL" => json!({"type":"string"}),
            "Password" | "PasswordFormat" => json!({"type":"string","format":"password","example":"password"}),
            "Datetime" | "FutureDatetime" | "ProjectDatetime" | "PresenceExpiry" => {
                json!({"type":"string","format":"datetime","example":"2020-10-15T06:38:00.000+00:00"})
            }
            "Domain" | "Hostname" => json!({"type":"string","example":"example.com"}),
            "Cron" => json!({"type":"string","example":"0 0 * * *"}),
            "Filename" => json!({"type":"string"}),
            "Folder" => json!({"type":"string","example":"photos/2026"}),
            "HexColor" => json!({"type":"string","example":"FFFFFF"}),
            "CompoundUID" => json!({"type":"string","example":"<ID1:ID2>"}),
            "File" => json!({"type":"string","format":"binary"}),
            "JSONObject" | "Assoc" | "JSON" | "FCM" => json!({"type":"object","default":{},"example":{}}),
            "Point" | "Line" | "Polygon" => spatial(validator),
            "Argon2" => {
                json!({"type":"string","format":"password","example":"$argon2id$v=19$m=65536,t=4,p=1$NC8xaW1CVXlIZXFSQi9FRg$0bd4pLo1ytyqvCwl5NSijpm5OIe8J6CjZ1vFemKAg+o"})
            }
            "Bcrypt" => {
                json!({"type":"string","format":"password","example":"$2y$10$vBiMe4NOvlbYL1iJUNdqkO.QJy17fvslZQ5oiqKq1G4uwyRWvdrXC"})
            }
            "PHPass" => json!({"type":"string","format":"password","example":"$P$BrOEFP1YR5W1yHpvvGuoeVUDPmw9ra/"}),
            "EmbeddingTexts" | "UserLabels" => json!({"type":"array","items":{"type":"string"}}),
            "FunctionTimeout" | "SiteTimeout" => json!({"type":"integer","format":"int32","example":1}),
            "ComputeSpecification" => json!({"type":"string"}),
            "TransactionOperations" | "DocumentOperations" => {
                let (group, record) =
                    if p["type"] == "tablesdb" { ("tableId", "rowId") } else { ("collectionId", "documentId") };
                json!({"type":"array","items":{"type":"object"},"example":[{
                    "action":"create","databaseId":"<DATABASE_ID>",
                    (group):placeholder(group),(record):placeholder(record),"data":{"name":"Walter O'Brien"}
                }]})
            }
            "Roles" | "Extensions" => json!({"type":"array","items":{"type":"string"}}),
            "DocumentBatch" => json!({"type":"array","items":{"type":"object"}}),
            "Permissions" => json!({"type":"array","items":{"type":"string"},"example":["read(\"any\")"]}),
            "SubscriptionRoles" => json!({"type":"array","items":{"type":"string"},"example":["any"]}),
            "Label" | "IP" | "IdentifierOrLabel" | "KeywordId" | "EscalationReference" | "PhotoUserId" => {
                json!({"type":"string"})
            }
            // Only recognize validators explicitly declared by the edition.
            _ if registered("StringValidators") => json!({"type":"string"}),
            _ if registered("QueryLists") => json!({"type":"array","items":{"type":"string"}}),
            "Buckets"
            | "Files"
            | "AlertsQueries"
            | "Attributes"
            | "Branches"
            | "Collections"
            | "Columns"
            | "ConsoleOAuth2ProvidersQueries"
            | "ContinentsQueries"
            | "CountriesQueries"
            | "CurrenciesQueries"
            | "Databases"
            | "Deployments"
            | "EscalationsQueries"
            | "Executions"
            | "FileTokens"
            | "FunctionFrameworks"
            | "FunctionRuntimes"
            | "FunctionTemplates"
            | "Functions"
            | "Identities"
            | "Indexes"
            | "Insights"
            | "Installations"
            | "IntegrityDebugTokens"
            | "Keys"
            | "LanguagesQueries"
            | "LimitOffset"
            | "LocaleCodesQueries"
            | "Logs"
            | "Memberships"
            | "Messages"
            | "Migrations"
            | "MonitorsQueries"
            | "Notifications"
            | "OAuth2ProvidersQueries"
            | "Passkeys"
            | "PhonesQueries"
            | "Platforms"
            | "PoliciesQueries"
            | "PresencesQueries"
            | "Projects"
            | "Providers"
            | "Reports"
            | "ReviewEventsQueries"
            | "ReviewLearningsQueries"
            | "ReviewRepositoriesQueries"
            | "ReviewsQueries"
            | "Rules"
            | "SchedulesQueries"
            | "ScopesQueries"
            | "SiteFrameworks"
            | "SiteTemplates"
            | "Sites"
            | "Subscribers"
            | "Tables"
            | "Targets"
            | "Teams"
            | "Topics"
            | "Transactions"
            | "Transfers"
            | "Users"
            | "Variables"
            | "VcsRepositories"
            | "VideoCaptionsQueries"
            | "VideoCodecsQueries"
            | "VideoProfiles"
            | "VideoRenditionsQueries"
            | "VideosQueries"
            | "Webhooks" => json!({"type":"array","items":{"type":"string"}}),
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    format!("Unsupported parameter validator {validator}"),
                ));
            }
        }
    };
    if let Some(value) = p.get("example").filter(|v| !v.is_null() && *v != "") {
        schema["example"] = example(value, schema["type"].as_str().unwrap_or_default())?;
    }
    Ok(schema)
}

impl Operation {
    /// Build the complete request before changing the operation. Refuse an unsupported
    /// validator instead of publishing a request with missing or guessed fields.
    pub fn attach_request(&mut self, route: &Value, catalogs: &Map<String, Value>) -> io::Result<()> {
        let primary = route["sdkMethods"].get(0);
        let overrides = primary.and_then(|m| m["parameters"].as_array());
        let sdk = primary.and_then(|m| m["sdk"].as_str()).or_else(|| route["sdk"].as_str()).unwrap_or_default();
        let method = format!("{}.{sdk}", route["namespace"].as_str().unwrap_or_default());
        let mut content_type = route["requestType"].as_str().unwrap_or("application/json");
        let mut parameters = Vec::new();
        let mut body = Map::new();
        let mut mandatory = Vec::new();
        let params = route["params"]
            .as_array()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Missing route parameters"))?;
        for param in params {
            if param["deprecated"] == true {
                continue;
            }
            let mut avatar;
            let param = if param["validator"] == "AvatarCode" {
                let catalog = param["enum"]["name"].as_str().unwrap_or_default();
                let icons = catalogs.get(catalog).and_then(Value::as_object).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::Unsupported, format!("Missing icon catalog {catalog}"))
                })?;
                avatar = param.clone();
                let codes: Vec<_> = icons.keys().cloned().collect();
                avatar["description"] =
                    param["description"].as_str().unwrap_or_default().replace("{codes}", &codes.join(", ")).into();
                avatar["validator"] = "WhiteList".into();
                avatar["values"] = json!(codes);
                avatar["strict"] = false.into();
                avatar["enum"]["map"] = Value::Object(icons.clone());
                &avatar
            } else {
                param
            };
            let name = param["name"]
                .as_str()
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Missing parameter name"))?;
            let optional = overrides
                .and_then(|items| items.iter().find(|item| item["name"] == name))
                .and_then(|item| item["optional"].as_bool())
                .unwrap_or(param["optional"] == true);
            let required = required(&method, name, optional);
            let mut field = schema(name, param, catalogs)?;
            if param["validator"] == "File" {
                content_type = "multipart/form-data";
            }
            let default = &param["default"];
            if !required && !default.is_null() && valid_default(&field, default) {
                field["default"] = if field["type"] == "object" && default.as_array().is_some_and(Vec::is_empty) {
                    json!({})
                } else {
                    default.clone()
                };
            }
            let path =
                self.path.split('/').any(|part| part.strip_prefix('{').and_then(|s| s.strip_suffix('}')) == Some(name));
            if path || matches!(self.method.as_str(), "get" | "delete") {
                parameters.push(json!({
                    "name":name,"description":param["description"],"required":path||required,
                    "schema":field,"in":if path {"path"} else {"query"}
                }));
            } else {
                if required {
                    mandatory.push(name.to_owned());
                }
                let mut property = json!({"description":param["description"]});
                for key in ["type", "default", "example", "format", "title", "oneOf", "anyOf", "x-appwrite", "items"] {
                    if let Some(value) = field.get(key) {
                        property[key] = value.clone();
                    }
                }
                if param["nullable"] == true {
                    property["nullable"] = true.into();
                }
                body.insert(name.into(), property);
            }
        }
        if !parameters.is_empty() {
            self.metadata["parameters"] = Value::Array(parameters);
        }
        if !body.is_empty() {
            let mut payload = json!({"schema":{"type":"object","properties":body}});
            if !mandatory.is_empty() {
                payload["schema"]["required"] = json!(mandatory);
            }
            if let Some(examples) = route.get("requestExamples") {
                payload["examples"] = examples.clone();
            }
            self.metadata["requestBody"] = json!({"content":{(content_type):payload}});
        }
        Ok(())
    }
}

pub(super) const REVIEW_STRENGTH: [&str; 3] = ["basic", "normal", "expert"];

/// Resolve validator choices from the same ordered configuration as the CE services.
/// The first choice also supplies the SDK example for parameters without an override.
pub fn validator_catalogs(config: &std::path::Path) -> io::Result<Map<String, Value>> {
    fn read<T: serde::de::DeserializeOwned>(path: std::path::PathBuf) -> io::Result<T> {
        serde_json::from_slice(&std::fs::read(&path)?)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("{}: {error}", path.display())))
    }
    let mut catalogs = Map::new();
    for (validator, file) in [
        ("SiteFramework", "frameworks.json"),
        ("OAuthProviders", "oAuthProviders.json"),
        ("Protocols", "protocols.json"),
        ("ProjectScopes", "scopes/project.json"),
        ("AuthMethods", "auth-methods.json"),
        ("FunctionFramework", "function-frameworks.json"),
        ("Region", "regions.json"),
        ("OptionalServices", "services.json"),
    ] {
        let entries: Map<String, Value> = read(config.join(file))?;
        let mut values: Vec<Value> = entries
            .into_iter()
            .filter(|(_, entry)| match validator {
                "Region" => entry["disabled"] != true,
                "OptionalServices" => entry["optional"] == true,
                "OAuthProviders" => entry["console"] != true,
                _ => true,
            })
            .map(|(key, _)| Value::String(key))
            .collect();
        if validator == "FunctionFramework" {
            // An empty framework selects the default function runtime.
            values.insert(0, Value::String(String::new()));
        }
        catalogs.insert(validator.to_owned(), Value::Array(values));
    }
    #[derive(serde::Deserialize)]
    struct Locale {
        code: String,
    }
    #[derive(serde::Deserialize)]
    struct Language {
        code2: String,
    }
    #[derive(serde::Deserialize)]
    struct Templates {
        email: Vec<String>,
    }

    let locales: Vec<Locale> = read(config.join("locale/codes.json"))?;
    let languages: Vec<Language> = read(config.join("locale/languages.json"))?;
    let templates: Templates = read(config.join("locale/templates.json"))?;
    catalogs.insert("LocaleCodes".into(), locales.into_iter().map(|locale| Value::String(locale.code)).collect());
    catalogs.insert(
        "CaptionLanguage".into(),
        languages.into_iter().map(|language| Value::String(language.code2)).collect(),
    );
    catalogs.insert("EmailTemplates".into(), templates.email.into());

    let outputs: Map<String, Value> = read(config.join("storage/outputs.json"))?;
    let mut formats: Vec<_> = outputs.into_iter().map(|(key, _)| Value::String(key)).collect();
    catalogs.insert("ThumbnailFormat".into(), Value::Array(formats.clone()));
    formats.push("auto".into());
    catalogs.insert("ImageFormat".into(), Value::Array(formats));

    for (validator, file) in [
        ("Browser", "avatars/browsers.json"),
        ("CreditCard", "avatars/credit-cards.json"),
        ("Flag", "avatars/flags.json"),
    ] {
        let entries: Map<String, Value> = read(config.join(file))?;
        let mut names = Map::new();
        for (code, entry) in entries {
            let name = entry["name"].as_str().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, format!("Missing name for {validator} {code}"))
            })?;
            names.insert(code, name.into());
        }
        catalogs.insert(validator.into(), Value::Object(names));
    }
    let runtimes = appwrite_runtimes::RuntimeRegistry::all_keys().map(Value::String).collect();
    catalogs.insert("ComputeRuntime".into(), runtimes);
    // PHP's default timezone_identifiers_list excludes backward compatibility aliases.
    let mut timezones = Vec::new();
    for name in php_std::datetime::identifiers() {
        let zone = php_std::datetime::TzInfo::get(name)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, format!("Invalid bundled timezone {name}")))?;
        if zone.data().bc {
            timezones.push(Value::String(name.to_owned()));
        }
    }
    catalogs.insert("Timezone".into(), Value::Array(timezones));
    // Preserve the declaration order of the Reviews Strength and Alert Severity enums.
    catalogs.insert("ReviewStrength".into(), json!(REVIEW_STRENGTH));
    catalogs.insert("MonitorSeverity".into(), json!(["info", "warning", "error", "critical"]));
    Ok(catalogs)
}

#[test]
fn validator_catalogs_preserve_config_order_and_filter_unavailable_choices() -> io::Result<()> {
    use std::fs;

    let config = std::env::temp_dir().join(format!("appwrite-catalogs-{}", std::process::id()));
    fs::create_dir(&config)?;
    for directory in ["scopes", "locale", "storage", "avatars"] {
        fs::create_dir(config.join(directory))?;
    }
    for file in [
        "frameworks.json",
        "protocols.json",
        "scopes/project.json",
        "auth-methods.json",
        "function-frameworks.json",
        "storage/outputs.json",
    ] {
        fs::write(config.join(file), r#"{"z":{},"a":{}}"#)?;
    }
    fs::write(config.join("oAuthProviders.json"), r#"{"z":{},"console":{"console":true},"a":{"console":false}}"#)?;
    for file in ["browsers.json", "credit-cards.json", "flags.json"] {
        fs::write(config.join("avatars").join(file), r#"{"z":{"name":"Zulu"},"a":{"name":"Alpha"}}"#)?;
    }
    fs::write(config.join("regions.json"), r#"{"z":{},"disabled":{"disabled":true},"a":{"disabled":false}}"#)?;
    fs::write(config.join("services.json"), r#"{"z":{"optional":true},"core":{},"a":{"optional":true}}"#)?;
    fs::write(config.join("locale/codes.json"), r#"[{"code":"fr"},{"code":"en"}]"#)?;
    fs::write(config.join("locale/languages.json"), r#"[{"code2":"fr"},{"code2":"en"}]"#)?;
    fs::write(config.join("locale/templates.json"), r#"{"email":["welcome","invite"]}"#)?;

    let result = validator_catalogs(&config);
    fs::remove_dir_all(config)?;
    let catalogs = result?;
    for name in ["ProjectScopes", "OAuthProviders", "Region", "OptionalServices", "ThumbnailFormat"] {
        assert_eq!(catalogs[name], json!(["z", "a"]), "{name}");
    }
    assert_eq!(catalogs["FunctionFramework"], json!(["", "z", "a"]));
    assert_eq!(catalogs["ImageFormat"], json!(["z", "a", "auto"]));
    assert_eq!(catalogs["LocaleCodes"], json!(["fr", "en"]));
    assert_eq!(catalogs["Flag"].to_string(), r#"{"z":"Zulu","a":"Alpha"}"#);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edition_validators_require_explicit_registration() {
        let mut catalogs = Map::new();
        let name = json!({"validator":"Name"});
        let queries = json!({"validator":"DNSRecords"});
        assert_eq!(schema("name", &name, &catalogs).unwrap_err().kind(), io::ErrorKind::Unsupported);
        catalogs.insert("StringValidators".into(), json!(["Name", "CAA"]));
        catalogs.insert("QueryLists".into(), json!(["DNSRecords"]));
        assert_eq!(schema("name", &name, &catalogs).unwrap(), json!({"type":"string"}));
        assert_eq!(schema("queries", &queries, &catalogs).unwrap(), json!({"type":"array","items":{"type":"string"}}));
        assert!(schema("name", &json!({"validator":"Unknown"}), &catalogs).is_err());
    }

    #[test]
    fn open_metric_lists_keep_known_choices_and_accept_custom_strings() {
        let mut field = json!({
            "validator":"WhiteList", "arrayMax":100, "values":["requests", "bytes"],
            "enum":{"name":"UsageEventMetric", "open":true}
        });
        let known = json!({
            "title":"UsageEventMetric", "type":"string", "oneOf":[
                {"type":"string", "enum":["requests"], "title":"requests"},
                {"type":"string", "enum":["bytes"], "title":"bytes"}
            ]
        });
        let catalogs = Map::new();
        assert_eq!(
            schema("metrics", &field, &catalogs).unwrap(),
            json!({"type":"array", "items":{"type":"string", "anyOf":[known, {"type":"string"}]}})
        );

        field["enum"]["open"] = false.into();
        assert_eq!(schema("metrics", &field, &catalogs).unwrap(), json!({"type":"array", "items":known}));
    }

    #[test]
    fn metric_arrays_use_double_precision() {
        let field = json!({"validator":"Float","arrayMax":1000});
        assert_eq!(
            schema("cpuPercents", &field, &Map::new()).unwrap(),
            json!({"type":"array","items":{"type":"number","format":"double"}})
        );
    }

    #[test]
    fn request_formats_distinguish_domain_lists_and_unsigned_periods() {
        let catalogs = Map::new();
        let list = json!({"validator":"Domain","arrayMax":50});
        assert_eq!(schema("domains", &list, &catalogs).unwrap(), json!({"type":"array","items":{"type":"string"}}));
        for (unsigned, format) in [(false, "int32"), (true, "uint32")] {
            let period = json!({"validator":"Integer","unsigned":unsigned});
            assert_eq!(schema("periodYears", &period, &catalogs).unwrap()["format"], format);
        }
    }
}
