//! The auth hook's app integrity check (PHP: `app/controllers/shared/api.php`,
//! the `api` group's auth hook, step 8c).

use crate::Result;
use crate::error::{Error, ErrorType};
use crate::event::{self, Metric};
use crate::integrity::{self, Mode, Provider};
use crate::platform::context::Context;
use crate::platform::hooks::init::usage_context::RequestInfo;

/// Refuses a client request without a valid integrity token when the project
/// enforces them, and keeps the metric of one let through for [`publish`].
///
/// One mode covers every platform: a client picks its own `Origin`, so a
/// switch per platform would let it claim one without a check. Keys,
/// privileged users and JWTs that sign a user of this project in (minted from
/// a session that was itself checked) are trusted, as are routes a browser
/// opens without headers (OAuth2 redirects and file or avatar URLs) and routes
/// outside the SDKs. A JWT that signs nobody in is not trusted.
pub(super) async fn check(context: &mut Context) -> Result<()> {
    let mode = Mode::of(&context.project);
    let route = &context.route;
    // As `Route::spec()` tells them apart. An SDK route that declares no
    // contract is checked: nothing says a browser opens it.
    let sdk = !route.namespace().is_empty() || !route.sdk_method().is_empty();
    let opened =
        route.labels().contract.is_some_and(|contract| matches!(contract.method_type, Some("webAuth" | "location")));
    let jwt = !context.request.header_or_empty("x-appwrite-jwt").is_empty() && context.user.is_some();
    if mode == Mode::Disabled
        || !sdk
        || opened
        || !route.labels().integrity
        || jwt
        || context.is_privileged()
        || context.is_key()
    {
        return Ok(());
    }
    let token = context.request.header_line_or("x-appwrite-integrity", "");
    let provider = integrity::verify(&token, &context.project, &context.platform_db()?).await?;
    if provider.is_none() && mode == Mode::Enforced {
        return Err(Error::new(ErrorType::IntegrityTokenInvalid));
    }
    // Debug tokens pass but are counted apart.
    context.integrity = Some(match provider {
        None => "integrity.unverified",
        Some(Provider::Debug) => "integrity.debug",
        Some(_) => "integrity.verified",
    });
    Ok(())
}

/// Publishes the metric of [`check`] in a message of its own: the shutdown
/// hook that publishes request usage is skipped when the request fails. Its
/// status and resource are empty, as PHP publishes it before either is set.
/// Not in shadow mode, but for a dry run, which records the message.
pub(in crate::platform) async fn publish(context: &Context, metric: &'static str) {
    let dry_run = crate::shadow::dry_run().is_some();
    if !context.state.config.usage_stats || (context.state.is_shadow() && !dry_run) {
        return;
    }
    let state = context.state.clone();
    let project = context.project.clone();
    let geo = context.geo.clone();
    let request = RequestInfo::of(context);
    let publish = async move {
        let country = match geo.as_deref().unwrap_or(&state.geo).country_code(&request.ip).await.as_str() {
            "--" => String::new(),
            code => code.to_lowercase(),
        };
        // `$parts[1] ?? $parts[0]` of the URI's segments.
        let parts: Vec<&str> = request.path.trim_matches('/').split('/').collect();
        let service = parts.get(1).or(parts.first()).copied().unwrap_or("").to_owned();
        let metric = Metric {
            key: metric.to_owned(),
            value: 1,
            path: request.path,
            method: request.method,
            status: 0,
            service,
            resource_type: String::new(),
            resource_id: String::new(),
            resource_internal_id: String::new(),
            resource_path: String::new(),
            team_id: String::new(),
            team_internal_id: String::new(),
            country,
            region: state.config.region.clone(),
            hostname: request.hostname,
            user_agent: request.user_agent,
            ip: request.ip,
            sdk: request.sdk,
            sdk_version: request.sdk_version,
            protocol: request.protocol,
            accept: request.accept,
            accept_language: request.accept_language,
            query_keys: String::new(),
        };
        let mut message = event::usage_message(project.trimmed_payload(), &[metric]);
        state.hooks.usage(&project, &request.query, &mut message);
        let queue = state.config.queue_usage.as_str();
        if let Err(e) = state.publisher.publish_value(queue, message).await {
            tracing::warn!(error = %e, queue, "queue publish failed");
        }
    };
    // Outside a dry run the client does not wait for the country and the queue.
    if dry_run {
        publish.await;
    } else {
        utopia_async::spawn(publish);
    }
}
