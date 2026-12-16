//! Queue messages produced by Appwrite's Messaging publisher.
#![forbid(unsafe_code)]

use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Job {
    External {
        project: Project,
        #[serde(rename = "messageId")]
        message_id: String,
    },
    Internal {
        project: Project,
        recipients: Vec<String>,
        message: Value,
    },
}

#[derive(Deserialize)]
pub struct Project {
    #[serde(rename = "$id")]
    pub id: String,
    #[serde(rename = "$sequence")]
    pub sequence: Option<String>,
}

pub mod accounting;
pub mod config;
pub mod providers;

pub fn text<'a>(object: &'a Value, key: &str) -> &'a str {
    object[key].as_str().unwrap_or_default()
}
pub mod email;
pub mod mqtt;
pub mod recipients;

pub trait Effects: Sync {
    fn push(
        &self,
        name: &str,
        c: &Value,
        o: &Value,
    ) -> Result<std::sync::Arc<dyn utopia_messaging::Adapter<utopia_messaging::Push>>, utopia_messaging::Error> {
        providers::push(name, c, o)
    }
    fn email(
        &self,
        name: &str,
        c: &Value,
        o: &Value,
        dns: &utopia_smtp::PublicHostname,
    ) -> impl Future<Output = Result<email::Email, &'static str>> {
        email::Email::new(name, c, o, dns)
    }
    fn report(&self, _totals: &accounting::Totals) {}
    fn project(&self) -> &Value;
    fn usage(&self, usage: Value) -> impl Future<Output = Result<(), &'static str>> + Send;
    fn mqtt(&self, envelope: Value) -> impl Future<Output = Result<(), &'static str>> + Send;
}
pub mod claim;
pub mod dispatch;

use utopia_queue::Failure;

pub async fn external(
    db: &utopia_database::Database,
    id: &str,
    effects: &impl Effects,
    dns: &utopia_smtp::PublicHostname,
    key: &str,
) -> Result<(), Failure> {
    let Some(message) = claim::acquire(db, id).await.map_err(|_| Failure::Retry)? else { return Ok(()) };
    let result = dispatch::external(db, &message, effects, dns, key).await;
    let failed = result.is_err();
    let fields = result.unwrap_or_else(accounting::failure);
    // Retrying dispatch here could repeat both delivery and accounting.
    for delay in [0, 25, 100] {
        if delay != 0 {
            tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
        }
        if claim::complete(db, &message, &fields).await.is_ok() {
            return if failed { Err(Failure::Permanent) } else { Ok(()) };
        }
    }
    Err(Failure::Permanent)
}

pub async fn internal(
    db: &utopia_database::Database,
    retention: u64,
    adapter: &providers::SmsRoute,
    project: &str,
    from: &str,
    message: &Value,
    to: &[String],
) -> Result<(), Failure> {
    let id = text(message, "$id");
    if !claim::eligible(id, retention) {
        return Err(Failure::Permanent);
    }
    if !claim::reserve_sms(db, id).await.map_err(|_| Failure::Retry)? {
        return Ok(());
    }
    let mut sms = utopia_messaging::Sms {
        content: text(&message["data"], "content").into(),
        from: Some(from.into()),
        origin: Some("internal".into()),
        ..Default::default()
    };
    sms.metadata.insert("UUID".into(), project.into());
    let response = utopia_messaging::send(adapter.as_ref(), &sms, to).await.map_err(|_| Failure::Permanent)?;
    if response.results.iter().any(|r| matches!(r.status, utopia_messaging::Status::Unconfirmed(_))) {
        return Err(Failure::Permanent);
    }
    Ok(())
}
