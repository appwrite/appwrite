use crate::{EXECUTIONS_WRITE, GROUPS, LABELS, LIMITS, PUBLIC, READ, SESSIONS_WRITE, WRITE};

// ruleid: rust.appwrite.guest-route-without-abuse-limit
pub const LABELS_NONE: Route = route!(
    Method::POST, "/v1/things", namespace: "things", name: "createThing", sdk: "create",
    scopes: &["public"], groups: GROUPS, labels: Labels::NONE,
    serve: Rust(action),
);

// ruleid: rust.appwrite.guest-route-without-abuse-limit
pub const LABELS_MISSING: Route = route!(
    PUT "/v1/things/:thingId",
    name: "updateThing",
    sdk: "update",
    scopes: SESSIONS_WRITE,
    params: Params,
    serve: Rust(action),
);

// ruleid: rust.appwrite.guest-route-without-abuse-limit
pub const LABELS_PARTIAL: Route = appwrite_core::route! {
    Method::POST, "/v1/things/:thingId/runs",
    namespace: "things",
    name: "createRun",
    sdk: "createRun",
    scopes: crate::EXECUTIONS_WRITE,
    groups: GROUPS,
    labels: Labels { usage_resource: "thing/{request.thingId}", dry_run: true, ..crate::LABELS },
    serve: Rust(action),
};

// ruleid: rust.appwrite.guest-route-without-abuse-limit
pub const SEVERAL_SCOPES: Route = appwrite_core::route!(
    Method::DELETE, "/v1/things/:thingId",
    namespace: "things",
    name: "deleteThing",
    sdk: "delete",
    scopes: &["things.write", "documents.write"],
    groups: GROUPS,
    labels: Labels::NONE,
    action: action,
);

// ok: rust.appwrite.guest-route-without-abuse-limit
pub const LIMITED: Route = route!(
    POST "/v1/things",
    name: "createThing",
    sdk: "create",
    scopes: PUBLIC,
    labels: Labels { abuse: &[Limit::attempts(&[Part::Ip, Part::Url], 10, 3600)], ..Labels::NONE },
    serve: Rust(action),
);

// ok: rust.appwrite.guest-route-without-abuse-limit
pub const LIMITED_FIELD: Route = route!(
    POST "/v1/things",
    name: "createThing",
    scopes: &["files.write"],
    abuse: LIMITS,
    action: action,
);

// ok: rust.appwrite.guest-route-without-abuse-limit
pub const LABELS_CONSTANT: Route = route!(
    Method::POST, "/v1/things", namespace: "things", name: "createThing", sdk: "create",
    scopes: &["public"], groups: GROUPS, labels: crate::LABELS,
    serve: Rust(action),
);

// ok: rust.appwrite.guest-route-without-abuse-limit
pub const READS: Route = route!(
    Method::GET, "/v1/things", namespace: "things", name: "listThings", sdk: "list",
    scopes: &["public"], groups: GROUPS, labels: Labels::NONE,
    serve: Rust(action),
);

// ok: rust.appwrite.guest-route-without-abuse-limit
pub const PRIVILEGED: Route = route!(
    Method::POST, "/v1/things", namespace: "things", name: "createThing", sdk: "create",
    scopes: &["things.write"], groups: GROUPS, labels: Labels::NONE,
    serve: Rust(action),
);

// ruleid: rust.appwrite.guest-route-without-abuse-limit
pub const READY: Route = route!(
    Method::POST, "/v1/things", namespace: "things", name: "createThing", sdk: "create",
    scopes: &["public"], groups: GROUPS, labels: Labels::NONE,
    serve: Ready(action),
);

// ok: rust.appwrite.guest-route-without-abuse-limit
pub const SERVED_BY_PHP: Route = route!(
    Method::POST, "/v1/things", namespace: "things", name: "createThing", sdk: "create",
    scopes: &["public"], groups: GROUPS, labels: Labels::NONE,
    serve: Php,
);

// ok: rust.appwrite.guest-route-without-abuse-limit
pub const WEBHOOK: Route = route!(
    Method::POST, "/v1/vcs/github/events", namespace: "", name: "createEvent", sdk: "",
    scopes: &["public"], groups: GROUPS, labels: Labels::NONE,
    serve: Rust(action),
);

// ok: rust.appwrite.guest-route-without-abuse-limit
pub const JOBS_CALLBACK: Route = route!(
    Method::POST, "/v1/jobs/event", namespace: "", name: "createJobEvent", sdk: "",
    scopes: &["public"], groups: GROUPS, labels: Labels::NONE,
    serve: Ready(action),
);

mod server {
    // ok: rust.appwrite.guest-route-without-abuse-limit
    pub const ROUTE: Route = route!(
        POST "/v1/users/:userId/sessions",
        name: "createUserSession",
        scopes: &["users.write", "sessions.write"],
        serve: Rust(action),
    );

    pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
        let Params { user_id } = params;
        require_server(context)?;
        create(context, &user_id).await
    }
}

mod server_elsewhere {
    // ruleid: rust.appwrite.guest-route-without-abuse-limit
    pub const ROUTE: Route = route!(
        POST "/v1/things/:thingId/sessions",
        name: "createThingSession",
        scopes: &["things.write", "sessions.write"],
        serve: Rust(action),
    );

    pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
        let Params { thing_id } = params;
        require_server(context)?;
        create(context, &thing_id).await
    }
}

// ok: rust.appwrite.guest-route-without-abuse-limit
pub const EXECUTION: Route = route!(
    Method::DELETE, "/v1/functions/:functionId/executions/:executionId", namespace: "functions", name: "deleteExecution", sdk: "deleteExecution",
    scopes: &["executions.write", "execution.write"], groups: GROUPS, labels: Labels::NONE,
    serve: Ready(action),
);

mod callback {
    // ok: rust.appwrite.guest-route-without-abuse-limit
    pub const ROUTE: Route = route!(
        POST "/v1/account/sessions/oauth2/callback/:provider/:projectId",
        name: "createOAuth2Callback",
        scopes: PUBLIC,
        serve: Rust(action)
    );

    pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
        Ok(super::forward(context, params))
    }
}

mod callback_write {
    // ruleid: rust.appwrite.guest-route-without-abuse-limit
    pub const ROUTE: Route = route!(
        POST "/v1/account/sessions/oauth2/callback/:provider/:projectId",
        name: "createOAuth2Callback",
        scopes: PUBLIC,
        serve: Rust(action)
    );

    pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
        create(context, &params).await?;
        Ok(super::forward(context, params))
    }
}

mod forward_elsewhere {
    // ruleid: rust.appwrite.guest-route-without-abuse-limit
    pub const ROUTE: Route = route!(
        POST "/v1/things/callback",
        name: "createThingCallback",
        scopes: PUBLIC,
        serve: Rust(action)
    );

    pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
        Ok(super::forward(context, params))
    }
}

mod callback_other_handler {
    // ruleid: rust.appwrite.guest-route-without-abuse-limit
    pub const ROUTE: Route = route!(
        POST "/v1/account/sessions/oauth2/callback/:provider/:projectId",
        name: "createOAuth2Callback",
        scopes: PUBLIC,
        serve: Rust(write)
    );

    pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
        Ok(super::forward(context, params))
    }

    pub async fn write(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
        create(context, &params).await
    }
}
