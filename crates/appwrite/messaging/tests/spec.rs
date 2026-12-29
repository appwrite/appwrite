//! Each route with a Rust handler against the PHP action of the same path
//! (`src/Appwrite/Platform/Modules/Messaging/Http`): method and path, name, SDK method, scopes,
//! groups, the `resourceType` label, no `usage.resource`, and the params in declaration order,
//! for reads and subscribers with their validators.

use std::path::{Path, PathBuf};

use appwrite_core::platform::Module;
use appwrite_messaging::Messaging;

fn php(file: &str) -> String {
    let path: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../src/Appwrite/Platform/Modules/Messaging/Http").join(file);
    std::fs::read_to_string(path).unwrap()
}

/// The quoted strings after each `marker`.
fn quoted(source: &str, marker: &str) -> Vec<String> {
    source.split(marker).skip(1).filter_map(|rest| rest.split_once('\'').map(|(value, _)| value.to_owned())).collect()
}

/// The strings of a label: `'a'` or `['a', 'b']`.
fn label(source: &str, name: &str) -> Vec<String> {
    let marker = format!("->label('{name}', ");
    let Some((_, rest)) = source.split_once(&marker) else { return Vec::new() };
    let value = match rest.strip_prefix('[') {
        Some(list) => list.split_once(']').unwrap().0,
        None => rest.split_once(')').unwrap().0,
    };
    value.split(',').map(|item| item.trim().trim_matches('\'').to_owned()).filter(|item| !item.is_empty()).collect()
}

/// Each `->param(...)`'s name and validator, as `name: Validator(args)`.
fn params(source: &str) -> Vec<String> {
    source
        .split("->param('")
        .skip(1)
        .map(|rest| {
            let (name, rest) = rest.split_once("', ").unwrap();
            let (_, rest) = rest.split_once(", ").unwrap();
            let validator = rest.split_once("new ").unwrap().1;
            // The validator ends where the description starts.
            let validator = validator.split_once("), '").unwrap().0;
            format!("{name}: {validator})")
        })
        .collect()
}

#[test]
fn every_route_is_its_php_action() {
    let files = [
        ("Providers/Mailgun/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Mailgun/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Sendgrid/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Sendgrid/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Ses/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Ses/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Resend/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Resend/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Smtp/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Smtp/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Bird/Email/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Bird/Email/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Mailtrap/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Mailtrap/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Msg91/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Msg91/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Telesign/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Telesign/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Telnyx/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Telnyx/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Textmagic/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Textmagic/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Twilio/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Twilio/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Vonage/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Vonage/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Bird/Sms/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Bird/Sms/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Fcm/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Fcm/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Apns/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Apns/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Appwrite/Create.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Appwrite/Update.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/XList.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Get.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Providers/Delete.php", "RESOURCE_TYPE_PROVIDERS"),
        ("Topics/Create.php", "RESOURCE_TYPE_TOPICS"),
        ("Topics/XList.php", "RESOURCE_TYPE_TOPICS"),
        ("Topics/Get.php", "RESOURCE_TYPE_TOPICS"),
        ("Topics/Update.php", "RESOURCE_TYPE_TOPICS"),
        ("Topics/Delete.php", "RESOURCE_TYPE_TOPICS"),
        ("Topics/Subscribers/Create.php", "RESOURCE_TYPE_SUBSCRIBERS"),
        ("Topics/Subscribers/XList.php", "RESOURCE_TYPE_SUBSCRIBERS"),
        ("Topics/Subscribers/Get.php", "RESOURCE_TYPE_SUBSCRIBERS"),
        ("Topics/Subscribers/Delete.php", "RESOURCE_TYPE_SUBSCRIBERS"),
        ("Messages/Email/Create.php", "RESOURCE_TYPE_MESSAGES"),
        ("Messages/Sms/Create.php", "RESOURCE_TYPE_MESSAGES"),
        ("Messages/Push/Create.php", "RESOURCE_TYPE_MESSAGES"),
        ("Messages/XList.php", "RESOURCE_TYPE_MESSAGES"),
        ("Messages/Targets/XList.php", "RESOURCE_TYPE_MESSAGES"),
        ("Messages/Get.php", "RESOURCE_TYPE_MESSAGES"),
        ("Messages/Email/Update.php", "RESOURCE_TYPE_MESSAGES"),
        ("Messages/Sms/Update.php", "RESOURCE_TYPE_MESSAGES"),
        ("Messages/Push/Update.php", "RESOURCE_TYPE_MESSAGES"),
        ("Messages/Delete.php", "RESOURCE_TYPE_MESSAGES"),
    ];
    let routes: Vec<_> = Messaging.routes().into_iter().filter(|route| route.is_rust() || route.is_ready()).collect();
    assert_eq!(routes.len(), files.len());
    for (route, (file, resource)) in routes.iter().zip(files) {
        let source = php(file);
        assert_eq!(quoted(&source, "->setHttpPath('"), [route.path()], "{file}");
        let method = route.method();
        assert!(source.contains(&format!("setHttpMethod(Action::HTTP_REQUEST_METHOD_{})", method.as_str())), "{file}");
        let name = source.split_once("function getName()").map(|(_, rest)| quoted(rest, "return '")[0].clone());
        assert_eq!(name.as_deref(), Some(route.name()), "{file}");
        // A renamed method has its old name too.
        let sdk: Vec<_> = source.split("new Method(").skip(1).map(|rest| quoted(rest, "name: '")[0].clone()).collect();
        assert!(sdk.iter().any(|name| name == route.sdk_method()), "{file}");
        assert!(quoted(&source, "namespace: '").iter().all(|namespace| namespace == route.namespace()), "{file}");
        assert_eq!(label(&source, "scope"), route.scopes(), "{file}");
        assert_eq!(label(&source, "resourceType"), [resource], "{file}");
        assert_eq!(
            route.labels().resource_type.map(|kind| format!("RESOURCE_TYPE_{}", kind.to_uppercase())).as_deref(),
            Some(resource),
            "{file}"
        );
        assert!(label(&source, "usage.resource").is_empty() && route.labels().usage_resource.is_empty(), "{file}");
        assert!(source.contains("->groups(['api', 'messaging'])"), "{file}");
        let spec = route.spec().expect("SDK metadata");
        let names: Vec<_> =
            spec["params"].as_array().unwrap().iter().map(|param| param["name"].as_str().unwrap()).collect();
        assert_eq!(names, quoted(&source, "->param('"), "{file}");
        if method != "GET" && resource != "RESOURCE_TYPE_SUBSCRIBERS" {
            continue;
        }
        let declared: Vec<_> = spec["params"]
            .as_array()
            .unwrap()
            .iter()
            .map(|param| {
                let name = param["name"].as_str().unwrap();
                let validator = param["validator"].as_str().unwrap();
                let argument = match validator {
                    "CustomId" => {
                        assert_eq!(param["injections"][0], "dbForProject", "{file}");
                        "false, $dbForProject->getMaxUidLength()".to_owned()
                    }
                    "UID" => {
                        assert_eq!(param["injections"][0], "dbForProject", "{file}");
                        "$dbForProject->getMaxUidLength()".to_owned()
                    }
                    "Boolean" => "true".to_owned(),
                    "Text" => param["max"].to_string(),
                    _ => String::new(),
                };
                format!("{name}: {validator}({argument})")
            })
            .collect();
        assert_eq!(declared, params(&source), "{file}");
    }
}
