//! Auth enums and OpenID Connect prompt helpers, paired with tests/compat/auth/Adapter.php.

use std::hint::black_box;

use serde_json::{Value, json};
use utopia_auth::jwt::{Claim, Header};
use utopia_auth::oauth2::{
    AuthorizationDetail, AuthorizationDetails, ClientIdMetadataDocument, ClientIdentifierUrl, Par, Prompt, Prompts,
    RedirectUris, ResourceIndicators, Resources,
};
use utopia_auth::random::ProofFormat;
use utopia_auth::{Error, Store};

use crate::{
    adapter::{Fault, OpResult, Outcome, bytes, bytes_value},
    bench::Bench,
};

pub const OPS: &[&str] = &[
    "client.candidate",
    "client.parse",
    "details.grants",
    "details.restrict",
    "enums.values",
    "metadata.parse",
    "oauth2.errors",
    "par.from_id",
    "par.from_request_uri",
    "prompts.contains",
    "prompts.parse",
    "prompt.try_from",
    "proof.generate",
    "proof.words",
    "redirect.match",
    "resources.parse",
    "store.merge",
];

pub const BENCHES: &[(&str, &str)] = &[
    ("proof.code", "Generate a six-digit proof"),
    ("proof.token", "Generate a 32-character hexadecimal proof"),
    ("store.merge", "Decode and encode a store with three properties"),
    ("client.parse", "Parse a client identifier URL and read its value and host"),
    ("details.grants", "Check an action on a typed authorization entry"),
    ("enums.lookup", "Look up a claim, a header and an authorization detail"),
    ("metadata.parse", "Parse a client metadata document with two redirect URIs"),
    ("par.parse", "Parse and serialize a pushed authorization request URI"),
    ("resources.parse", "Normalize three resources with one duplicate and a matching audience"),
    ("redirect.match", "Match a registered loopback URI with an ephemeral port"),
    ("prompts.parse", "Parse and serialize a repeated OIDC prompt list"),
];

pub fn call(op: &str, args: &Value) -> OpResult {
    if op == "proof.words" {
        use utopia_auth::phrase_words::{ADJECTIVES, NOUNS};
        return Ok(Outcome::ok(json!([ADJECTIVES.as_slice(), NOUNS.as_slice()])));
    }
    if op == "proof.generate" {
        let format = match args["format"].as_str() {
            Some("code") => ProofFormat::Code,
            Some("token") => ProofFormat::Token,
            _ => return Err(Fault::new("auth: expected code or token")),
        };
        let mut length = format.default_length();
        for field in ["length", "change"] {
            if let Some(value) = args.get(field) {
                let n = value.as_i64().ok_or_else(|| Fault::new("auth: expected length"))?;
                length = match format.check(n) {
                    Ok(n) => n,
                    Err(message) => return Ok(Outcome::err_bytes("Exception", message.as_bytes())),
                };
            }
        }
        let value = format.generate(length as usize).map_err(|_| Fault::new("auth: randomness unavailable"))?;
        let valid =
            value.iter().all(|b| b.is_ascii_digit() || (format == ProofFormat::Token && (b'a'..=b'f').contains(b)));
        return Ok(Outcome::ok(json!([length, value.len(), valid])));
    }
    if op == "store.merge" {
        let mut store = Store::new();
        store.set_key(args["key"].as_str().map(str::as_bytes));
        let properties = args["properties"].as_array().ok_or_else(|| Fault::new("auth: expected properties"))?;
        for entry in properties {
            let name = entry[0].as_str().ok_or_else(|| Fault::new("auth: expected property name"))?;
            let value = match bytes(&entry[1]) {
                Some(raw) => php_std::Value::Str(raw.into()),
                None => php_std::Value::from_json(&entry[1]),
            };
            store.set_property(name.as_bytes(), value);
        }
        let data = bytes(&args["data"]).ok_or_else(|| Fault::new("auth: expected encoded store"))?;
        let lookup = args["lookup"].as_str().ok_or_else(|| Fault::new("auth: expected lookup property"))?;
        store.decode(&data);
        return Ok(match store.encode() {
            Ok(encoded) => {
                let found =
                    store.property(lookup.as_bytes()).map(|value| value.to_json()).unwrap_or_else(|| json!("missing"));
                Outcome::ok(json!([encoded, store.key().map(bytes_value), found]))
            }
            Err(error) => Outcome::err_bytes(error.php_class(), error.message_bytes()),
        });
    }
    if matches!(op, "client.candidate" | "client.parse") {
        let value = args.get("value").and_then(bytes).ok_or_else(|| Fault::new("auth: expected client identifier"))?;
        if op == "client.candidate" {
            return Ok(Outcome::ok(ClientIdentifierUrl::is_candidate(&value)));
        }
        let allow_http = args.get("allowHttp").and_then(Value::as_bool).unwrap_or(false);
        return Ok(match ClientIdentifierUrl::from_string(&value, allow_http) {
            Ok(id) => Outcome::ok(json!([bytes_value(id.as_bytes()), bytes_value(id.host())])),
            Err(error) => Outcome::err_bytes(error.php_class(), error.message_bytes()),
        });
    }
    if op == "metadata.parse" {
        use php_std::json::{Flags, decode, encode};
        let raw_id =
            args.get("clientId").and_then(bytes).ok_or_else(|| Fault::new("auth: expected client identifier"))?;
        let id = match ClientIdentifierUrl::from_string(&raw_id, false) {
            Ok(id) => id,
            Err(error) => return Ok(Outcome::err_bytes(error.php_class(), error.message_bytes())),
        };
        let result = if let Some(raw) = args.get("json").and_then(bytes) {
            ClientIdMetadataDocument::from_json(id, &raw)
        } else {
            let Ok(php_std::Value::Array(metadata)) =
                decode(args["metadata"].to_string().as_bytes(), Some(true), 512, Flags::NONE)
            else {
                return Err(Fault::new("auth: expected metadata array"));
            };
            ClientIdMetadataDocument::from_array(id, metadata)
        };
        let doc = match result {
            Ok(doc) => doc,
            Err(error) => return Ok(Outcome::err_bytes(error.php_class(), error.message_bytes())),
        };
        let strings = |values: &[Vec<u8>]| values.iter().map(|s| bytes_value(s)).collect::<Vec<_>>();
        let output = |v: &php_std::Value| {
            let json = encode(v, Flags::NONE, 512).map_err(|_| Fault::new("auth: cannot encode metadata"))?;
            serde_json::from_str::<Value>(&json).map_err(|_| Fault::new("auth: invalid metadata"))
        };
        let extension = doc.get(b"extension").map(output).transpose()?.unwrap_or_else(|| json!("fallback"));
        let metadata = output(&php_std::Value::Array(doc.to_array().clone()))?;
        return Ok(Outcome::ok(json!([
            bytes_value(doc.client_id().as_bytes()),
            bytes_value(doc.token_endpoint_auth_method()),
            strings(doc.grant_types()),
            strings(doc.response_types()),
            strings(doc.redirect_uris().to_vec()),
            extension,
            metadata
        ])));
    }
    if matches!(op, "details.grants" | "details.restrict") {
        use php_std::json::{Flags, decode, encode};
        let raw = decode(args["raw"].to_string().as_bytes(), Some(true), 512, Flags::NONE)
            .map_err(|_| Fault::new("auth: invalid authorization details fixture"))?;
        let details = AuthorizationDetails::new(&raw);
        let wildcard = args["wildcard"].as_str().map(str::as_bytes);
        if op == "details.grants" {
            let text =
                |key: &str| args[key].as_str().map(str::as_bytes).ok_or_else(|| Fault::new("auth: expected string"));
            return Ok(Outcome::ok(details.grants(text("type")?, text("value")?, text("field")?, wildcard)));
        }
        let restricted = details.restrict(
            b"identifiers",
            |kind, _| {
                let key = std::str::from_utf8(kind).ok()?;
                let allowed = args["allowed"].get(key)?.as_array()?;
                Some(php_std::Array::from_list(
                    allowed.iter().filter_map(Value::as_str).map(php_std::Value::from).collect(),
                ))
            },
            wildcard,
        );
        let entries = php_std::Value::Array(php_std::Array::from_list(
            restricted.entries().iter().cloned().map(php_std::Value::Array).collect(),
        ));
        let encoded =
            encode(&entries, Flags::NONE, 512).map_err(|_| Fault::new("auth: cannot encode restricted entries"))?;
        let result =
            serde_json::from_str::<Value>(&encoded).map_err(|_| Fault::new("auth: invalid restricted entries"))?;
        return Ok(Outcome::ok(result));
    }
    if op == "enums.values" {
        return Ok(Outcome::ok(json!({
            "AuthorizationDetail": AuthorizationDetail::ALL.map(AuthorizationDetail::as_str),
            "Claim": Claim::ALL.map(Claim::as_str),
            "Header": Header::ALL.map(Header::as_str),
        })));
    }
    if op == "oauth2.errors" {
        let errors = [
            Error::InvalidClientMetadata(String::new()),
            Error::InvalidPrompt(Vec::new()),
            Error::InvalidRequestUri(String::new()),
            Error::InvalidResource(String::new()),
        ];
        return Ok(Outcome::ok(json!(errors.map(|error| (error.php_class(), error.oauth2_code())))));
    }
    if matches!(op, "par.from_id" | "par.from_request_uri") {
        let field = |key: &str| {
            args.get(key).and_then(bytes).ok_or_else(|| Fault::new(format!("auth: expected string for {key}")))
        };
        let prefix = field("prefix")?;
        let result = if op == "par.from_id" {
            Par::from_id(&prefix, &field("id")?)
        } else {
            Par::from_request_uri(&prefix, &field("requestUri")?)
        };
        return Ok(match result {
            Ok(par) => Outcome::ok(json!([bytes_value(par.id()), bytes_value(&par.request_uri())])),
            Err(error) => Outcome::err_bytes(error.php_class(), error.message_bytes()),
        });
    }
    if op == "resources.parse" {
        let list;
        let input = match &args["resources"] {
            Value::Null => Resources::None,
            Value::String(value) => Resources::One(value.as_bytes()),
            Value::Array(values) => {
                let items = values
                    .iter()
                    .map(|value| match value {
                        Value::String(s) => Ok(php_std::Value::from(s.as_str())),
                        Value::Number(n) => {
                            n.as_i64().map(php_std::Value::Int).ok_or_else(|| Fault::new("auth: expected integer"))
                        }
                        _ => Err(Fault::new("auth: unsupported resource fixture type")),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                list = php_std::Array::from_list(items);
                Resources::Many(&list)
            }
            _ => return Err(Fault::new("auth: expected resources")),
        };
        let audience = args["audience"].as_str().map(str::as_bytes);
        let requested = match ResourceIndicators::from(input, audience) {
            Ok(resources) => resources,
            Err(error) => return Ok(Outcome::err_bytes(error.php_class(), error.message_bytes())),
        };
        let granted = php_std::Array::from_list(vec!["https://api.example/".into(), "https://files.example/".into()]);
        let granted = ResourceIndicators::from(Resources::Many(&granted), None).expect("valid granted resources");
        let strings = |values: &[Vec<u8>]| values.iter().map(|s| bytes_value(s)).collect::<Vec<_>>();
        return Ok(Outcome::ok(json!([
            strings(requested.to_vec()),
            strings(&requested.audience(b"default")),
            requested.is_subset_of(&granted),
            requested.equals(&granted),
        ])));
    }
    if op == "redirect.match" {
        let registered = args
            .get("registered")
            .and_then(Value::as_array)
            .ok_or_else(|| Fault::new("auth: expected registered URIs"))?;
        let presented =
            args.get("presented").and_then(bytes).ok_or_else(|| Fault::new("auth: expected presented URI"))?;
        let allow = args.get("allowLoopback").and_then(Value::as_bool).unwrap_or(false);
        let strings = registered.iter().filter_map(bytes).collect::<Vec<_>>();
        let redirects = RedirectUris::from_strings(strings.iter().map(Vec::as_slice));
        let stored = redirects.to_vec().iter().map(|uri| bytes_value(uri)).collect::<Vec<_>>();
        return Ok(Outcome::ok(json!([stored, redirects.matches(&presented, allow)])));
    }
    let prompt =
        args.get("prompt").and_then(Value::as_str).ok_or_else(|| Fault::new("auth: prompt must be a string"))?;
    match op {
        "prompt.try_from" => Ok(Outcome::ok(Prompt::from_name(prompt.as_bytes()).map(Prompt::as_str))),
        "prompts.parse" => {
            let prompts = match Prompts::from_string(prompt.as_bytes()) {
                Ok(prompts) => prompts,
                Err(error) => return Ok(Outcome::err_bytes(error.php_class(), error.message_bytes())),
            };
            Ok(Outcome::ok(json!({"array": prompts.to_vec(), "string": prompts.to_string_value()})))
        }
        "prompts.contains" => {
            let requested = args
                .get("requested")
                .and_then(Value::as_str)
                .ok_or_else(|| Fault::new("auth: requested must be a string"))?;
            let prompts = match Prompts::from_string(prompt.as_bytes()) {
                Ok(prompts) => prompts,
                Err(error) => return Ok(Outcome::err_bytes(error.php_class(), error.message_bytes())),
            };
            let Some(prompt) = Prompt::from_name(requested.as_bytes()) else {
                return Ok(Outcome::err(
                    "ValueError",
                    format!("\"{requested}\" is not a valid backing value for enum Utopia\\Auth\\Enums\\Prompt"),
                ));
            };
            Ok(Outcome::ok(prompts.contains(prompt)))
        }
        _ => Err(Fault::new(format!("auth: unknown operation `{op}`"))),
    }
}

pub fn bench(name: &str) -> Result<Bench, Fault> {
    match name {
        "proof.code" | "proof.token" => {
            let (format, length) = if name == "proof.code" { (ProofFormat::Code, 6) } else { (ProofFormat::Token, 32) };
            Ok(Bench::sync(move || {
                black_box(format.generate(length).expect("OS randomness"));
            }))
        }
        "store.merge" => {
            let encoded = php_std::encoding::base64_encode(br#"{"name":"example","active":true,"scores":[1,2,3]}"#);
            assert_eq!(Store::new().decode(encoded.as_bytes()).encode().expect("valid store"), encoded);
            Ok(Bench::sync(move || {
                black_box(Store::new().decode(black_box(encoded.as_bytes())).encode().expect("valid store"));
            }))
        }
        "client.parse" => {
            let input = b"https://client.example:8443/metadata?version=1";
            let id = ClientIdentifierUrl::from_string(input, false).expect("valid client URL");
            assert_eq!(id.host(), b"client.example");
            assert_eq!(id.as_bytes(), input);
            Ok(Bench::sync(move || {
                let id = ClientIdentifierUrl::from_string(black_box(input), false).expect("valid client URL");
                black_box((id.as_bytes(), id.host()));
            }))
        }
        "details.grants" => {
            let raw = php_std::json::decode(
                br#"[{"type":"files","actions":["read","write"]}]"#,
                Some(true),
                512,
                php_std::json::Flags::NONE,
            )
            .expect("valid details");
            let details = AuthorizationDetails::new(&raw);
            assert!(details.grants(b"files", b"write", b"actions", None));
            Ok(Bench::sync(move || {
                black_box(details.grants(b"files", black_box(b"write"), b"actions", None));
            }))
        }
        "enums.lookup" => {
            let lookup = || {
                (
                    Claim::from_name(black_box("client_id")),
                    Header::from_name(black_box("kid")),
                    AuthorizationDetail::from_name(black_box("actions")),
                )
            };
            assert_eq!(lookup(), (Some(Claim::ClientId), Some(Header::KeyId), Some(AuthorizationDetail::Actions)));
            Ok(Bench::sync(move || {
                black_box(lookup());
            }))
        }
        "metadata.parse" => {
            let id =
                ClientIdentifierUrl::from_string(b"https://client.example/metadata", false).expect("valid client URL");
            let input = br#"{"client_id":"https://client.example/metadata","token_endpoint_auth_method":"none","redirect_uris":["https://client.example/cb","myapp:/callback"]}"#;
            let doc = ClientIdMetadataDocument::from_json(id.clone(), input).expect("valid metadata");
            assert_eq!(
                doc.redirect_uris().to_vec(),
                &[b"https://client.example/cb".to_vec(), b"myapp:/callback".to_vec()]
            );
            Ok(Bench::sync(move || {
                let doc = ClientIdMetadataDocument::from_json(id.clone(), black_box(input)).expect("valid metadata");
                black_box(doc.redirect_uris().to_vec());
            }))
        }
        "par.parse" => {
            let prefix = b"urn:appwrite:oauth2:request:";
            let uri = b"urn:appwrite:oauth2:request:grant123";
            let parsed = Par::from_request_uri(prefix, uri).expect("valid PAR fixture");
            assert_eq!(parsed.id(), b"grant123");
            assert_eq!(parsed.request_uri(), uri);
            Ok(Bench::sync(move || {
                let parsed = Par::from_request_uri(black_box(prefix), black_box(uri)).expect("valid PAR fixture");
                black_box((parsed.id(), parsed.request_uri()));
            }))
        }
        "resources.parse" => {
            let input = php_std::Array::from_list(vec![
                "https://api.example/".into(),
                "https://files.example/".into(),
                "https://api.example/".into(),
            ]);
            let audience = b"https://api.example/";
            let parse = move || {
                ResourceIndicators::from(Resources::Many(black_box(&input)), Some(black_box(audience)))
                    .expect("valid resources")
            };
            assert_eq!(parse().to_vec(), &[b"https://api.example/".to_vec(), b"https://files.example/".to_vec()]);
            Ok(Bench::sync(move || {
                let parsed = parse();
                black_box(parsed.to_vec());
            }))
        }
        "redirect.match" => {
            let uris =
                RedirectUris::from_strings([&b"https://client.example/cb"[..], b"http://localhost:3118/callback"]);
            let presented = b"http://localhost:54155/callback";
            assert!(uris.matches(presented, true));
            assert!(!uris.matches(presented, false));
            Ok(Bench::sync(move || {
                black_box(uris.matches(black_box(presented), true));
            }))
        }
        "prompts.parse" => {
            let input = "login consent select_account consent";
            let parsed = Prompts::from_string(input.as_bytes()).expect("valid prompt fixture");
            assert_eq!(parsed.to_vec(), ["login", "consent", "select_account"]);
            Ok(Bench::sync(move || {
                let parsed = Prompts::from_string(input.as_bytes()).expect("valid prompt fixture");
                black_box((parsed.to_vec(), parsed.to_string_value()));
            }))
        }
        _ => Err(Fault::new(format!("auth: unknown benchmark {name}"))),
    }
}
