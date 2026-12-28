use appwrite_core::platform::{ActionContext, Group, Labels, Route};
use appwrite_core::{Result, ok, params};
use serde::Serialize;
use utopia_http::{Method, Response};

params! { Params {} }

#[derive(Serialize)]
struct Version {
    version: &'static str,
}

// PHP declares no SDK label, so the Health service toggle does not apply.
pub(crate) const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/health/version", namespace: "", name: "getVersion", sdk: "",
    scopes: &["public"], groups: &[Group::Api, Group::Health], labels: Labels::NONE,
    summary: "Get version",
    description: "",
    group: "",
    auth: &[],
    params: Params,
    responses: &[ok!("healthVersion")],
    serve: Rust(version),
);

async fn version(context: &mut ActionContext<'_>, _: Params) -> Result<Response> {
    Ok(context.ok(&Version { version: appwrite_core::VERSION }))
}

#[test]
fn version_has_a_typed_contract_without_an_sdk_operation() {
    let contract = ROUTE.labels().contract.expect("version contract");
    assert!(contract.params.is_empty());
    assert_eq!(contract.responses, &[(200, "healthVersion")]);
    assert!(ROUTE.is_rust());
    assert!(ROUTE.spec().is_none());
    assert_eq!(serde_json::to_string(&Version { version: "1.2.3" }).unwrap(), r#"{"version":"1.2.3"}"#);
}
