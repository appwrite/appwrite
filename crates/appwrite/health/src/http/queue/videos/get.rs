use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

use crate::http::queue::{HealthQueue, Threshold, size};

params! { Params {
    threshold: param!("threshold", Threshold, "Queue size threshold. When hit (equal or higher), endpoint returns server error. Default value is 5000."),
} }

pub(crate) const ROUTE: Route = route!(
    Method::GET, "/v1/health/queue/videos", namespace: "", name: "getQueueVideos", sdk: "",
    scopes: &["health.read"], groups: &[Group::Api, Group::Health], labels: Labels::NONE,
    summary: "Get videos queue",
    description: "",
    group: "",
    auth: &[],
    params: Params, responses: &[ok!("healthQueue")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let queue = ctx.config().queue_videos.clone();
    let size = size(ctx, &queue, params.threshold, false).await?;
    Ok(ctx.ok(&HealthQueue { size }))
}
