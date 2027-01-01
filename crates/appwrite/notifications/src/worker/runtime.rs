//! Delivers platform notifications from the notifications queue.

use std::{process::ExitCode, sync::Arc, time::Duration};

use super::{Dispatch, Failure as DispatchFailure, Message, Recipient};
use super::{console, mail::MailboxSender, push::Providers, webhook};
use appwrite_core::Result;
use appwrite_core::config::Config;
use appwrite_core::database::Project;
use appwrite_core::platform::{Hooks, State};
use serde_json::Value;
use utopia_client::{Client, HyperAdapter, IpRange, PublicInternet};
use utopia_database::{Authorization, Database};
use utopia_dns::lookup::{PublicHostname, Recursive};
use utopia_dsn::Dsn;
use utopia_emails::{SmtpConfig, SmtpTransport, TemplateRegistry, Transport};
use utopia_messaging::{
    Adapter, Push,
    push::{Apns, Fcm, Mock},
};
use utopia_queue::{Consume, Delivery, Worker};
use utopia_span::{Failure, Span, Stdout, Task};
use utopia_system::{env, env_or};

const QUEUE: &str = "v1-notifications";
const SERVICE: &str = "notifications";
const FLUSH: Duration = Duration::from_secs(2);

pub type MailPolicy = Box<dyn Fn(&Message<'_>) -> Result<(), DispatchFailure> + Send + Sync>;

#[derive(Default)]
pub struct Options {
    pub platform_transport: Option<Arc<dyn Transport>>,
    pub validate_mail: Option<MailPolicy>,
}

pub fn run(config: Config, hooks: Arc<dyn Hooks>, options: Options) -> ExitCode {
    let worker: appwrite_worker::QueueWorkerConfig = match appwrite_worker::load() {
        Ok(config) => config,
        Err(error) => {
            Span::set_exporters(vec![Arc::new(Stdout::new())]);
            Span::new("process.start").finish_with(None, Some(Failure::from_error(&error)));
            return ExitCode::FAILURE;
        }
    };
    let common = &worker.worker;
    Span::set_storage(Some(Arc::new(Task::new())));
    Span::set_exporters(appwrite_worker::exporters(common));
    let queue = env_or("_APP_NOTIFICATIONS_QUEUE_NAME", QUEUE);
    let queue = env_or("_APP_QUEUE_NAME", &queue);
    let start = appwrite_worker::span(common, &queue, "process.start");
    let meters = match appwrite_worker::meters(common, SERVICE) {
        Ok(meters) => meters,
        Err(error) => {
            start.finish_with(None, Some(error));
            Span::flush(FLUSH);
            return ExitCode::FAILURE;
        }
    };
    let telemetry = appwrite_worker::telemetry(meters.as_ref());
    let code = match serve(&worker, &queue, &start, config, hooks, options, telemetry) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            start.finish_with(None, Some(error));
            ExitCode::FAILURE
        }
    };
    if let Some(meters) = meters {
        let _ = meters.shutdown();
    }
    Span::flush(FLUSH);
    code
}

fn serve(
    worker_config: &appwrite_worker::QueueWorkerConfig,
    queue: &str,
    start: &Span,
    mut config: Config,
    hooks: Arc<dyn Hooks>,
    options: Options,
    telemetry: Arc<dyn appwrite_worker::Telemetry>,
) -> Result<(), Failure> {
    let common = &worker_config.worker;
    let (concurrency, prefetch) = worker_config.queue.limits(&config.edition, 1)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| Failure::from_error(&error))?;
    runtime.block_on(async {
        let stop = utopia_queue::shutdown().map_err(|error| Failure::from_error(&error))?;
        config.telemetry_service = SERVICE.to_owned();
        let connections = env_or("_APP_CONNECTIONS_QUEUE", "");
        let connection = env_or("_APP_CONNECTIONS_QUEUE_NOTIFICATIONS", "queue");
        let dsn = if connection.contains("://") {
            connection.into_owned()
        } else {
            match utopia_dsn::list::named(&connections, &connection) {
                "" if connection == "queue" => config.redis.queue.url(),
                "" => return Err(Failure::new("process.start", "Notifications queue connection is missing")),
                dsn => dsn.to_owned(),
            }
        };
        let state = State::new_with_telemetry(config, hooks, Some(telemetry))
            .await
            .map_err(|error| Failure::from_error(error.as_ref()))?;
        let channels = Channels::new(state, options)?;
        let worker = Worker::connect(&dsn, queue).await.map_err(|error| Failure::from_error(&error))?;
        let action = if channels.state.config.edition == "cloud" {
            "worker.notifications".to_owned()
        } else {
            format!("worker.{queue}")
        };
        start.finish();
        worker
            .run(
                Consume::fixed(concurrency, prefetch),
                stop,
                |error| {
                    appwrite_worker::span(common, queue, &action).finish_with(None, Some(Failure::from_error(&error)))
                },
                async |delivery| Task::scope(handle(queue, &action, &channels, delivery)).await,
            )
            .await;
        appwrite_worker::span(common, queue, "process.stop").finish();
        Ok(())
    })
}

async fn handle(
    queue: &str,
    action: &str,
    channels: &Channels,
    delivery: &Delivery,
) -> Result<(), utopia_queue::Failure> {
    let span = Span::init(action, None);
    span.set("queue.name", queue);
    span.set("message.id", delivery.envelope.pid.as_str());
    span.set("message.attempt", i64::try_from(delivery.attempts.saturating_add(1)).unwrap_or(i64::MAX));
    let payload = &delivery.envelope.payload;
    match channels.process(payload).await {
        Ok(()) => {
            span.finish();
            Ok(())
        }
        Err(failure) => {
            span.finish_with(None, Some(Failure::from_error(&failure.error)));
            Err(if failure.permanent { utopia_queue::Failure::Permanent } else { utopia_queue::Failure::Retry })
        }
    }
}

struct Channels {
    state: State,
    mail: MailboxSender,
    push: Providers,
    webhooks: Client,
    validate_mail: Option<MailPolicy>,
}

impl Channels {
    fn new(state: State, options: Options) -> Result<Self, Failure> {
        let ranges = env_or("_APP_ALLOWED_INTERNAL_ADDRESSES", "");
        let ranges = ranges
            .split(',')
            .map(str::trim)
            .filter(|range| !range.is_empty())
            .map(IpRange::parse)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| Failure::from_error(&error))?;
        let destinations = PublicInternet::with_allowed(ranges);
        let webhooks = Client::with_adapter(HyperAdapter::default()).with_destinations(Arc::new(destinations.clone()));
        let default_dns = env_or("_APP_DNS", "8.8.8.8");
        let dns = env_or("_APP_DNS_EXTERNAL", &default_dns);
        let servers = dns.split(',').map(str::trim).filter(|server| !server.is_empty()).collect::<Vec<_>>();
        let hostname =
            PublicHostname::new(destinations, Recursive::new(&servers).map_err(|error| Failure::from_error(&error))?);
        let host = env("_APP_SMTP_HOST");
        let platform = host.map(|host| -> Arc<dyn Transport> {
            if let Some(transport) = options.platform_transport {
                return transport;
            }
            Arc::new(SmtpTransport::new(SmtpConfig {
                host,
                port: env("_APP_SMTP_PORT").and_then(|port| port.parse().ok()).unwrap_or(25),
                username: env("_APP_SMTP_USERNAME").unwrap_or_default(),
                password: env("_APP_SMTP_PASSWORD").unwrap_or_default(),
                secure: env("_APP_SMTP_SECURE").unwrap_or_default(),
                x_mailer: "Appwrite Mailer".into(),
                keep_alive: true,
                ..SmtpConfig::default()
            }))
        });
        let mut templates = TemplateRegistry::new().with_default("locale/templates/email-base.tpl");
        templates
            .register_dir("locale/templates", state.config.asset("app/config/locale/templates"))
            .map_err(|error| Failure::from_error(&error))?;
        let mail = MailboxSender { platform, hostname, templates };
        let push = Providers {
            apns: provider("_APP_NOTIFICATIONS_PUSH_APNS", "apns")?,
            fcm: provider("_APP_NOTIFICATIONS_PUSH_FCM", "fcm")?,
        };
        Ok(Self { state, mail, push, webhooks, validate_mail: options.validate_mail })
    }

    async fn process(&self, payload: &Value) -> Result<(), DispatchFailure> {
        let database = self.state.databases.platform(Arc::new(Authorization::default()))?;
        let context = &payload["project"];
        let id = context["$id"].as_str().unwrap_or_default();
        let project = match id {
            "" => Project::empty(),
            Project::CONSOLE => Project::console(&self.state.config.region),
            id => {
                let row = database
                    .authorization()
                    .skip(database.get_document("projects", id, Vec::new(), false))
                    .await
                    .map_err(appwrite_core::Error::from)?;
                let project = Project::from(&row);
                let sequence = context["$sequence"].as_str().filter(|sequence| !sequence.is_empty());
                if sequence.is_some_and(|sequence| sequence != project.sequence) { Project::empty() } else { project }
            }
        };
        super::process(&database, &project, payload, self).await
    }
}

impl Dispatch for Channels {
    async fn deliver(
        &self,
        database: &Database,
        project: &Project,
        message: &Message<'_>,
        recipient: &Recipient,
    ) -> Result<bool, DispatchFailure> {
        match recipient.channel.as_str() {
            "email" => {
                if let Some(validate) = &self.validate_mail {
                    validate(message)?;
                }
                self.mail.deliver(&self.state, project, message, recipient).await
            }
            "webhook" => {
                webhook::deliver(&self.webhooks, message, recipient).await?;
                Ok(true)
            }
            "push" => {
                self.push.deliver(database, project, message, recipient).await?;
                Ok(false)
            }
            "console" => {
                console::deliver(&self.state, database, project, message, recipient).await?;
                Ok(false)
            }
            channel => {
                Err(appwrite_core::Error::internal(format!("Unsupported notification channel: {channel}")).into())
            }
        }
    }
}

fn provider(variable: &str, scheme: &str) -> Result<Option<Arc<dyn Adapter<Push>>>, Failure> {
    let Some(raw) = env(variable) else { return Ok(None) };
    configure_provider(&raw, &env_or(&format!("{variable}_KEY"), ""), scheme)
        .map(Some)
        .ok_or_else(|| Failure::new("process.configuration", format!("Invalid {variable}")))
}

fn configure_provider(raw: &str, key: &str, scheme: &str) -> Option<Arc<dyn Adapter<Push>>> {
    let dsn = Dsn::parse(raw).ok()?;
    let text = |value: Option<&[u8]>| String::from_utf8_lossy(value.unwrap_or_default()).into_owned();
    match (dsn.scheme(), scheme) {
        ("apns", "apns") => Some(Arc::new(Apns::new(
            key.into(),
            text(dsn.user()),
            text(dsn.password()),
            dsn.host().into(),
            dsn.param("sandbox").ok().flatten() == Some(b"true"),
        ))),
        ("fcm", "fcm") => {
            let account: Value = serde_json::from_str(key).ok()?;
            if account["project_id"].as_str() != Some(dsn.host()) {
                return None;
            }
            Some(Arc::new(Fcm::new(key).ok()?))
        }
        ("mock", _) => {
            let port = dsn.port().map(|port| format!(":{port}")).unwrap_or_default();
            let path = String::from_utf8_lossy(dsn.path());
            let endpoint = format!("http://{}{port}/{path}", dsn.host());
            Some(Arc::new(Mock { client: Client::with_adapter(HyperAdapter::default()), endpoint }))
        }
        _ => None,
    }
}
