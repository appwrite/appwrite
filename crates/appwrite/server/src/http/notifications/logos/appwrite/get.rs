use crate::http::notifications::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/notifications/logos/appwrite",
    namespace: "notifications", name: "getNotificationLogo", sdk: "getLogo",
    scopes: &["public"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get notification logo",
    description: "/docs/references/notifications/get-logo.md",
    group: "logos", auth: &[], method_type: "location", content_type: "image/svg+xml",
    params: Logo, responses: &[ok!("none")],
    serve: Php,
);
