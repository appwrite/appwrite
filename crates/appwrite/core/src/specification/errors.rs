//! Errors SDK models.
use super::DATETIME;
use super::{Model, Models};
use serde_json::{Value, json};

fn error_event_receipt() -> Model {
    let mut model = Model::named("ErrorEventReceipt");
    model.required("$id", "string", "ID of the accepted event.", "", "fc6d8c0c43fc4630ad850bc2a5e1e3b4");
    model
}

fn error_issue() -> Model {
    let mut model = Model::named("ErrorIssue");
    model.required("$id", "string", "Issue ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Issue creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Issue update date in ISO 8601 format.", "", DATETIME);
    model.required("title", "string", "Issue title: the error type and message.", "", "TypeError: x is undefined");
    model.required(
        "culprit",
        "string",
        "Where the error happened, such as a function or a route.",
        "",
        "app.js in render",
    );
    model.required("level", "string", "Severity level of the latest event.", "error", "error");
    model.required("platform", "string", "Platform the error happened on.", "", "javascript");
    model.required(
        "status",
        "string",
        "Issue status: `unresolved`, `resolved`, `ignored` or `muted`.",
        "unresolved",
        "unresolved",
    );
    model.required(
        "substatus",
        "string",
        "Issue substatus: `new`, `ongoing`, `regressed` or `escalating`.",
        "new",
        "new",
    );
    model.required(
        "fingerprint",
        "string",
        "Hash of what groups events into this issue.",
        "",
        "a1b2c3d4e5f6789012345678abcdef01",
    );
    model.optional("resolvedAt", "datetime", "When the issue was resolved, in ISO 8601 format.", Value::Null, DATETIME);
    model.required(
        "resolvedInRelease",
        "string",
        "Release the issue is resolved in: only events of it or a later release reopen it.",
        "",
        "1.4.3",
    );
    model.required("assigneeId", "string", "ID of the team member the issue is assigned to.", "", "610fc2f985ee0");
    model.required("notes", "string", "Notes on the issue.", "", "Fixed in 1.4.3");
    model.optional(
        "ignoreUntil",
        "datetime",
        "When an ignored issue reopens, in ISO 8601 format.",
        Value::Null,
        DATETIME,
    );
    model.optional("ignoreCount", "integer", "Event count at which an ignored issue reopens.", Value::Null, 500);
    model.required(
        "resourceType",
        "string",
        "Appwrite resource the errors come from: `function` or `site`.",
        "",
        "function",
    );
    model.required("resourceId", "string", "ID of the Appwrite resource the errors come from.", "", "sendEmail");
    model.required("count", "integer", "Number of events.", 0, 128);
    model.required("userCount", "integer", "Number of affected users.", 0, 12);
    model.required("firstSeen", "datetime", "When the first event happened, in ISO 8601 format.", "", DATETIME);
    model.required("lastSeen", "datetime", "When the latest event happened, in ISO 8601 format.", "", DATETIME);
    model.required("firstRelease", "string", "Release of the first event.", "", "1.4.0");
    model.required("lastRelease", "string", "Release of the latest event.", "", "1.4.2");
    model.required("environments", "string", "Environments the events come from.", json!([]), json!(["production"]));
    model.rules["environments"]["array"] = json!(true);
    model
}

fn error_event() -> Model {
    let mut model = Model::named("ErrorEvent");
    model.required("$id", "string", "Event ID.", "", "fc6d8c0c43fc4630ad850bc2a5e1e3b4");
    model.required("issueId", "string", "ID of the issue the event belongs to.", "", "5e5ea5c16897e");
    model.required("time", "datetime", "When the error happened, in ISO 8601 format.", "", DATETIME);
    for (field, description, default, example) in [
        ("level", "Severity level.", "error", "error"),
        ("type", "Exception type.", "", "TypeError"),
        ("message", "Error message.", "", "x is undefined"),
        ("culprit", "Where the error happened, such as a function or a route.", "", "app.js in render"),
        ("transaction", "Transaction or route that was running.", "", "/settings"),
    ] {
        model.required(field, "string", description, default, example);
    }
    model.required("handled", "boolean", "Whether the application caught the error.", false, false);
    for (field, description, example) in [
        ("mechanism", "How the error was captured.", "onerror"),
        ("platform", "Platform the error happened on.", "javascript"),
        ("sdk", "Name of the SDK that sent the event.", "appwrite.web"),
        ("sdkVersion", "Version of the SDK that sent the event.", "1.0.0"),
        ("environment", "Environment name.", "production"),
        ("release", "Release version.", "1.4.2"),
        ("deploymentId", "ID of the Appwrite deployment that raised the error.", "5e5ea5c16897e"),
        ("resourceType", "Appwrite resource the error came from: `function` or `site`.", "function"),
        ("resourceId", "ID of the Appwrite resource the error came from.", "sendEmail"),
        ("executionId", "ID of the execution the error happened in.", "5e5ea5c16897e"),
        ("userId", "ID of the affected user.", "610fc2f985ee0"),
        ("userEmail", "Email of the affected user.", "jane@example.com"),
        ("ip", "IP address of the affected user.", "127.0.0.1"),
        ("country", "Country code of the client, in ISO 3166-1 alpha-2.", "US"),
        ("os", "Operating system name.", "Android"),
        ("osVersion", "Operating system version.", "15"),
        ("browser", "Browser name.", "Chrome"),
        ("browserVersion", "Browser version.", "131.0"),
        ("device", "Device model.", "Pixel 9"),
        ("appVersion", "Version of the app that raised the error.", "1.4.2"),
    ] {
        model.required(field, "string", description, "", example);
    }
    model.required("tags", "json", "Tags, as a flat object of strings.", json!({}), json!({"runtime": "node"}));
    model.required(
        "exception",
        "json",
        "Exception chain, oldest cause first.",
        json!([]),
        json!([{"type": "TypeError", "value": "x is undefined"}]),
    );
    model.rules["exception"]["array"] = json!(true);
    model.required(
        "breadcrumbs",
        "json",
        "Breadcrumbs, oldest first.",
        json!([]),
        json!([{"category": "navigation", "message": "/settings"}]),
    );
    model.rules["breadcrumbs"]["array"] = json!(true);
    model.required(
        "request",
        "json",
        "HTTP request that was being handled.",
        json!({}),
        json!({"url": "https://example.com/settings", "method": "GET"}),
    );
    model.required(
        "contexts",
        "json",
        "Device, OS, browser, runtime and app contexts, keyed by name.",
        json!({}),
        json!({"os": {"name": "Android"}}),
    );
    model.required("extra", "json", "Free-form data sent with the event.", json!({}), json!({"cartSize": 3}));
    model
}

fn error_tag() -> Model {
    let mut model = Model::named("ErrorTag");
    model.required("key", "string", "Tag key.", "", "runtime");
    model.required("total", "integer", "Number of events with the tag.", 0, 410);
    model
}

fn error_tag_value() -> Model {
    let mut model = Model::named("ErrorTagValue");
    model.required("value", "string", "Tag value.", "", "node-22");
    model.required("count", "integer", "Number of events with the value.", 0, 310);
    model.required(
        "firstSeen",
        "datetime",
        "When the first event with the value happened, in ISO 8601 format.",
        "",
        DATETIME,
    );
    model.required(
        "lastSeen",
        "datetime",
        "When the latest event with the value happened, in ISO 8601 format.",
        "",
        DATETIME,
    );
    model
}

fn error_release() -> Model {
    let mut model = Model::named("ErrorRelease");
    model.required("$id", "string", "Release ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Release creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Release update date in ISO 8601 format.", "", DATETIME);
    model.required("version", "string", "Release version, as error events name it.", "", "1.4.2");
    model.required("environment", "string", "Environment the release is deployed to.", "", "production");
    model.required("deploymentId", "string", "ID of the Appwrite deployment the release is.", "", "5e5ea5c16897e");
    model.required("commit", "string", "Commit hash the release was built from.", "", "7c3b1f0");
    model.required("url", "string", "Link to the release.", "", "https://github.com/org/repo/releases/tag/1.4.2");
    model.optional("dateReleased", "datetime", "When the release went out, in ISO 8601 format.", Value::Null, DATETIME);
    model.required("ordinal", "integer", "Order of the release: when it went out, in Unix seconds.", 0, 1734000000);
    model.required("status", "string", "Release status: `active` or `archived`.", "active", "active");
    model.required("notes", "string", "Release notes.", "", "Fixes the crash on sign in.");
    model
}

fn error_artifact() -> Model {
    let mut model = Model::named("ErrorArtifact");
    model.required("$id", "string", "Artifact ID.", "", "3f2a1b9c8d7e6f5a4b3c2d1e0f9a8b7c");
    model.required("$createdAt", "datetime", "Artifact creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Artifact update date in ISO 8601 format.", "", DATETIME);
    model.required("releaseId", "string", "ID of the release the artifact belongs to.", "", "5e5ea5c16897e");
    model.required("type", "string", "Artifact type: `sourcemap`.", "sourcemap", "sourcemap");
    model.required(
        "name",
        "string",
        "Name frames are matched by: the minified file's URL, or its path after `~`, with or without `.map`.",
        "",
        "~/assets/index-BdF3kq9x.js.map",
    );
    model.required(
        "debugId",
        "string",
        "Debug ID the source map carries, empty when it has none.",
        "",
        "c941d872-b14e-4d8f-9a6a-5c3e2a1b0f00",
    );
    model.required("size", "integer", "File size in bytes.", 0, 48213);
    model.required(
        "checksum",
        "string",
        "SHA-256 of the file, in hex.",
        "",
        "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
    );
    model
}

fn error_usage() -> Model {
    let mut model = Model::named("ErrorUsage");
    model.required("total", "integer", "Number of events in the period.", 0, 12840);
    model.required("series", "metric", "Number of events per interval, oldest first.", json!([]), json!([]));
    model.rules["series"]["array"] = json!(true);
    model
}

pub fn register_errors_models(models: &mut Models) {
    models.insert("errorEventReceipt".into(), error_event_receipt());
    models.insert("errorIssue".into(), error_issue());
    models.insert("errorEvent".into(), error_event());
    models.insert("errorTag".into(), error_tag());
    models.insert("errorTagValue".into(), error_tag_value());
    models.insert("errorRelease".into(), error_release());
    models.insert("errorArtifact".into(), error_artifact());
    models.insert("errorUsage".into(), error_usage());
}
