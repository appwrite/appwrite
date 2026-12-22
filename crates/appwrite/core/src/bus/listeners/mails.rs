//! PHP: `src/Appwrite/Bus/Listeners/Mails.php`.

use serde_json::{Map, Value as Json};
use utopia_database::Query;
use utopia_database::datetime::Timestamp;

use crate::bus::events::SessionCreated;
use crate::bus::{Event, Listener};
use crate::mail::{self, Mail};
use crate::platform::{BoxFuture, Context};
use crate::{Error, Result};

/// `SESSION_PROVIDER_MAGIC_URL` and `SESSION_PROVIDER_TOKEN`: with an `email` factor, the
/// sign-ins an emailed code or link opened.
const EMAILED: [&str; 2] = ["magic-url", "token"];

/// Sends session alert emails.
pub struct Mails;

impl Listener for Mails {
    fn name(&self) -> &'static str {
        "mails"
    }

    fn events(&self) -> &'static [&'static str] {
        &[SessionCreated::NAME]
    }

    /// Its one effect is a job, which a shadow process refuses and a dry run records.
    fn shadow(&self) -> bool {
        true
    }

    fn handle<'a>(&'a self, context: &'a mut Context, event: &'a dyn Event) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            match (event as &dyn std::any::Any).downcast_ref::<SessionCreated>() {
                Some(event) => session_alert(context, event).await,
                None => Ok(()),
            }
        })
    }
}

/// Tells the account's owner of a sign-in, when the project sends session alerts and this is
/// not the account's first session, nor one an emailed code or link opened.
async fn session_alert(context: &mut Context, event: &SessionCreated) -> Result<()> {
    if !context.project.auth("sessionAlerts").is_some_and(php_std::value::truthy) {
        return Ok(());
    }
    let SessionCreated { user, session, .. } = event;
    let Some(email) = user.email.clone().filter(|e| !e.is_empty() && e != "0") else { return Ok(()) };
    let provider = session.provider.as_deref().unwrap_or("");
    if EMAILED.contains(&provider) && session.factors.iter().any(|f| f == "email") {
        return Ok(());
    }
    let db = context.db()?;
    let context = &*context;
    let text = |key: &str, default: Option<&str>| context.state.translations.text(&event.locale, key, default);
    if db.count("sessions", vec![Query::equal("userId", [user.id.as_str()])], None).await? == 1 {
        return Ok(());
    }
    let Some(base) = mail::base_template(&context.project) else {
        return Err(Error::internal("Invalid template path"));
    };
    let smtp_enabled = mail::smtp(&context.project).is_some();
    // Custom templates require custom SMTP.
    let custom =
        if smtp_enabled { mail::custom_template(context, "email.sessionAlert", &event.locale) } else { Map::new() };
    let branded = base == mail::BRANDED;
    let subject = match custom.get("subject").filter(|s| !s.is_null()) {
        Some(subject) => php_std::value::to_string(subject).unwrap_or_default(),
        None => text("emails.sessionAlert.subject", None),
    };
    let preview = text("emails.sessionAlert.preview", None);
    let body = match custom.get("message").filter(|m| !php_std::value::empty(m)) {
        Some(message) => php_std::value::to_string(message).unwrap_or_default(),
        None => {
            let mut template = mail::template_file(context, "email-session-alert.tpl")?;
            for key in ["hello", "body", "listDevice", "listIpAddress", "listCountry", "footer", "thanks", "signature"]
            {
                template =
                    template.param(&format!("{{{{{key}}}}}"), &text(&format!("emails.sessionAlert.{key}"), None), true);
            }
            template.render()
        }
    };
    let truthy = |value: &Option<String>| value.clone().filter(|v| php_std::value::truthy(&Json::String(v.clone())));
    let client =
        truthy(&session.client_name).or_else(|| truthy(&session.user_agent)).unwrap_or_else(|| "UNKNOWN".to_owned());
    let now = Timestamp::now().format();
    let unknown = text("locale.country.unknown", None);
    let country = text(&format!("countries.{}", session.country_code.as_deref().unwrap_or("")), Some(&unknown));
    let mut variables = Map::new();
    variables.insert("direction".into(), Json::String(text("settings.direction", None)));
    variables.insert("date".into(), Json::String(month_day(&now)));
    // PHP's `format('YYYY')`: the year, four times.
    variables.insert("year".into(), Json::String(now[..4].repeat(4)));
    variables.insert("time".into(), Json::String(now[11..19].to_owned()));
    variables.insert("user".into(), Json::String(user.name.clone().unwrap_or_default()));
    variables.insert("project".into(), mail::project_name(context));
    variables.insert("device".into(), Json::String(client));
    variables.insert("ipAddress".into(), session.ip.clone().map(Json::String).unwrap_or(Json::Null));
    variables.insert("country".into(), Json::String(country));
    let platform = context.state.config.platform.clone();
    if branded {
        mail::branded_variables(&platform, &mut variables);
    }
    let mail = Mail {
        recipient: email,
        name: String::new(),
        subject,
        template: mail::TEMPLATE_SESSION_ALERT,
        body_template: format!(
            "{}/src/Appwrite/Bus/Listeners/../../../../app/config/locale/templates/{base}.tpl",
            context.state.config.php_root()
        ),
        body,
        preview,
        smtp: mail::alert_smtp(context, &custom),
        variables,
        custom_mail_options: if branded { mail::platform_sender(&platform) } else { Map::new() },
        headers: Map::new(),
    };
    let message = mail.message(&context.project, &platform);
    let queue = context.state.config.queue_mails.as_str();
    context.state.publisher.publish_value(queue, message).await.map_err(|error| {
        tracing::warn!(error, queue, "queue publish failed");
        Error::internal(error)
    })
}

/// `format('F j')` of a `Y-m-d H:i:s.v` date: `December 6`.
fn month_day(date: &str) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let month: usize = date.get(5..7).and_then(|m| m.parse().ok()).unwrap_or(1);
    let day: u32 = date.get(8..10).and_then(|d| d.parse().ok()).unwrap_or(1);
    format!("{} {day}", MONTHS[month.clamp(1, 12) - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_alert_dates_as_php_formats_them() {
        assert_eq!(month_day("2026-12-06 13:45:12.123"), "December 6");
        assert_eq!(month_day("2026-01-31 00:00:00.000"), "January 31");
    }
}
