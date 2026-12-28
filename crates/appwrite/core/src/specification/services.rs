//! MFA, messaging, transaction and migration response contracts.
use super::{DATETIME, Model, Models};
use serde_json::{Value, json};

fn mfa_challenge() -> Model {
    let mut model = Model::named("MFA Challenge");
    model.required("$id", "string", "Token ID.", "", "bb8ea5c16897e");
    model.required("$createdAt", "datetime", "Token creation date in ISO 8601 format.", "", DATETIME);
    model.required("userId", "string", "User ID.", "", "5e5ea5c168bb8");
    model.required("expire", "datetime", "Token expiration date in ISO 8601 format.", "", DATETIME);
    model
}

fn mfa_challenge_secret() -> Model {
    let mut model = mfa_challenge();
    model.name = "MFA Challenge Secret".into();
    model.required(
        "code",
        "string",
        "Challenge code to be delivered to the end user through a custom channel.",
        "",
        "446372",
    );
    model.rules["code"]["credential"] = json!(true);
    model.rules["code"]["format"] = json!("password");
    model
}

fn token_secret() -> Model {
    let mut model = Model::named("Token Secret");
    model.required("$id", "string", "Token ID.", "", "bb8ea5c16897e");
    model.required("$createdAt", "datetime", "Token creation date in ISO 8601 format.", "", DATETIME);
    model.required("userId", "string", "User ID.", "", "5e5ea5c168bb8");
    model.required(
        "secret",
        "string",
        "Token secret key. Exchange it for a session with the create session endpoint.",
        "",
        "",
    );
    model.rules["secret"]["format"] = json!("password");
    model.required("expire", "datetime", "Token expiration date in ISO 8601 format.", "", DATETIME);
    model.required("phrase", "string", "Security phrase of a token. Empty if security phrase was not requested when creating a token. It includes randomly generated phrase which is also sent in the external resource such as email.", "", "Golden Fox");
    model
}

fn qr_token() -> Model {
    let mut model = Model::named("QR Token");
    model.required("$id", "string", "QR token ID.", "", "bb8ea5c16897e");
    model.required("$createdAt", "datetime", "QR token creation date in ISO 8601 format.", "", DATETIME);
    model.required("secret", "string", "QR token secret. Only included when the token is created. Keep it on the device that is signing in: it reads the token status and, once the token is approved, it is exchanged for a session with the create session endpoint.", "", "");
    model.rules["secret"]["format"] = json!("password");
    model.required("url", "string", "URL to show as a QR code. It is the URL the token was created with, with the token ID added as the `tokenId` query parameter.", "", "https://example.com/approve?tokenId=bb8ea5c16897e");
    model.required("phrase", "string", "Security phrase of the token. Empty if a security phrase was not requested when creating the token. Show it on both devices so the user can confirm they match before approving.", "", "Golden Fox");
    model.required(
        "status",
        "string",
        "QR token status. Possible values are: `pending`, `approved`, `rejected`, or `expired`.",
        "pending",
        "pending",
    );
    model.required("expire", "datetime", "QR token expiration date in ISO 8601 format.", "", DATETIME);
    model.required(
        "ip",
        "string",
        "IP in use when the token was created: the IP of the device that is signing in.",
        "",
        "127.0.0.1",
    );
    model.required("osCode", "string", "Operating system code name. View list of [available options](https://github.com/appwrite/appwrite/blob/master/docs/lists/os.json).", "", "Mac");
    model.required("osName", "string", "Operating system name.", "", "Mac");
    model.required("osVersion", "string", "Operating system version.", "", "Mac");
    model.required("clientType", "string", "Client type.", "", "browser");
    model.required("clientCode", "string", "Client code name. View list of [available options](https://github.com/appwrite/appwrite/blob/master/docs/lists/clients.json).", "", "CM");
    model.required("clientName", "string", "Client name.", "", "Chrome Mobile iOS");
    model.required("clientVersion", "string", "Client version.", "", "84.0");
    model.required("clientEngine", "string", "Client engine name.", "", "WebKit");
    model.required("clientEngineVersion", "string", "Client engine version.", "", "605.1.15");
    model.required("deviceName", "string", "Device name.", "", "smartphone");
    model.required("deviceBrand", "string", "Device brand name.", "", "Google");
    model.required("deviceModel", "string", "Device model name.", "", "Nexus 5");
    model.required("countryCode", "string", "Country two-character ISO 3166-1 alpha code.", "", "US");
    model.required("countryName", "string", "Country name.", "", "United States");
    model
}

fn qr_token_approval() -> Model {
    let mut model = Model::named("QR Token Approval");
    model.required("tokenId", "string", "QR token ID.", "", "bb8ea5c16897e");
    model.required(
        "status",
        "string",
        "QR token status. Possible values are: `pending`, `approved`, `rejected`, or `expired`.",
        "pending",
        "approved",
    );
    model.required(
        "userId",
        "string",
        "ID of the user who approved the token. Empty unless the token is approved.",
        "",
        "5e5ea5c168bb8",
    );
    model
}

fn passkey() -> Model {
    let mut model = Model::named("Passkey");
    model.required("$id", "string", "Passkey ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Passkey creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Passkey update date in ISO 8601 format.", "", DATETIME);
    model.required("name", "string", "Passkey name.", "", "My laptop");
    model.required(
        "accessedAt",
        "datetime",
        "Most recent sign-in with this passkey in ISO 8601 format. Empty until the passkey is used to sign in.",
        "",
        DATETIME,
    );
    model
}

fn passkey_challenge() -> Model {
    let mut model = Model::named("Passkey Challenge");
    model.required(
        "$id",
        "string",
        "Challenge ID. When signing in, pass it back with the credential to receive a token.",
        "",
        "bb8ea5c16897e",
    );
    model.required("$createdAt", "datetime", "Challenge creation date in ISO 8601 format.", "", DATETIME);
    model.required(
        "passkeyId",
        "string",
        "ID of the passkey being registered. Empty for sign-in challenges.",
        "",
        "5e5ea5c16897e",
    );
    model.required("expire", "datetime", "Challenge expiration date in ISO 8601 format.", "", DATETIME);
    model.required("publicKey", "json", "WebAuthn options in JSON form. Pass them to `PublicKeyCredential.parseCreationOptionsFromJSON()` when registering, or `PublicKeyCredential.parseRequestOptionsFromJSON()` when signing in.", json!({}), json!({"challenge": "PBN-3LnR1ZxSSpC0TgJsbUu92mcdgErmvtne916-yPs", "rpId": "example.com", "userVerification": "required"}));
    model
}

fn passkey_list() -> Model {
    let mut model = Model::named("Passkeys List");
    model.required("total", "integer", "Total number of passkeys that matched your query.", 0, 5);
    model.required("passkeys", "passkey", "List of passkeys.", json!([]), "");
    model.rules["passkeys"]["array"] = json!(true);
    model
}

fn mfa_recovery_codes() -> Model {
    let mut model = Model::named("MFA Recovery Codes");
    model.required("recoveryCodes", "string", "Recovery codes.", json!([]), json!(["a3kf0-s0cl2", "s0co1-as98s"]));
    model.rules["recoveryCodes"]["array"] = json!(true);
    model.rules["recoveryCodes"]["format"] = json!("password");
    model
}

fn mfa_type() -> Model {
    let mut model = Model::named("MFAType");
    model.required("secret", "string", "Secret token used for TOTP factor.", "", "[SHARED_SECRET]");
    model.rules["secret"]["format"] = json!("password");
    model.required(
        "uri",
        "string",
        "URI for authenticator apps.",
        "",
        "otpauth://totp/appwrite:user@example.com?secret=[SHARED_SECRET]&issuer=appwrite",
    );
    model.rules["uri"]["format"] = json!("password");
    model
}

fn mfa_factors() -> Model {
    let mut model = Model::named("MFAFactors");
    model.required("totp", "boolean", "Can TOTP be used for MFA challenge for this account.", false, true);
    model.required("phone", "boolean", "Can phone (SMS) be used for MFA challenge for this account.", false, true);
    model.required("email", "boolean", "Can email be used for MFA challenge for this account.", false, true);
    model.required(
        "recoveryCode",
        "boolean",
        "Can recovery code be used for MFA challenge for this account.",
        false,
        true,
    );
    model.required("custom", "boolean", "Can custom factor be used for MFA challenge for this account.", false, true);
    model
}

fn provider() -> Model {
    let mut model = Model::named("Provider");
    model.required("$id", "string", "Provider ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Provider creation time in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Provider update date in ISO 8601 format.", "", DATETIME);
    model.required("name", "string", "The name for the provider instance.", "", "Mailgun");
    model.required("provider", "string", "The name of the provider service.", "", "mailgun");
    model.required("enabled", "boolean", "Is provider enabled?", true, true);
    model.required("type", "string", "Type of provider.", "", "sms");
    model.required(
        "credentials",
        "json",
        "Provider credentials. Secret values are write-only and never returned.",
        json!({}),
        json!({"key": "123456789"}),
    );
    model.optional("options", "json", "Provider options.", json!({}), json!({"from": "sender-email@mydomain"}));
    model
}

fn message() -> Model {
    let mut model = Model::named("Message");
    model.required("$id", "string", "Message ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Message creation time in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Message update date in ISO 8601 format.", "", DATETIME);
    model.required("providerType", "string", "Message provider type.", "", "email");
    model.rules["providerType"]["enum"] = json!(["email", "sms", "push"]);
    model.required("topics", "string", "Topic IDs set as recipients.", "", json!(["5e5ea5c16897e"]));
    model.rules["topics"]["array"] = json!(true);
    model.required("users", "string", "User IDs set as recipients.", "", json!(["5e5ea5c16897e"]));
    model.rules["users"]["array"] = json!(true);
    model.required("targets", "enum", "Target IDs set as recipients.", "", json!(["5e5ea5c16897e"]));
    model.rules["targets"]["array"] = json!(true);
    // The runtime clock default is not an SDK default.
    model.optional("scheduledAt", "datetime", "The scheduled time for message.", Value::Null, DATETIME);
    model.optional("deliveredAt", "datetime", "The time when the message was delivered.", "", DATETIME);
    model.optional(
        "deliveryErrors",
        "string",
        "Delivery errors if any.",
        "",
        json!(["Failed to send message to target 5e5ea5c16897e: Credentials not valid."]),
    );
    model.rules["deliveryErrors"]["array"] = json!(true);
    model.required("deliveredTotal", "integer", "Number of recipients the message was delivered to.", 0, 1);
    model.required(
        "data",
        "json",
        "Data of the message.",
        json!([]),
        json!({"subject": "Welcome to Appwrite", "content": "Hi there, welcome to Appwrite family."}),
    );
    model.required("status", "enum", "Status of delivery.", "draft", "processing");
    model.rules["status"]["enum"] = json!(["draft", "processing", "scheduled", "sent", "failed"]);
    model
}

fn topic() -> Model {
    let mut model = Model::named("Topic");
    model.required("$id", "string", "Topic ID.", "", "259125845563242502");
    model.required("$createdAt", "datetime", "Topic creation time in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Topic update date in ISO 8601 format.", "", DATETIME);
    model.required("name", "string", "The name of the topic.", "", "events");
    model.required(
        "description",
        "string",
        "Optional description for the topic.",
        "",
        "Order status updates sent to customers.",
    );
    model.required("emailTotal", "integer", "Total count of email subscribers subscribed to the topic.", 0, 100);
    model.required("smsTotal", "integer", "Total count of SMS subscribers subscribed to the topic.", 0, 100);
    model.required("pushTotal", "integer", "Total count of push subscribers subscribed to the topic.", 0, 100);
    model.required("subscribe", "string", "Subscribe permissions.", json!(["users"]), "users");
    model.rules["subscribe"]["array"] = json!(true);
    model.optional(
        "qos",
        "integer",
        "MQTT QoS for delivery on this topic. Null lets the subscriber choose their level.",
        Value::Null,
        1,
    );
    model.optional("expiry", "integer", "Message retention in seconds for offline delivery. Null inherits the lowest expiry of the project's enabled Appwrite providers, or the 7-day ledger window if none sets one.", Value::Null, 604800);
    model
}

fn transaction() -> Model {
    let mut model = Model::named("Transaction");
    model.required("$id", "string", "Transaction ID.", "", "259125845563242502");
    model.required("$createdAt", "datetime", "Transaction creation time in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Transaction update date in ISO 8601 format.", "", DATETIME);
    model.required(
        "status",
        "string",
        "Current status of the transaction. One of: pending, committing, committed, rolled_back, failed.",
        "pending",
        "pending",
    );
    model.required("operations", "integer", "Number of operations in the transaction.", 0, 5);
    model.required("expiresAt", "datetime", "Expiration time in ISO 8601 format.", "", DATETIME);
    model
}

fn subscriber() -> Model {
    let mut model = Model::named("Subscriber");
    model.required("$id", "string", "Subscriber ID.", "", "259125845563242502");
    model.required("$createdAt", "datetime", "Subscriber creation time in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Subscriber update date in ISO 8601 format.", "", DATETIME);
    model.required("targetId", "string", "Target ID.", "", "259125845563242502");
    model.required("target", "target", "Target.", json!([]), json!({"$id": "259125845563242502", "$createdAt": "2020-10-15T06:38:00.000+00:00", "$updatedAt": "2020-10-15T06:38:00.000+00:00", "providerType": "email", "providerId": "259125845563242502", "name": "ageon-app-email", "identifier": "random-mail@email.org", "userId": "5e5ea5c16897e"}));
    model.required("userId", "string", "Topic ID.", "", "5e5ea5c16897e");
    model.required("userName", "string", "User Name.", "", "Aegon Targaryen");
    model.required("topicId", "string", "Topic ID.", "", "259125845563242502");
    model.required(
        "providerType",
        "string",
        "The target provider type. Can be one of the following: `email`, `sms` or `push`.",
        "",
        "email",
    );
    model
}

fn target() -> Model {
    let mut model = Model::named("Target");
    model.required("$id", "string", "Target ID.", "", "259125845563242502");
    model.required("$createdAt", "datetime", "Target creation time in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Target update date in ISO 8601 format.", "", DATETIME);
    model.required("name", "string", "Target Name.", "", "Apple iPhone 12");
    model.required("userId", "string", "User ID.", "", "259125845563242502");
    model.optional("providerId", "string", "Provider ID.", "", "259125845563242502");
    model.required(
        "providerType",
        "string",
        "The target provider type. Can be one of the following: `email`, `sms` or `push`.",
        "",
        "email",
    );
    model.required("identifier", "string", "The target identifier.", "", "token");
    model.required("expired", "boolean", "Is the target expired.", false, false);
    model
}

fn migration() -> Model {
    let mut model = Model::named("Migration");
    model.required("$id", "string", "Migration ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Migration creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Variable creation date in ISO 8601 format.", "", DATETIME);
    model.required("status", "string", "Migration status ( pending, processing, failed, completed ) ", "", "pending");
    model.required(
        "stage",
        "string",
        "Migration stage ( init, processing, source-check, destination-check, migrating, finished )",
        "",
        "init",
    );
    model.required("source", "string", "A string containing the type of source of the migration.", "", "Appwrite");
    model.required(
        "destination",
        "string",
        "A string containing the type of destination of the migration.",
        "Appwrite",
        "Appwrite",
    );
    model.required("resources", "string", "Resources to migrate.", json!([]), json!(["user"]));
    model.rules["resources"]["array"] = json!(true);
    model.required("resourceId", "string", "ID of the resource being migrated.", "", "collectionId");
    model.required("resourceInternalId", "string", "Internal ID of the resource being migrated.", "", "1");
    model.required("resourceType", "string", "Type of the resource being migrated.", "", "collection");
    model.required(
        "parentResourceId",
        "string",
        "ID of the parent resource that contains the migrated resource.",
        "",
        "databaseId",
    );
    model.required(
        "parentResourceInternalId",
        "string",
        "Internal ID of the parent resource that contains the migrated resource.",
        "",
        "1",
    );
    model.required(
        "parentResourceType",
        "string",
        "Type of the parent resource that contains the migrated resource.",
        "",
        "database",
    );
    model.required(
        "destinationResourceId",
        "string",
        "ID of the destination resource created or overwritten by the migration.",
        "",
        "databaseId",
    );
    model.required(
        "destinationResourceInternalId",
        "string",
        "Internal ID of the destination resource created or overwritten by the migration.",
        "",
        "1",
    );
    model.required(
        "destinationResourceType",
        "string",
        "Type of the destination resource created or overwritten by the migration.",
        "",
        "database",
    );
    model.required("statusCounters", "json", "A group of counters that represent the total progress of the migration.", json!({}), "{\"Database\": {\"PENDING\": 0, \"SUCCESS\": 1, \"ERROR\": 0, \"SKIP\": 0, \"PROCESSING\": 0, \"WARNING\": 0}}");
    model.required(
        "resourceData",
        "json",
        "An array of objects containing the report data of the resources that were migrated.",
        json!([]),
        "[{\"resource\":\"Database\",\"id\":\"public\",\"status\":\"SUCCESS\",\"message\":\"\"}]",
    );
    model.rules["resourceData"]["array"] = json!(true);
    model.required("errors", "string", "All errors that occurred during the migration process.", json!([]), json!([]));
    model.rules["errors"]["array"] = json!(true);
    model.required(
        "options",
        "json",
        "Migration options used during the migration process.",
        json!({}),
        "{\"bucketId\": \"exports\", \"notify\": false}",
    );
    model
}

fn migration_report() -> Model {
    let mut model = Model::named("Migration Report");
    model.required("user", "integer", "Number of users to be migrated.", 0, 20);
    model.required("team", "integer", "Number of teams to be migrated.", 0, 20);
    model.required("membership", "integer", "Number of memberships to be migrated.", 0, 20);
    model.required("database", "integer", "Number of databases to be migrated.", 0, 20);
    model.required("row", "integer", "Number of rows to be migrated.", 0, 20);
    model.required("file", "integer", "Number of files to be migrated.", 0, 20);
    model.required("bucket", "integer", "Number of buckets to be migrated.", 0, 20);
    model.required("function", "integer", "Number of functions to be migrated.", 0, 20);
    model.required("platform", "integer", "Number of platforms to be migrated.", 0, 5);
    model.required("api-key", "integer", "Number of API keys to be migrated.", 0, 5);
    model.required("project-variable", "integer", "Number of project variables to be migrated.", 0, 5);
    model.required("webhook", "integer", "Number of webhooks to be migrated.", 0, 5);
    model.required(
        "auth-methods",
        "integer",
        "Number of auth-method configs to be migrated (always 0 or 1 — the project-level flag bundle).",
        0,
        1,
    );
    model.required(
        "project-protocols",
        "integer",
        "Number of protocol configs to be migrated (always 0 or 1 — the project-level REST/GraphQL/WebSocket flags).",
        0,
        1,
    );
    model.required(
        "project-labels",
        "integer",
        "Number of label sets to be migrated (always 0 or 1 — the project-level RBAC label array).",
        0,
        1,
    );
    model.required(
        "project-preferences",
        "integer",
        "Number of project preference sets to be migrated (always 0 or 1).",
        0,
        1,
    );
    model.required("project-services", "integer", "Number of service configs to be migrated (always 0 or 1 — the project-level enable/disable flags for all 17 services).", 0, 1);
    model.required("policies", "integer", "Number of policy bundles to be migrated (always 0 or 1 — the project-level security policies covering password rules, session behavior, user limits, and membership privacy).", 0, 1);
    model.required("smtp", "integer", "Number of SMTP configurations to be migrated (always 0 or 1 — the project-level custom SMTP settings; password is not exposed by the source API).", 0, 1);
    model.required("rule", "integer", "Number of custom-domain proxy rules to be migrated. Auto-generated `.appwrite.network` rules are skipped — they are recreated by parent Function/Site migration.", 0, 5);
    model.required(
        "project-email-template",
        "integer",
        "Number of custom email templates to be migrated (one per templateId × locale pair).",
        0,
        7,
    );
    model.required("project-environment", "integer", "Number of project environments to be migrated. Each is recreated under a new ID, empty: its own resources belong to a separate project.", 0, 2);
    model.required("site", "integer", "Number of sites to be migrated.", 0, 5);
    model.required("provider", "integer", "Number of providers to be migrated.", 0, 5);
    model.required("topic", "integer", "Number of topics to be migrated.", 0, 10);
    model.required("subscriber", "integer", "Number of subscribers to be migrated.", 0, 100);
    model.required("message", "integer", "Number of messages to be migrated.", 0, 50);
    model.required("size", "integer", "Size of files to be migrated in mb.", 0, 30000);
    model.required("version", "string", "Version of the Appwrite instance to be migrated.", "", "1.4.0");
    model.required("oauth2-provider", "integer", "Number of OAuth2 provider configurations to be migrated. Secrets (clientSecret, p8File) are never migrated — destination admin must re-enter them per provider.", 0, 5);
    model.required(
        "analytics-visitors",
        "integer",
        "Number of days of analytics visitor totals to be imported.",
        0,
        180,
    );
    model.required("analytics-pages", "integer", "Number of days of analytics page breakdowns to be imported.", 0, 180);
    model.required(
        "analytics-entry-pages",
        "integer",
        "Number of days of analytics entry page breakdowns to be imported.",
        0,
        180,
    );
    model.required(
        "analytics-exit-pages",
        "integer",
        "Number of days of analytics exit page breakdowns to be imported.",
        0,
        180,
    );
    model.required(
        "analytics-sources",
        "integer",
        "Number of days of analytics referrer source breakdowns to be imported.",
        0,
        180,
    );
    model.required(
        "analytics-utm-sources",
        "integer",
        "Number of days of analytics UTM source breakdowns to be imported.",
        0,
        180,
    );
    model.required(
        "analytics-utm-mediums",
        "integer",
        "Number of days of analytics UTM medium breakdowns to be imported.",
        0,
        180,
    );
    model.required(
        "analytics-utm-campaigns",
        "integer",
        "Number of days of analytics UTM campaign breakdowns to be imported.",
        0,
        180,
    );
    model.required(
        "analytics-countries",
        "integer",
        "Number of days of analytics country breakdowns to be imported.",
        0,
        180,
    );
    model.required(
        "analytics-regions",
        "integer",
        "Number of days of analytics region breakdowns to be imported.",
        0,
        180,
    );
    model.required(
        "analytics-cities",
        "integer",
        "Number of days of analytics city breakdowns to be imported.",
        0,
        180,
    );
    model.required(
        "analytics-devices",
        "integer",
        "Number of days of analytics device breakdowns to be imported.",
        0,
        180,
    );
    model.required(
        "analytics-browsers",
        "integer",
        "Number of days of analytics browser breakdowns to be imported.",
        0,
        180,
    );
    model.required(
        "analytics-operating-systems",
        "integer",
        "Number of days of analytics operating system breakdowns to be imported.",
        0,
        180,
    );
    model.required(
        "analytics-event-names",
        "integer",
        "Number of days of analytics custom event breakdowns to be imported.",
        0,
        180,
    );
    model.required(
        "analytics-hostnames",
        "integer",
        "Number of days of analytics hostname breakdowns to be imported.",
        0,
        180,
    );
    model.required(
        "analytics-channels",
        "integer",
        "Number of days of analytics channel breakdowns to be imported.",
        0,
        180,
    );
    model.required(
        "analytics-utm-contents",
        "integer",
        "Number of days of analytics UTM content breakdowns to be imported.",
        0,
        180,
    );
    model.required(
        "analytics-utm-terms",
        "integer",
        "Number of days of analytics UTM term breakdowns to be imported.",
        0,
        180,
    );
    model
}

fn firebase_project() -> Model {
    let mut model = Model::named("MigrationFirebaseProject");
    model.required("projectId", "string", "Project ID.", "", "my-project");
    model.required("displayName", "string", "Project display name.", "", "My Project");
    model
}

pub fn register_services_models(models: &mut Models) {
    models.insert("mfaChallenge".into(), mfa_challenge());
    models.insert("mfaChallengeSecret".into(), mfa_challenge_secret());
    models.insert("tokenSecret".into(), token_secret());
    models.insert("qrToken".into(), qr_token());
    models.insert("qrTokenApproval".into(), qr_token_approval());
    models.insert("passkey".into(), passkey());
    models.insert("passkeyChallenge".into(), passkey_challenge());
    models.insert("passkeyList".into(), passkey_list());
    models.insert("mfaRecoveryCodes".into(), mfa_recovery_codes());
    models.insert("mfaType".into(), mfa_type());
    models.insert("mfaFactors".into(), mfa_factors());
    models.insert("provider".into(), provider());
    models.insert("message".into(), message());
    models.insert("topic".into(), topic());
    models.insert("transaction".into(), transaction());
    models.insert("subscriber".into(), subscriber());
    models.insert("target".into(), target());
    models.insert("migration".into(), migration());
    models.insert("migrationReport".into(), migration_report());
    models.insert("firebaseProject".into(), firebase_project());
}
