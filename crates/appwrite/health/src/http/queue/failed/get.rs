use appwrite_core::config::Config;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, Context, Group, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use serde_json::{Value, json};
use utopia_http::Method;
use utopia_validators::object::WhiteList;

use crate::http::queue::{HealthQueue, Threshold, size};

/// The queues whose failed jobs can be asked for, as PHP lists them.
fn queues(config: &Config) -> [&str; 15] {
    [
        &config.queue_databases,
        &config.queue_deletes,
        &config.queue_audits,
        &config.queue_mails,
        &config.queue_functions,
        &config.queue_stats_resources,
        &config.queue_usage,
        &config.queue_webhooks,
        &config.queue_certificates,
        &config.queue_builds,
        &config.queue_screenshots,
        &config.queue_messaging,
        &config.queue_migrations,
        &config.queue_notifications,
        &config.queue_videos,
    ]
}

/// `new WhiteList($names, true)`: a queue's name exactly as configured, case included.
struct Name;

impl Input for Name {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let validator = WhiteList::strict(&queues(&context.state.config));
        context.required_str(name, &validator)
    }
}

impl Parameter for Name {
    fn metadata(&self) -> Value {
        json!({
            "default": "", "validator": "WhiteList", "strict": true, "enum": {"name": "HealthQueueName"},
            "values": [
                "v1-database", "v1-deletes", "v1-audits", "v1-mails", "v1-functions", "v1-stats-resources",
                "v1-stats-usage", "v1-webhooks", "v1-certificates", "v1-builds", "v1-screenshots", "v1-messaging",
                "v1-migrations", "v1-notifications", "v1-videos",
            ],
        })
    }
}

params! { Params {
    name: param!("name", Name, "The name of the queue"),
    threshold: param!("threshold", Threshold, "Queue size threshold. When hit (equal or higher), endpoint returns server error. Default value is 5000."),
} }

pub(crate) const ROUTE: Route = route!(
    Method::GET, "/v1/health/queue/failed/:name", namespace: "", name: "getFailedJobs", sdk: "",
    scopes: &["health.read"], groups: &[Group::Api, Group::Health], labels: Labels::NONE,
    summary: "Get number of failed queue jobs",
    description: "",
    group: "",
    auth: &[],
    params: Params, responses: &[ok!("healthQueue")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let size = size(ctx, &params.name, params.threshold, true).await?;
    Ok(ctx.ok(&HealthQueue { size }))
}
