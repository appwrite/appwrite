//! Health, usage, proxy and console SDK models.
use super::{DATETIME, Model, Models};
use serde_json::{Value, json};

fn health_antivirus() -> Model {
    let mut model = Model::named("Health Antivirus");
    model.required("version", "string", "Antivirus version.", "", "1.0.0");
    model.required(
        "status",
        "enum",
        "Antivirus status. Possible values are: `disabled`, `offline`, `online`",
        "",
        "online",
    );
    model.rules["status"]["enum"] = json!(["disabled", "offline", "online"]);
    model
}

fn health_queue() -> Model {
    let mut model = Model::named("Health Queue");
    model.required("size", "integer", "Amount of actions in the queue.", 0, 8);
    model
}

fn health_status() -> Model {
    let mut model = Model::named("Health Status");
    model.required("name", "string", "Name of the service.", "", "database");
    model.required("ping", "integer", "Duration in milliseconds how long the health check took.", 0, 128);
    model.required("status", "enum", "Service status. Possible values are: `pass`, `fail`", "", "pass");
    model.rules["status"]["enum"] = json!(["pass", "fail"]);
    model.rules["status"]["enumSDKName"] = json!("HealthCheckStatus");
    model
}

fn health_certificate() -> Model {
    let mut model = Model::named("Health Certificate");
    model.required("name", "string", "Certificate name", "", "/CN=www.google.com");
    model.required("subjectSN", "string", "Subject SN", "www.google.com", "");
    model.required("issuerOrganisation", "string", "Issuer organisation", "Google Trust Services LLC", "");
    model.required("validFrom", "string", "Valid from", "", "1704200998");
    model.required("validTo", "string", "Valid to", "", "1711458597");
    model.required("signatureTypeSN", "string", "Signature type SN", "", "RSA-SHA256");
    model
}

fn health_time() -> Model {
    let mut model = Model::named("Health Time");
    model.required("remoteTime", "integer", "Current unix timestamp on trustful remote server.", 0, 1639490751);
    model.required(
        "localTime",
        "integer",
        "Current unix timestamp of local server where Appwrite runs.",
        0,
        1639490844,
    );
    model.required("diff", "integer", "Difference of unix remote and local timestamps in milliseconds.", 0, 93);
    model
}

fn health_version() -> Model {
    let mut model = Model::named("Health Version");
    model.required("version", "string", "Version of the Appwrite instance.", "", "0.11.0");
    model
}

fn metric() -> Model {
    let mut model = Model::named("Metric");
    model.required("value", "integer", "The value of this metric at the timestamp.", -1, 1);
    model.required(
        "date",
        "datetime",
        "The date at which this metric was aggregated in ISO 8601 format.",
        "",
        DATETIME,
    );
    model
}

fn metric_breakdown() -> Model {
    let mut model = Model::named("Metric Breakdown");
    model.optional("resourceId", "string", "Resource ID.", "", "5e5ea5c16897e");
    model.required("name", "string", "Resource name.", "", "Documents");
    model.required("value", "integer", "The value of this metric at the timestamp.", 0, 1);
    model.optional("estimate", "double", "The estimated value of this metric at the end of the period.", 0, 1);
    model
}

fn usage_users() -> Model {
    let mut model = Model::named("UsageUsers");
    model.required("range", "string", "Time range of the usage stats.", "", "30d");
    model.required("usersTotal", "integer", "Total aggregated number of statistics of users.", 0, 0);
    model.required("sessionsTotal", "integer", "Total aggregated number of active sessions.", 0, 0);
    model.required("users", "metric", "Aggregated number of users per period.", json!([]), json!([]));
    model.rules["users"]["array"] = json!(true);
    model.required("sessions", "metric", "Aggregated number of active sessions  per period.", json!([]), json!([]));
    model.rules["sessions"]["array"] = json!(true);
    model
}

fn usage_presence() -> Model {
    let mut model = Model::named("UsagePresence");
    model.required("range", "string", "Time range of the usage stats.", "", "30d");
    model.required("usersOnlineTotal", "integer", "Current total number of online users.", 0, 0);
    model.required("presences", "metric", "Aggregated number of online users per period.", json!([]), json!([]));
    model.rules["presences"]["array"] = json!(true);
    model
}

fn usage_project() -> Model {
    let mut model = Model::named("UsageProject");
    for (field, description) in [
        ("executionsTotal", "Total aggregated number of function executions."),
        ("documentsTotal", "Total aggregated  number of documents in legacy/tablesdb."),
        ("documentsdbDocumentsTotal", "Total aggregated  number of documents in documentsdb."),
        ("rowsTotal", "Total aggregated  number of rows."),
        ("databasesTotal", "Total aggregated number of databases."),
        ("documentsdbTotal", "Total aggregated number of documentsdb."),
        ("databasesStorageTotal", "Total aggregated sum of databases storage size (in bytes)."),
        ("documentsdbDatabasesStorageTotal", "Total aggregated sum of documentsdb databases storage size (in bytes)."),
        ("usersTotal", "Total aggregated number of users."),
        ("filesStorageTotal", "Total aggregated sum of files storage size (in bytes)."),
        ("functionsStorageTotal", "Total aggregated sum of functions storage size (in bytes)."),
        ("buildsStorageTotal", "Total aggregated sum of builds storage size (in bytes)."),
        ("deploymentsStorageTotal", "Total aggregated sum of deployments storage size (in bytes)."),
        ("bucketsTotal", "Total aggregated number of buckets."),
        ("executionsMbSecondsTotal", "Total aggregated number of function executions mbSeconds."),
        ("buildsMbSecondsTotal", "Total aggregated number of function builds mbSeconds."),
        ("databasesReadsTotal", "Total number of databases reads."),
        ("databasesWritesTotal", "Total number of databases writes."),
        ("documentsdbDatabasesReadsTotal", "Total number of documentsdb databases reads."),
        ("documentsdbDatabasesWritesTotal", "Total number of documentsdb databases writes."),
    ] {
        model.required(field, "integer", description, 0, 0);
    }
    for (field, description) in [
        ("requests", "Aggregated  number of requests per period."),
        ("network", "Aggregated number of consumed bandwidth per period."),
        ("users", "Aggregated number of users per period."),
        ("executions", "Aggregated number of executions per period."),
    ] {
        model.required(field, "metric", description, json!([]), json!([]));
        model.rules[field]["array"] = true.into();
    }
    model.required("authPhoneTotal", "integer", "Total aggregated number of phone auth.", 0, 0);
    model.required("authPhoneEstimate", "double", "Estimated total aggregated cost of phone auth.", 0, 0);
    model.required(
        "authPhoneCountryBreakdown",
        "metricBreakdown",
        "Aggregated breakdown in totals of phone auth by country.",
        json!([]),
        json!([]),
    );
    model.rules["authPhoneCountryBreakdown"]["array"] = json!(true);
    for (field, description) in [
        ("databasesReads", "An array of aggregated number of database reads."),
        ("databasesWrites", "An array of aggregated number of database writes."),
        ("documentsdbDatabasesReads", "An array of aggregated number of documentsdb database reads."),
        ("documentsdbDatabasesWrites", "An array of aggregated number of documentsdb database writes."),
        (
            "documentsdbDatabasesStorage",
            "An array of aggregated sum of documentsdb databases storage size (in bytes) per period.",
        ),
        ("imageTransformations", "An array of aggregated number of image transformations."),
    ] {
        model.required(field, "metric", description, json!([]), json!([]));
        model.rules[field]["array"] = true.into();
    }
    for (field, description) in [
        ("imageTransformationsTotal", "Total aggregated number of image transformations."),
        ("vectorsdbDatabasesTotal", "Total aggregated number of VectorsDB databases."),
        ("vectorsdbCollectionsTotal", "Total aggregated number of VectorsDB collections."),
        ("vectorsdbDocumentsTotal", "Total aggregated number of VectorsDB documents."),
        ("vectorsdbDatabasesStorageTotal", "Total aggregated VectorsDB storage (bytes)."),
        ("vectorsdbDatabasesReadsTotal", "Total aggregated number of VectorsDB reads."),
        ("vectorsdbDatabasesWritesTotal", "Total aggregated number of VectorsDB writes."),
    ] {
        model.required(field, "integer", description, 0, 0);
    }
    for (field, description) in [
        ("vectorsdbDatabases", "Aggregated VectorsDB databases per period."),
        ("vectorsdbCollections", "Aggregated VectorsDB collections per period."),
        ("vectorsdbDocuments", "Aggregated VectorsDB documents per period."),
        ("vectorsdbDatabasesStorage", "Aggregated VectorsDB storage per period."),
        ("vectorsdbDatabasesReads", "Aggregated VectorsDB reads per period."),
        ("vectorsdbDatabasesWrites", "Aggregated VectorsDB writes per period."),
        ("embeddingsText", "Aggregated number of text embedding calls per period."),
        ("embeddingsTextTokens", "Aggregated number of tokens processed by text embeddings per period."),
        ("embeddingsTextDuration", "Aggregated duration spent generating text embeddings per period."),
        ("embeddingsTextErrors", "Aggregated number of errors while generating text embeddings per period."),
    ] {
        model.required(field, "metric", description, json!([]), json!([]));
        model.rules[field]["array"] = true.into();
    }
    for (field, description) in [
        ("embeddingsTextTotal", "Total aggregated number of text embedding calls."),
        ("embeddingsTextTokensTotal", "Total aggregated number of tokens processed by text."),
        ("embeddingsTextDurationTotal", "Total aggregated duration spent generating text embeddings."),
        ("embeddingsTextErrorsTotal", "Total aggregated number of errors while generating text embeddings."),
    ] {
        model.required(field, "integer", description, 0, 0);
    }
    model
}

fn usage_data_point() -> Model {
    let mut model = Model::named("usageDataPoint");
    model.optional(
        "time",
        "datetime",
        "Bucket start timestamp in ISO 8601. Omitted for flat dimension aggregates.",
        Value::Null,
        "2026-04-09T12:00:00.000+00:00",
    );
    model.required("value", "double", "Aggregated value for the point.", 0, 5000);
    model.optional("path", "string", "Value when broken down by `path`.", Value::Null, "/v1/storage/files");
    model.optional("method", "string", "Value when broken down by `method`.", Value::Null, "POST");
    model.optional("status", "string", "Value when broken down by `status`.", Value::Null, "201");
    model.optional("service", "string", "Value when broken down by `service`.", Value::Null, "storage");
    model.optional("country", "string", "Value when broken down by `country`.", Value::Null, "us");
    model.optional("region", "string", "Value when broken down by `region`.", Value::Null, "default");
    model.optional("hostname", "string", "Value when broken down by `hostname`.", Value::Null, "app.example.com");
    model.optional("ip", "string", "Value when broken down by `ip`.", Value::Null, "192.0.2.44");
    model.optional("protocol", "string", "Value when broken down by `protocol`.", Value::Null, "https");
    model.optional("accept", "string", "Value when broken down by `accept`.", Value::Null, "application/json");
    model.optional("acceptLanguage", "string", "Value when broken down by `acceptLanguage`.", Value::Null, "en-US");
    model.optional("queryKeys", "string", "Value when broken down by `queryKeys`.", Value::Null, "project,mode");
    model.optional("osName", "string", "Value when broken down by `osName`.", Value::Null, "iOS");
    model.optional("clientType", "string", "Value when broken down by `clientType`.", Value::Null, "browser");
    model.optional("clientName", "string", "Value when broken down by `clientName`.", Value::Null, "Chrome");
    model.optional("sdk", "string", "Value when broken down by `sdk`.", Value::Null, "web");
    model.optional("sdkVersion", "string", "Value when broken down by `sdkVersion`.", Value::Null, "14.0.0");
    model.optional("deviceName", "string", "Value when broken down by `deviceName`.", Value::Null, "smartphone");
    model.optional("resourceId", "string", "Value when broken down by `resourceId`.", Value::Null, "abc123");
    model.optional("resourceType", "string", "Value when broken down by `resourceType`.", Value::Null, "bucket");
    model.optional("ordinal", "string", "Value when broken down by `ordinal`.", Value::Null, "0");
    model
}

fn usage_metric() -> Model {
    let mut model = Model::named("usageMetric");
    model.required("metric", "string", "Metric key this series describes.", "", "files.storage");
    model.required("points", "usageDataPoint", "Data points in the requested order.", json!([]), "");
    model.rules["points"]["array"] = json!(true);
    model
}

fn usage_event_list() -> Model {
    let mut model = Model::named("usageEventList");
    model.required("interval", "string", "Requested interval, or an empty string for a flat aggregate.", "", "1h");
    model.required("metrics", "usageMetric", "One series per requested event metric.", json!([]), "");
    model.rules["metrics"]["array"] = json!(true);
    model
}

fn usage_gauge_list() -> Model {
    let mut model = Model::named("usageGaugeList");
    model.required("interval", "string", "Requested interval, or an empty string for a flat aggregate.", "", "1h");
    model.required("metrics", "usageMetric", "One series per requested gauge metric.", json!([]), "");
    model.rules["metrics"]["array"] = json!(true);
    model
}

fn headers() -> Model {
    let mut model = Model::named("Headers");
    model.required("name", "string", "Header name.", "", "Content-Type");
    model.required("value", "string", "Header value.", "", "application/json");
    model
}

fn specification() -> Model {
    let mut model = Model::named("Specification");
    model.required("memory", "integer", "Memory size in MB.", 0, 512);
    model.required("cpus", "double", "Number of CPUs.", 0, 1);
    model.required("enabled", "boolean", "Is size enabled.", false, true);
    model.required("slug", "string", "Size slug.", "", "s-1vcpu-512mb");
    model
}

fn proxy_rule() -> Model {
    let mut model = Model::named("Rule");
    model.required("$id", "string", "Rule ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Rule creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Rule update date in ISO 8601 format.", "", DATETIME);
    model.required("domain", "string", "Domain name.", "", "appwrite.company.com");
    model.required(
        "type",
        "string",
        "Action definition for the rule. Possible values are \"api\", \"deployment\", or \"redirect\"",
        "",
        "deployment",
    );
    model.required(
        "trigger",
        "string",
        "Defines how the rule was created. Possible values are \"manual\" or \"deployment\"",
        "",
        "manual",
    );
    model.required(
        "redirectUrl",
        "string",
        "URL to redirect to. Used if type is \"redirect\"",
        "",
        "https://appwrite.io/docs",
    );
    model.required(
        "redirectStatusCode",
        "integer",
        "Status code to apply during redirect. Used if type is \"redirect\"",
        301,
        301,
    );
    model.required("deploymentId", "string", "ID of deployment. Used if type is \"deployment\"", "", "n3u9feiwmf");
    model.optional(
        "deploymentResourceType",
        "enum",
        "Type of deployment. Possible values are \"function\", \"site\". Used if rule's type is \"deployment\".",
        Value::Null,
        "function",
    );
    model.rules["deploymentResourceType"]["enum"] = json!(["function", "site"]);
    model.required(
        "deploymentResourceId",
        "string",
        "ID of deployment's resource (site or function ID). Used if type is \"deployment\"",
        "",
        "n3u9feiwmf",
    );
    model.required(
        "deploymentVcsProviderBranch",
        "string",
        "Name of Git branch that updates rule. Used if type is \"deployment\"",
        "",
        "main",
    );
    model.required(
        "status",
        "enum",
        "Domain verification status. Possible values are \"unverified\", \"verifying\", \"verified\"",
        "unverified",
        "verified",
    );
    model.rules["status"]["enum"] = json!(["unverified", "verifying", "verified"]);
    model.required("logs", "string", "Logs from rule verification or certificate generation. Certificate generation logs are prioritized if both are available.", "", "Verification of DNS records failed with DNS resolver 8.8.8.8. Domain stage.myapp.com does not have DNS record.");
    model.required(
        "renewAt",
        "datetime",
        "Certificate auto-renewal date in ISO 8601 format. Empty when unknown.",
        "",
        DATETIME,
    );
    model.required(
        "expireAt",
        "datetime",
        "Certificate expiry date in ISO 8601 format. Empty when unknown or not checked yet.",
        "",
        DATETIME,
    );
    model.required("certificateStatus", "string", "Certificate status, as last reported by the certificate provider. Possible values are \"pending\", \"processing\", \"issued\", \"renewing\", \"expiring\", \"blocked\", \"failed\", or \"unknown\". \"expiring\" means the certificate expires soon, or has already expired, and the provider has not renewed it yet, \"blocked\" means the provider waits on a DNS record from the domain owner, and \"failed\" means the provider stopped trying or the last issuance or renewal attempt failed. Empty until the certificate is next checked.", "", "issued");
    model.optional("records", "proxyRuleRecord", "DNS records the domain was last verified against, with what DNS returned for each. The CAA record, when listed, is required. CNAME, A and AAAA records are alternatives: the domain is verified when any one of them is. A TXT ownership record is listed once another project tried to add the domain: while it is required, the domain verifies only when the TXT record also resolves to this project. Empty until the domain is first checked.", json!([]), json!({}));
    model.rules["records"]["array"] = json!(true);
    model
}

fn proxy_rule_record() -> Model {
    let mut model = Model::named("RuleRecord");
    model.required("$id", "string", "Record check ID.", "", "5e5ea5c16897e");
    model.required(
        "$createdAt",
        "datetime",
        "Record check creation date in ISO 8601 format. The date the record type was first checked for the rule.",
        "",
        DATETIME,
    );
    model.required(
        "$updatedAt",
        "datetime",
        "Record check update date in ISO 8601 format. The date DNS was last checked for this record.",
        "",
        DATETIME,
    );
    model.required("type", "string", "DNS record type. Possible values are \"CNAME\", \"A\", \"AAAA\", \"CAA\", or \"TXT\". A TXT record is the domain's ownership proof: it lives at `_appwrite.<name>` and holds the ID of the project the domain belongs to.", "", "CNAME");
    model.required("name", "string", "Hostname the record was looked up for. A CAA record that blocks the certificate names the parent it was found on. A TXT record names the domain, and is looked up at `_appwrite.<name>`.", "", "appwrite.company.com");
    model.required("expected", "string", "Value the record is expected to have.", "", "appwrite.network");
    model.required(
        "current",
        "string",
        "Values DNS returned for the record type when last checked, at most 10. Empty when none were found.",
        json!([]),
        json!(["appwrite.network"]),
    );
    model.rules["current"]["array"] = json!(true);
    model.optional("regions", "proxyRuleRecordRegion", "What each region saw, when the record was checked from several. A record some regions see and others do not yet is still propagating. Empty when it was checked from one region only.", json!([]), json!({}));
    model.rules["regions"]["array"] = json!(true);
    model.required("status", "string", "Check status. Possible values are \"verified\" when the expected value was found, \"missing\" when no record of the type exists yet, \"mismatch\" when records exist but none has the expected value, \"misplaced\" when no record exists but one was found at the domain followed by its zone, as DNS providers do when the full domain is entered as the host, or \"failed\" when the lookup itself failed.", "", "verified");
    model.required("message", "string", "Why the check did not pass. Empty when verified.", "", "");
    model.required("required", "boolean", "Whether the record must be verified on its own. Records that are not required are alternatives: the domain passes when any one of them is verified.", false, false);
    model
}

fn proxy_rule_record_region() -> Model {
    let mut model = Model::named("RuleRecordRegion");
    model.required("id", "string", "Region ID.", "", "fra");
    model.required("name", "string", "Region name.", "", "Frankfurt");
    model.required("status", "string", "What the region saw. Possible values are \"verified\" when it found the expected value, \"missing\" when it found no record of the type, \"mismatch\" when it found records without the expected value, or \"failed\" when its lookup failed.", "", "verified");
    model.required(
        "current",
        "string",
        "Values the region found for the record type, at most 10. Empty when it found none.",
        json!([]),
        json!(["appwrite.network"]),
    );
    model.rules["current"]["array"] = json!(true);
    model
}

fn schedule() -> Model {
    let mut model = Model::named("Schedule");
    model.required("$id", "string", "Schedule ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Schedule creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Schedule update date in ISO 8601 format.", "", DATETIME);
    model.required("resourceType", "string", "The resource type associated with this schedule.", "", "function");
    model.required("resourceId", "string", "The resource ID associated with this schedule.", "", "5e5ea5c16897e");
    model.required(
        "resourceUpdatedAt",
        "datetime",
        "Change-tracking timestamp used by the scheduler to detect resource changes in ISO 8601 format.",
        "",
        DATETIME,
    );
    model.required("projectId", "string", "The project ID associated with this schedule.", "", "5e5ea5c16897e");
    model.required("schedule", "string", "The CRON schedule expression.", "", "5 4 * * *");
    model.optional("interval", "integer", "Minutes between runs. 0 when the schedule has no interval.", 0, 60);
    model.required(
        "data",
        "json",
        "Schedule data used to store resource-specific context needed for execution.",
        json!({}),
        json!({}),
    );
    model.required("active", "boolean", "Whether the schedule is active.", false, true);
    model.required("region", "string", "The region where the schedule is deployed.", "", "fra");
    model
}

fn stage() -> Model {
    let mut model = Model::named("Stage");
    model.required("id", "string", "Stage ID.", "", "tablesDB.create");
    model.required("sdk", "string", "SDK method key (namespace.name) for this stage.", "", "tablesDB.create");
    model.required("status", "string", "Stage status.", "pending", "completed");
    model.required("at", "datetime", "When the stage was completed or skipped, in ISO 8601 format.", "", DATETIME);
    model.required("actorType", "string", "Actor type when the stage was recorded.", "", "user");
    model
}

fn email_template() -> Model {
    let mut model = Model::named("EmailTemplate");
    model.required("templateId", "string", "Template type", "", "verification");
    model.required("locale", "string", "Template locale", "", "en_us");
    model.required("message", "string", "Template message", "", "Click on the link to verify your account.");
    model.required("senderName", "string", "Name of the sender", "", "My User");
    model.required("senderEmail", "string", "Email of the sender", "", "mail@appwrite.io");
    model.required("replyToEmail", "string", "Reply to email address", "", "emails@appwrite.io");
    model.required("replyToName", "string", "Reply to name", "", "Support Team");
    model.required("subject", "string", "Email subject", "", "Please verify your email address");
    model
}

fn console_variables() -> Model {
    let mut model = Model::named("Console Variables");
    model.required(
        "_APP_DOMAIN_TARGET_CNAME",
        "string",
        "CNAME target for your Appwrite custom domains.",
        "",
        "appwrite.io",
    );
    model.required("_APP_DOMAIN_TARGET_A", "string", "A target for your Appwrite custom domains.", "", "127.0.0.1");
    model.required("_APP_COMPUTE_BUILD_TIMEOUT", "integer", "Maximum build timeout in seconds.", "", 900);
    model.required("_APP_DOMAIN_TARGET_AAAA", "string", "AAAA target for your Appwrite custom domains.", "", "::1");
    model.required(
        "_APP_DOMAIN_TARGET_CAA",
        "string",
        "CAA target for your Appwrite custom domains.",
        "",
        "digicert.com",
    );
    model.required(
        "_APP_STORAGE_LIMIT",
        "integer",
        "Maximum file size allowed for file upload in bytes.",
        "",
        "30000000",
    );
    model.required(
        "_APP_COMPUTE_SIZE_LIMIT",
        "integer",
        "Maximum file size allowed for deployment in bytes.",
        "",
        "30000000",
    );
    model.required("_APP_USAGE_STATS", "string", "Defines if usage stats are enabled. This value is set to 'enabled' by default, to disable the usage stats set the value to 'disabled'.", "", "enabled");
    model.required("_APP_VCS_ENABLED", "boolean", "Defines if VCS (Version Control System) is enabled.", false, true);
    model.required("_APP_VCS_PROVIDERS", "string", "List of configured VCS providers.", json!([]), json!(["github"]));
    model.rules["_APP_VCS_PROVIDERS"]["array"] = json!(true);
    model.required(
        "_APP_VCS_PROVIDERS_WITH_REPOSITORY_CREATION",
        "string",
        "List of configured VCS providers that support repository creation.",
        json!([]),
        json!(["github"]),
    );
    model.rules["_APP_VCS_PROVIDERS_WITH_REPOSITORY_CREATION"]["array"] = json!(true);
    model.required(
        "_APP_VCS_PROVIDERS_WITH_PUBLIC_REPOSITORIES",
        "string",
        "List of configured VCS providers that can host public repositories.",
        json!([]),
        json!(["github"]),
    );
    model.rules["_APP_VCS_PROVIDERS_WITH_PUBLIC_REPOSITORIES"]["array"] = json!(true);
    model.required(
        "_APP_DOMAIN_ENABLED",
        "boolean",
        "Defines if main domain is configured. If so, custom domains can be created.",
        false,
        true,
    );
    model.required("_APP_REVIEWS_ENABLED", "boolean", "Defines if code review is enabled.", false, true);
    model.required(
        "_APP_DOMAIN_SITES",
        "string",
        "A comma separated list of domains to use for site URLs.",
        "",
        "sites.localhost,sites.example.com",
    );
    model.required("_APP_DOMAIN_FUNCTIONS", "string", "A domain to use for function URLs.", "", "functions.localhost");
    model.required(
        "_APP_OPTIONS_FORCE_HTTPS",
        "string",
        "Defines if HTTPS is enforced for all requests.",
        "",
        "enabled",
    );
    model.required(
        "_APP_DOMAINS_NAMESERVERS",
        "string",
        "Comma-separated list of nameservers.",
        "",
        "ns1.example.com,ns2.example.com",
    );
    model.required("_APP_DB_ADAPTER", "string", "Database adapter in use.", "mariadb", "mysql");
    model.required(
        "supportForAttributes",
        "boolean",
        "Whether the database adapter enforces defined attributes.",
        true,
        true,
    );
    model.required(
        "supportForRelationships",
        "boolean",
        "Whether the database adapter supports relationships.",
        true,
        true,
    );
    model.required("supportForOperators", "boolean", "Whether the database adapter supports operators.", true, true);
    model.required(
        "supportForSpatials",
        "boolean",
        "Whether the database adapter supports spatial attributes.",
        true,
        true,
    );
    model.required(
        "supportForAggregations",
        "boolean",
        "Whether the database adapter supports aggregation queries.",
        true,
        true,
    );
    model.required("supportForJoins", "boolean", "Whether the database adapter supports join queries.", true, true);
    model.required(
        "supportForSpatialIndexNull",
        "boolean",
        "Whether the database adapter supports spatial indexes on nullable columns.",
        false,
        false,
    );
    model.required(
        "supportForFulltextWildcard",
        "boolean",
        "Whether the database adapter supports fulltext wildcard search.",
        true,
        true,
    );
    model.required(
        "supportForMultipleFulltextIndexes",
        "boolean",
        "Whether the database adapter supports multiple fulltext indexes per collection.",
        true,
        true,
    );
    model.required(
        "supportForTrigramIndex",
        "boolean",
        "Whether the database adapter supports trigram indexes.",
        false,
        false,
    );
    model.required(
        "supportForAttributeResizing",
        "boolean",
        "Whether the database adapter supports resizing attributes.",
        true,
        true,
    );
    model.required(
        "supportForSchemas",
        "boolean",
        "Whether the database adapter supports fixed schemas with row width limits.",
        true,
        true,
    );
    model.required("maxIndexLength", "integer", "Maximum index length supported by the database adapter.", 768, 768);
    model.required(
        "supportForIntegerIds",
        "boolean",
        "Whether the database adapter uses integer sequence IDs.",
        true,
        true,
    );
    model
}

fn console_o_auth2_provider_parameter() -> Model {
    let mut model = Model::named("Console OAuth2 Provider Parameter");
    model.required("$id", "string", "Parameter ID. Maps to the request body field used by the project OAuth2 update endpoint (e.g. `clientId`, `appKey`, `tenant`).", "", "clientId");
    model.required("name", "string", "Verbose, user-facing parameter name as shown in the provider's own dashboard. Includes alternate names when the provider exposes more than one.", "", "Client ID or App ID");
    model.required("example", "string", "Example value for this parameter.", "", "e4d87900000000540733");
    model.required("hint", "string", "Optional hint for this parameter, typically calling out a common wrong value. Empty string when no hint is set.", "", "Example of wrong value: 370006");
    model.required("type", "enum", "Value type the project OAuth2 update endpoint accepts for this parameter: `string`, `integer`, `boolean` or `array`.", "string", "string");
    model.rules["type"]["enum"] = json!(["string", "integer", "boolean", "array"]);
    model.required(
        "values",
        "string",
        "Allowed values for this parameter, or for each item when `type` is `array`. Empty when any value is accepted.",
        json!([]),
        json!(["select_account"]),
    );
    model.rules["values"]["array"] = json!(true);
    model.required(
        "max",
        "integer",
        "Maximum number of items accepted when `type` is `array`. 0 when there is no limit.",
        0,
        1,
    );
    model
}

fn console_o_auth2_provider() -> Model {
    let mut model = Model::named("Console OAuth2 Provider");
    model.required("$id", "string", "OAuth2 provider ID.", "", "github");
    model.required(
        "parameters",
        "consoleOAuth2ProviderParameter",
        "List of parameters required to configure this OAuth2 provider.",
        json!([]),
        "",
    );
    model.rules["parameters"]["array"] = json!(true);
    model
}

fn console_o_auth2_provider_list() -> Model {
    let mut model = Model::named("Console OAuth2 Providers List");
    model.required("total", "integer", "Total number of OAuth2 providers exposed by the server.", 0, 5);
    model.required(
        "oAuth2Providers",
        "consoleOAuth2Provider",
        "List of OAuth2 providers, each with the parameters required to configure it.",
        json!([]),
        "",
    );
    model.rules["oAuth2Providers"]["array"] = json!(true);
    model
}

fn console_key_scope() -> Model {
    let mut model = Model::named("Console Key Scope");
    model.required("$id", "string", "Scope ID.", "", "users.read");
    model.required("description", "string", "Scope description.", "", "Access to read your project's users");
    model.required("category", "string", "Scope category.", "", "Auth");
    model.required("deprecated", "boolean", "Scope is deprecated.", false, true);
    model
}

fn console_key_scope_list() -> Model {
    let mut model = Model::named("Console Key Scopes List");
    model.required("total", "integer", "Total number of key scopes exposed by the server.", 0, 5);
    model.required("scopes", "consoleKeyScope", "List of key scopes, each with its ID and description.", json!([]), "");
    model.rules["scopes"]["array"] = json!(true);
    model
}

pub fn register_usage_models(models: &mut Models) {
    models.insert("healthAntivirus".into(), health_antivirus());
    models.insert("healthQueue".into(), health_queue());
    models.insert("healthStatus".into(), health_status());
    models.insert("healthCertificate".into(), health_certificate());
    models.insert("healthTime".into(), health_time());
    models.insert("healthVersion".into(), health_version());
    models.insert("metric".into(), metric());
    models.insert("metricBreakdown".into(), metric_breakdown());
    models.insert("usageUsers".into(), usage_users());
    models.insert("usagePresence".into(), usage_presence());
    models.insert("usageProject".into(), usage_project());
    models.insert("usageDataPoint".into(), usage_data_point());
    models.insert("usageMetric".into(), usage_metric());
    models.insert("usageEventList".into(), usage_event_list());
    models.insert("usageGaugeList".into(), usage_gauge_list());
    models.insert("headers".into(), headers());
    models.insert("specification".into(), specification());
    models.insert("proxyRule".into(), proxy_rule());
    models.insert("proxyRuleRecord".into(), proxy_rule_record());
    models.insert("proxyRuleRecordRegion".into(), proxy_rule_record_region());
    models.insert("schedule".into(), schedule());
    models.insert("stage".into(), stage());
    models.insert("emailTemplate".into(), email_template());
    models.insert("consoleVariables".into(), console_variables());
    models.insert("consoleOAuth2ProviderParameter".into(), console_o_auth2_provider_parameter());
    models.insert("consoleOAuth2Provider".into(), console_o_auth2_provider());
    models.insert("consoleOAuth2ProviderList".into(), console_o_auth2_provider_list());
    models.insert("consoleKeyScope".into(), console_key_scope());
    models.insert("consoleKeyScopeList".into(), console_key_scope_list());
}
