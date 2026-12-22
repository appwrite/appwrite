//! Appwrite CE email templates and variable adaptation on top of `utopia_emails::TemplateRegistry`.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;
use utopia_emails::{EmailRenderInput, RenderedMail, TemplateRegistry, escape_html};

/// Embedded CE email templates so the binary also works without `/usr/src/code` on disk.
const CE_TEMPLATES: &[(&str, &str)] = &[
    ("locale/templates/email-base.tpl", include_str!("../../../app/config/locale/templates/email-base.tpl")),
    (
        "locale/templates/email-base-styled.tpl",
        include_str!("../../../app/config/locale/templates/email-base-styled.tpl"),
    ),
    (
        "locale/templates/email-inner-base.tpl",
        include_str!("../../../app/config/locale/templates/email-inner-base.tpl"),
    ),
    ("locale/templates/email-alert.tpl", include_str!("../../../app/config/locale/templates/email-alert.tpl")),
    (
        "locale/templates/email-certificate-failed.tpl",
        include_str!("../../../app/config/locale/templates/email-certificate-failed.tpl"),
    ),
    (
        "locale/templates/email-domain-verified.tpl",
        include_str!("../../../app/config/locale/templates/email-domain-verified.tpl"),
    ),
    (
        "locale/templates/email-export-failed.tpl",
        include_str!("../../../app/config/locale/templates/email-export-failed.tpl"),
    ),
    ("locale/templates/email-magic-url.tpl", include_str!("../../../app/config/locale/templates/email-magic-url.tpl")),
    (
        "locale/templates/email-mfa-challenge.tpl",
        include_str!("../../../app/config/locale/templates/email-mfa-challenge.tpl"),
    ),
    ("locale/templates/email-otp.tpl", include_str!("../../../app/config/locale/templates/email-otp.tpl")),
    (
        "locale/templates/email-session-alert.tpl",
        include_str!("../../../app/config/locale/templates/email-session-alert.tpl"),
    ),
    ("locale/templates/email-smtp-test.tpl", include_str!("../../../app/config/locale/templates/email-smtp-test.tpl")),
    (
        "locale/templates/email-webhook-failed.tpl",
        include_str!("../../../app/config/locale/templates/email-webhook-failed.tpl"),
    ),
];

/// Parameters for rendering a queued mail payload.
pub struct RenderInput<'a> {
    pub subject: &'a str,
    pub body: &'a str,
    pub preview: &'a str,
    pub body_template: &'a str,
    pub variables: &'a BTreeMap<String, String>,
    pub host: &'a str,
    pub year: &'a str,
}

/// Build the default CE template registry with disk fallback enabled for local dev overrides.
pub fn ce_templates() -> TemplateRegistry {
    let mut registry = TemplateRegistry::new().with_default("locale/templates/email-base.tpl").with_disk_fallback(true);
    registry.register_many(CE_TEMPLATES.iter().copied());
    registry
}

/// Build the template registry from embedded CE templates plus any additional templates found
/// under `<rust_assets>/app/config/cloud/templates` or an explicit `templates_dir`.
pub fn load_templates(rust_assets: Option<&str>, templates_dir: Option<&str>) -> Result<TemplateRegistry, String> {
    let mut registry = ce_templates();
    if let Some(assets) = rust_assets.map(str::trim).filter(|s| !s.is_empty()) {
        let cloud_dir = Path::new(assets).join("app/config/cloud/templates");
        if cloud_dir.is_dir() {
            registry.register_dir("cloud/templates", &cloud_dir).map_err(|e| e.to_string())?;
        }
    }
    if let Some(dir) = templates_dir.map(str::trim).filter(|s| !s.is_empty()) {
        registry.register_dir("", dir).map_err(|e| e.to_string())?;
    }
    Ok(registry)
}

/// Render an Appwrite mail using `templates`, injecting `host`, `year`, rich-text `{{b}}`/`{{/b}}`,
/// and Appwrite's `{{unsubscribeLink}}` markup.
pub fn render_mail(templates: &TemplateRegistry, input: &RenderInput<'_>) -> Result<RenderedMail, String> {
    let mut vars = input.variables.clone();
    vars.insert("host".to_owned(), input.host.to_owned());
    vars.insert("year".to_owned(), input.year.to_owned());

    let mut raw_tokens = BTreeMap::new();
    raw_tokens.insert("{{b}}".to_owned(), "<strong>".to_owned());
    raw_tokens.insert("{{/b}}".to_owned(), "</strong>".to_owned());
    let unsubscribe_url = vars.get("unsubscribeUrl").map(String::as_str).unwrap_or("");
    raw_tokens.insert("{{unsubscribeLink}}".to_owned(), unsubscribe_link(unsubscribe_url));

    templates
        .render_email(&EmailRenderInput {
            subject: input.subject,
            body: input.body,
            preview: input.preview,
            layout: input.body_template,
            vars: &vars,
            // Names their owner writes, and a stranger reads: whoever signs up with someone else's
            // address chooses the name that mail greets them with.
            text_vars: &["user", "team", "owner", "project"],
            raw_tokens: &raw_tokens,
        })
        .map_err(|e| e.to_string())
}

/// Convert JSON `variables` object into string values as PHP's `Template::setParam` / `strtr` sees them.
pub fn extract_variables(value: Option<&Value>) -> Result<BTreeMap<String, String>, String> {
    let mut vars = BTreeMap::new();
    let Some(map) = value.and_then(Value::as_object) else {
        return Ok(vars);
    };
    for (key, val) in map {
        if key.contains('.') {
            return Err("$key can't contain a dot \".\" character".to_owned());
        }
        vars.insert(key.clone(), json_to_php_string(val));
    }
    Ok(vars)
}

/// Coerce a JSON scalar value to a PHP string (`true` -> `"1"`, `false`/`null` -> `""`).
pub fn json_to_php_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else if let Some(u) = n.as_u64() {
                u.to_string()
            } else {
                php_std::number::to_string(n.as_f64().unwrap_or(0.0))
            }
        }
        Value::Bool(true) => "1".to_owned(),
        _ => String::new(),
    }
}

/// Render `Appwrite\Alert\Unsubscribe::link()`.
fn unsubscribe_link(url: &str) -> String {
    if url.is_empty() {
        return String::new();
    }
    format!(
        "<td style=\"color: #e8e9f0\"><div style=\"margin: 0 8px\">|</div></td><td><a href=\"{}\">Unsubscribe</a></td>",
        escape_html(url),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_subject_heading_body_preview_and_unsubscribe_link() {
        let mut vars = BTreeMap::new();
        vars.insert("name".to_owned(), "Ada <admin>".to_owned());
        vars.insert("heading".to_owned(), "Hi {{name}}".to_owned());
        vars.insert("unsubscribeUrl".to_owned(), "https://example.test/unsub?a=1&b=2".to_owned());

        let mut templates = TemplateRegistry::new().with_default("base.tpl");
        templates.register(
            "base.tpl",
            "<h1>{{heading}}</h1><pre>{{preview}}{{previewWhitespace}}</pre><main>{{body}}</main>{{unsubscribeLink}}",
        );

        let rendered = render_mail(
            &templates,
            &RenderInput {
                subject: "Welcome <b>{{name}}</b>",
                body: "Hello {{b}}{{name}}{{/b}}",
                preview: "Short preview",
                body_template: "",
                variables: &vars,
                host: "https://console.test",
                year: "2026",
            },
        )
        .unwrap();

        assert_eq!(rendered.subject, "Welcome Ada ");
        assert!(rendered.body.contains("<h1>Hi Ada &lt;admin&gt;</h1>"));
        assert!(rendered.body.contains("<main>Hello <strong>Ada &lt;admin&gt;</strong></main>"));
        assert!(rendered.body.contains("href=\"https://example.test/unsub?a=1&amp;b=2\""));
        assert!(rendered.body.contains("Short preview&#x200C;&nbsp;"));
    }

    #[test]
    fn plain_text_of_verification_recovery_and_invite_mails_carries_the_link() {
        let translations: Value =
            serde_json::from_str(include_str!("../../../app/config/locale/translations/en.json")).unwrap();
        let text = |key: &str| translations[key].as_str().unwrap().to_owned();
        let templates = ce_templates();
        let url = "https://cloud.example.test/verify?userId=u1&secret=s3cr3t&expire=2026-12-31";

        for (kind, extra) in [("verification", ""), ("recovery", ""), ("invitation", "team")] {
            let inner = include_str!("../../../app/config/locale/templates/email-inner-base.tpl")
                .replace("{{body}}", &text(&format!("emails.{kind}.body")))
                .replace("{{hello}}", &escape_html(&text(&format!("emails.{kind}.hello"))))
                .replace("{{footer}}", &escape_html(&text(&format!("emails.{kind}.footer"))))
                .replace("{{thanks}}", &escape_html(&text(&format!("emails.{kind}.thanks"))))
                .replace("{{buttonText}}", &escape_html(&text(&format!("emails.{kind}.buttonText"))))
                .replace("{{signature}}", &escape_html(&text(&format!("emails.{kind}.signature"))));
            let mut vars = BTreeMap::new();
            vars.insert("user".to_owned(), "Ada".to_owned());
            vars.insert("project".to_owned(), "Demo".to_owned());
            vars.insert("redirect".to_owned(), url.to_owned());
            if !extra.is_empty() {
                vars.insert("team".to_owned(), "Core".to_owned());
                vars.insert("owner".to_owned(), "Grace".to_owned());
            }
            let rendered = render_mail(
                &templates,
                &RenderInput {
                    subject: &text(&format!("emails.{kind}.subject")),
                    body: &inner,
                    preview: &text(&format!("emails.{kind}.preview")),
                    body_template: "",
                    variables: &vars,
                    host: "https://console.test",
                    year: "2026",
                },
            )
            .unwrap();

            let plain = utopia_emails::html_to_text(&rendered.body);
            println!("--- {kind} ---\n{plain}\n");
            assert!(plain.contains(&format!(": {url}\n")), "{kind}: link missing in\n{plain}");
            assert!(!plain.contains("&#") && !plain.contains("&amp;"), "{kind}: entity left");
            assert!(!plain.contains('\u{200C}'), "{kind}: preheader padding left");
            assert!(!plain.contains("\n\n\n"), "{kind}: blank lines not collapsed");
        }
    }

    #[test]
    fn verification_mail_holds_no_address_from_the_name_a_stranger_signed_up_with() {
        let translations: Value =
            serde_json::from_str(include_str!("../../../app/config/locale/translations/en.json")).unwrap();
        let text = |key: &str| translations[key].as_str().unwrap().to_owned();
        let inner = include_str!("../../../app/config/locale/templates/email-inner-base.tpl")
            .replace("{{body}}", &text("emails.verification.body"))
            .replace("{{hello}}", &escape_html(&text("emails.verification.hello")))
            .replace("{{footer}}", &escape_html(&text("emails.verification.footer")))
            .replace("{{thanks}}", &escape_html(&text("emails.verification.thanks")))
            .replace("{{buttonText}}", &escape_html(&text("emails.verification.buttonText")))
            .replace("{{signature}}", &escape_html(&text("emails.verification.signature")));
        let url = "https://cloud.example.test/verify?userId=u1&secret=s3cr3t";
        let mut vars = BTreeMap::new();
        vars.insert("user".to_owned(), "Go to https://www.evil.example".to_owned());
        vars.insert("project".to_owned(), "evil.example/login".to_owned());
        vars.insert("redirect".to_owned(), url.to_owned());

        let rendered = render_mail(
            &ce_templates(),
            &RenderInput {
                subject: &text("emails.verification.subject"),
                body: &inner,
                preview: &text("emails.verification.preview"),
                body_template: "",
                variables: &vars,
                host: "https://console.test",
                year: "2026",
            },
        )
        .unwrap();
        let plain = utopia_emails::html_to_text(&rendered.body);

        // Neither part of the mail holds the name's address, and both still greet by it.
        for part in [&rendered.body, &plain] {
            assert!(!part.contains("www.evil") && !part.contains("evil.example"), "{part}");
            assert!(part.replace('\u{200B}', "").contains("Go to https://www.evil.example"), "{part}");
        }
        // The link the server built is whole in both.
        assert!(rendered.body.contains(&format!("href=\"{}\"", escape_html(url))));
        assert!(plain.contains(url), "{plain}");
    }

    #[test]
    fn preloads_cloud_templates_from_rust_assets_without_clobbering_ce_base() {
        let root = std::env::temp_dir().join(format!("worker-mails-assets-{}", std::process::id()));
        let cloud_dir = root.join("app/config/cloud/templates");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&cloud_dir).unwrap();
        std::fs::write(cloud_dir.join("email-base.tpl"), "CLOUD_BASE:{{body}}").unwrap();
        std::fs::write(cloud_dir.join("email-document.tpl"), "{{body}}").unwrap();

        let templates = load_templates(Some(root.to_str().unwrap()), None).unwrap();
        assert_eq!(
            templates.load("/usr/src/code/app/config/cloud/templates/email-base.tpl").unwrap(),
            "CLOUD_BASE:{{body}}"
        );
        assert_eq!(templates.load("/usr/src/code/app/config/cloud/templates/email-document.tpl").unwrap(), "{{body}}");
        assert_ne!(
            templates
                .load("/usr/src/code/vendor/appwrite/server-ce/app/config/locale/templates/email-base.tpl")
                .unwrap(),
            "CLOUD_BASE:{{body}}"
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}
