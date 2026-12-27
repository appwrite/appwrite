use super::{Field, grants};
use crate::model::Migration;
use appwrite_core::database::{documents, unique_id};
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, Context, Reply};
use appwrite_core::{Error, ErrorType, Result};
use serde_json::{Value, json};
use utopia_database::{Document, Value as Attribute};
use utopia_http::StatusCode;
use utopia_validators::object::{ArrayList, Hostname, Integer, Text, Url, Validator, WhiteList};

pub(super) struct Resources(pub &'static str, pub &'static [&'static str], pub bool);
impl Parameter for Resources {
    fn metadata(&self) -> Value {
        Field::Resources(self.0, self.1, self.2).metadata()
    }
}
impl Input for Resources {
    type Output = Vec<String>;
    fn read(&self, ctx: &mut Context, name: &str) -> Result<Self::Output> {
        let values = if self.2 { WhiteList::strict(self.1) } else { WhiteList::new(self.1) };
        let items = ctx.required(name, &ArrayList::new(values, 0))?;
        let values = match items {
            Value::Array(values) => values,
            Value::Object(object) => object.into_values().collect(),
            _ => return Err(Error::new(ErrorType::GeneralArgumentInvalid)),
        };
        values
            .into_iter()
            .map(|value| value.as_str().map(str::to_owned).ok_or_else(|| Error::new(ErrorType::GeneralArgumentInvalid)))
            .collect()
    }
}

pub(super) struct Endpoint;
impl Parameter for Endpoint {
    fn metadata(&self) -> Value {
        Field::Endpoint.metadata()
    }
}
impl Input for Endpoint {
    type Output = String;
    fn read(&self, ctx: &mut Context, name: &str) -> Result<String> {
        ctx.required_str(name, &Url::default())
    }
}

pub(super) struct OnDuplicate;
impl Parameter for OnDuplicate {
    fn metadata(&self) -> Value {
        Field::OnDuplicate.metadata()
    }
}
impl Input for OnDuplicate {
    type Output = String;
    fn read(&self, ctx: &mut Context, name: &str) -> Result<String> {
        Ok(ctx
            .optional_str(name, "fail", &WhiteList::new(&["fail", "skip", "overwrite"]))?
            .unwrap_or_else(|| "fail".to_owned()))
    }
}

pub(super) struct Password;
impl Parameter for Password {
    fn metadata(&self) -> Value {
        Field::Password.metadata()
    }
}
impl Input for Password {
    type Output = String;
    fn read(&self, ctx: &mut Context, name: &str) -> Result<String> {
        ctx.required_str(name, &Text::new(512))
    }
}

pub(super) struct Port;
impl Parameter for Port {
    fn metadata(&self) -> Value {
        Field::Port.metadata()
    }
}
impl Input for Port {
    type Output = i64;
    fn read(&self, ctx: &mut Context, name: &str) -> Result<i64> {
        let value = ctx.optional(name, 5432.into(), &Integer { loose: true, ..Default::default() })?;
        value
            .as_i64()
            .or_else(|| value.as_str()?.parse().ok())
            .ok_or_else(|| Error::new(ErrorType::GeneralArgumentInvalid))
    }
}

pub(super) fn host(url: &str) -> String {
    php_std::url::parse_url(url.as_bytes())
        .and_then(|url| url.host().map(|host| String::from_utf8_lossy(&host).into_owned()))
        .unwrap_or_default()
}

fn configured_host(setting: &str) -> String {
    let value = utopia_system::env_or(setting, "");
    let value = value.trim();
    if value.contains("://") { host(value) } else { host(&format!("http://{value}")) }.to_lowercase()
}

pub(super) fn deployment(host: &str) -> bool {
    let mut hosts = Vec::new();
    let domain = configured_host("_APP_DOMAIN");
    if !domain.is_empty() {
        hosts.push(format!("*.{domain}"));
        hosts.push(domain);
    }
    let internal = configured_host("_APP_MIGRATION_HOST");
    if !internal.is_empty() {
        hosts.push(internal);
    }
    !hosts.is_empty() && Hostname::new(hosts).is_valid(&Value::String(host.to_lowercase()))
}

pub(super) async fn public(host: &str) -> Result<()> {
    appwrite_core::validators::public_url::resolve(host)
        .await?
        .map_err(|why| Error::with_message(ErrorType::GeneralArgumentInvalid, why))
}

pub(super) async fn enqueue(ctx: &ActionContext<'_>, migration: Value) -> Result<()> {
    ctx.enqueue_required(
        &ctx.config().queue_migrations,
        &json!({
            "project":ctx.project().message_payload(),
            "migration":migration,
            "platform":ctx.config().platform,
        }),
    )
    .await
}

pub(super) async fn create(
    ctx: &mut ActionContext<'_>,
    source: &str,
    resources: &[String],
    credentials: Value,
    mut options: Value,
) -> Result<Reply> {
    options["scopes"] = json!(grants::authorize(ctx, resources, None)?);
    let row = Document::from_pairs([
        ("$id", Attribute::from(unique_id().as_str())),
        ("status", Attribute::from("pending")),
        ("stage", Attribute::from("init")),
        ("source", Attribute::from(source)),
        ("destination", Attribute::from("Appwrite")),
        ("credentials", Attribute::from_json(&credentials)),
        ("resources", documents::strings(resources)),
        ("statusCounters", Attribute::from("{}")),
        ("resourceData", Attribute::from("{}")),
        ("errors", documents::strings(&[])),
        ("options", Attribute::from_json(&options)),
    ])?;
    persist(ctx, row).await
}

pub(super) async fn persist(ctx: &mut ActionContext<'_>, row: Document) -> Result<Reply> {
    let db = ctx.db()?;
    ctx.commit();
    let saved = db.create_document("migrations", row).await?;
    ctx.event_param("migrationId", saved.id().to_owned());
    enqueue(ctx, php_std::Value::Array(saved.plain_copy()).to_json()).await?;
    let mut migration = Migration::from(&saved);
    migration.render(ctx.render());
    let mut response = ctx.ok(&migration);
    response.set_status(StatusCode::ACCEPTED);
    Ok(response)
}

pub(super) struct Label(pub &'static str);
impl Parameter for Label {
    fn metadata(&self) -> Value {
        Field::Label(self.0).metadata()
    }
}
impl Input for Label {
    type Output = String;
    fn read(&self, ctx: &mut Context, name: &str) -> Result<String> {
        ctx.required_str(name, &utopia_validators::object::Label)
    }
}

pub(super) struct Database;
impl Parameter for Database {
    fn metadata(&self) -> Value {
        Field::Database.metadata()
    }
}
impl Input for Database {
    type Output = String;
    fn read(&self, ctx: &mut Context, name: &str) -> Result<String> {
        use utopia_validators::object::{AnyOf, Identifier, Label, Type};
        ctx.required_str(name, &AnyOf::with_type(vec![Box::new(Identifier::new(63)), Box::new(Label)], Type::String))
    }
}
