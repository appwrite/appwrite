use std::time::Instant;

use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use rustix::fs::{Access, access};
use utopia_http::Method;

use crate::HealthStatus;

/// The local volumes of the Rust API, by the name PHP's error gives each. PHP's API also checks
/// `Config` and `Certs`, volumes this service does not mount: the proxy and the certificates
/// worker own them.
const VOLUMES: [(&str, &str); 2] = [("Uploads", "/storage/uploads"), ("Cache", "/storage/cache")];

params! { Params {} }

pub(crate) const ROUTE: Route = route!(
    Method::GET, "/v1/health/storage/local", namespace: "", name: "getStorageLocal", sdk: "",
    scopes: &["health.read"], groups: &[Group::Api, Group::Health], labels: Labels::NONE,
    summary: "Get local storage",
    description: "",
    group: "",
    auth: &[],
    params: Params, responses: &[ok!("healthStatus")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, _: Params) -> Result<Reply> {
    let start = Instant::now();
    for (name, root) in VOLUMES {
        // `is_readable()` and `is_writable()` ask `access(2)`.
        for (mode, able) in [(Access::READ_OK, "readable"), (Access::WRITE_OK, "writable")] {
            if access(root, mode).is_err() {
                return Err(Error::with_message(
                    ErrorType::GeneralServerError,
                    format!("Device {name} dir is not {able}"),
                ));
            }
        }
    }
    let ping = (start.elapsed().as_secs_f64() * 1000.0).round() as u64;
    Ok(ctx.ok(&HealthStatus { name: String::new(), ping, status: "pass" }))
}
