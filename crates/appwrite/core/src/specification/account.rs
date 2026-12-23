//! Account, identity, session and locale contracts in SDK registration order.
use super::DATETIME;
use super::{Model, Models};
use serde_json::{Value, json};

fn client_details(model: &mut Model) {
    model.required("osCode", "string", "Operating system code name. View list of [available options](https://github.com/appwrite/appwrite/blob/master/docs/lists/os.json).", "", "Mac");
    model.required("osName", "string", "Operating system name.", "", "Mac");
    model.required("osVersion", "string", "Operating system version.", "", "Mac");
    model.required("clientType", "string", "Client type.", "", "browser");
    model.required("clientCode", "string", "Client code name. View list of [available options](https://github.com/appwrite/appwrite/blob/master/docs/lists/clients.json).", "", "CM");
    model.required("clientName", "string", "Client name.", "", "Chrome Mobile iOS");
    model.required("clientVersion", "string", "Client version.", "", "84.0");
    model.required("clientEngine", "string", "Client engine name.", "", "WebKit");
    model.required("clientEngineVersion", "string", "Client engine name.", "", "605.1.15");
    model.required("deviceName", "string", "Device name.", "", "smartphone");
    model.required("deviceBrand", "string", "Device brand name.", "", "Google");
    model.required("deviceModel", "string", "Device model name.", "", "Nexus 5");
    model.required("countryCode", "string", "Country two-character ISO 3166-1 alpha code.", "", "US");
    model.required("countryName", "string", "Country name.", "", "United States");
}

fn presence() -> Model {
    let mut model = Model::named("Presence");
    model.required("$id", "string", "Presence ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Presence creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Presence update date in ISO 8601 format.", "", DATETIME);
    model.required(
        "$permissions",
        "string",
        "Presence permissions. [Learn more about permissions](https://appwrite.io/docs/permissions).",
        "",
        json!(["read(\"any\")"]),
    );
    model.rules["$permissions"]["array"] = json!(true);
    model.required("userId", "string", "User ID.", "", "674af8f3e12a5f9ac0be");
    model.optional("status", "string", "Presence status.", Value::Null, "online");
    model.required("source", "string", "Presence source.", "", "HTTP");
    model.optional("expiresAt", "datetime", "Presence expiry date in ISO 8601 format.", Value::Null, DATETIME);
    model.optional("metadata", "json", "Presence metadata.", Value::Null, json!({"key": "value"}));
    model
}

fn log() -> Model {
    let mut model = Model::named("Log");
    model.required("event", "string", "Event name.", "", "account.sessions.create");
    model.required("userId", "string", "User ID of the actor recorded for this log. During impersonation, this is the original impersonator, not the impersonated target user.", "", "610fc2f985ee0");
    model.required(
        "userEmail",
        "string",
        "User email of the actor recorded for this log. During impersonation, this is the original impersonator.",
        "",
        "john@appwrite.io",
    );
    model.required(
        "userName",
        "string",
        "User name of the actor recorded for this log. During impersonation, this is the original impersonator.",
        "",
        "John Doe",
    );
    model.required("mode", "string", "API mode when event triggered.", "", "admin");
    model.required("userType", "string", "User type who triggered the audit log. Possible values: user, admin, guest, hidden, keyProject, keyAccount, keyOrganization.", "", "user");
    model.required("ip", "string", "IP session in use when the session was created.", "", "127.0.0.1");
    model.required("time", "datetime", "Log creation date in ISO 8601 format.", "", DATETIME);
    client_details(&mut model);
    model
}

// Only the server-side User model includes password metadata.
fn user(include_password: bool) -> Model {
    let mut model = Model::named(if include_password { "User" } else { "Account" });
    model.required("$id", "string", "User ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "User creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "User update date in ISO 8601 format.", "", DATETIME);
    model.required("name", "string", "User name.", "", "John Doe");
    if include_password {
        model.optional(
            "password",
            "string",
            "Hashed user password.",
            "",
            "$argon2id$v=19$m=2048,t=4,p=3$aUZjLnliVWRINmFNTWMudg$5S+x+7uA31xFnrHFT47yFwcJeaP0w92L/4LdgrVRXxE",
        );
        model.rules["password"]["credential"] = json!(true);
        model.rules["password"]["format"] = json!("password");
        model.optional("hash", "string", "Password hashing algorithm.", "", "argon2");
        model.rules["hash"]["credential"] = json!(true);
        model.optional(
            "hashOptions",
            json!(["algoArgon2", "algoScrypt", "algoScryptModified", "algoBcrypt", "algoPhpass", "algoSha", "algoMd5"]),
            "Password hashing algorithm configuration.",
            json!([]),
            json!({}),
        );
        model.rules["hashOptions"]["credential"] = json!(true);
    }
    model.required("registration", "datetime", "User registration date in ISO 8601 format.", "", DATETIME);
    model.required("status", "boolean", "User status. Pass `true` for enabled and `false` for disabled.", true, true);
    model.required("labels", "string", "Labels for the user.", json!([]), json!(["vip"]));
    model.rules["labels"]["array"] = json!(true);
    model.required("passwordUpdate", "datetime", "Password update time in ISO 8601 format.", "", DATETIME);
    model.required("email", "string", "User email address.", "", "john@appwrite.io");
    model.required("phone", "string", "User phone number in E.164 format.", "", "+4930901820");
    model.required("emailVerification", "boolean", "Email verification status.", false, true);
    model.optional("emailCanonical", "string", "Canonical form of the user email address.", "", "john@appwrite.io");
    model.optional(
        "emailIsFree",
        "boolean",
        "Whether the user email is from a free email provider.",
        Value::Null,
        true,
    );
    model.optional(
        "emailIsDisposable",
        "boolean",
        "Whether the user email is from a disposable email provider.",
        Value::Null,
        false,
    );
    model.optional(
        "emailIsCorporate",
        "boolean",
        "Whether the user email is from a corporate domain.",
        Value::Null,
        true,
    );
    model.optional(
        "emailIsCanonical",
        "boolean",
        "Whether the user email is in its canonical form.",
        Value::Null,
        true,
    );
    model.optional("passwordPwned", "boolean", "Whether the password was found in a known data breach the last time it was checked. Null when the password has never been checked.", Value::Null, false);
    model.required("phoneVerification", "boolean", "Phone verification status.", false, true);
    model.required("mfa", "boolean", "Multi factor authentication status.", false, true);
    model.required(
        "prefs",
        "preferences",
        "User preferences as a key-value object",
        json!({}),
        json!({"theme": "pink", "timezone": "UTC"}),
    );
    model.required("targets", "target", "A user-owned message receiver. A single user may have multiple e.g. emails, phones, and a browser. Each target is registered with a single provider.", json!([]), json!([]));
    model.rules["targets"]["array"] = json!(true);
    model.required(
        "accessedAt",
        "datetime",
        "Most recent access date in ISO 8601 format. This attribute is only updated again after 24 hours.",
        "",
        DATETIME,
    );
    model.optional("impersonator", "boolean", "Whether the user can impersonate other users.", false, false);
    model.optional("impersonatorUserId", "string", "ID of the original actor performing the impersonation. Present only when the current request is impersonating another user. Internal audit logs attribute the action to this user, while the impersonated target is recorded only in internal audit payload data.", Value::Null, "5e5ea5c16897e");
    model
}

fn hash_options(title: &str, kind: &str) -> Model {
    let mut model = Model::named(title);
    model.conditions.insert("type".into(), kind.into());
    model.required("type", "string", "Algo type.", kind, kind);
    model
}

fn algo_scrypt() -> Model {
    let mut model = hash_options("AlgoScrypt", "scrypt");
    model.required("costCpu", "integer", "CPU complexity of computed hash.", 8, 8);
    model.required("costMemory", "integer", "Memory complexity of computed hash.", 14, 14);
    model.required("costParallel", "integer", "Parallelization of computed hash.", 1, 1);
    model.required("length", "integer", "Length used to compute hash.", 64, 64);
    model
}

fn algo_scrypt_modified() -> Model {
    let mut model = hash_options("AlgoScryptModified", "scryptMod");
    model.required("salt", "string", "Salt used to compute hash.", "", "UxLMreBr6tYyjQ==");
    model.required("saltSeparator", "string", "Separator used to compute hash.", "", "Bw==");
    model.required(
        "signerKey",
        "string",
        "Key used to compute hash.",
        "",
        "XyEKE9RcTDeLEsL/RjwPDBv/RqDl8fb3gpYEOQaPihbxf1ZAtSOHCjuAAa7Q3oHpCYhXSN9tizHgVOwn6krflQ==",
    );
    model.rules["signerKey"]["format"] = json!("password");
    model
}

fn algo_argon2() -> Model {
    let mut model = hash_options("AlgoArgon2", "argon2");
    model.required("memoryCost", "integer", "Memory used to compute hash.", 0, 65536);
    model.required("timeCost", "integer", "Amount of time consumed to compute hash", 0, 4);
    model.required("threads", "integer", "Number of threads used to compute hash.", 0, 3);
    model
}

fn preferences() -> Model {
    let mut model = Model::named("Preferences");
    model.additional_properties = true;
    model.sample.insert("language".into(), json!("en"));
    model.sample.insert("timezone".into(), json!("UTC"));
    model.sample.insert("darkTheme".into(), json!(true));
    model
}

fn session() -> Model {
    let mut model = Model::named("Session");
    model.required("$id", "string", "Session ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Session creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Session update date in ISO 8601 format.", "", DATETIME);
    model.required("userId", "string", "User ID.", "", "5e5bb8c16897e");
    model.required(
        "userName",
        "string",
        "Name of the user the session belongs to. Lets a client label the account, for example in an account switcher.",
        "",
        "John Doe",
    );
    model.required("expire", "datetime", "Session expiration date in ISO 8601 format.", "", DATETIME);
    model.required("provider", "string", "Session Provider.", "", "email");
    model.required("providerUid", "string", "Session Provider User ID.", "", "user@example.com");
    model.required(
        "providerAccessToken",
        "string",
        "Session Provider Access Token.",
        "",
        "MTQ0NjJkZmQ5OTM2NDE1ZTZjNGZmZjI3",
    );
    model.rules["providerAccessToken"]["credential"] = json!(true);
    model.rules["providerAccessToken"]["format"] = json!("password");
    model.required(
        "providerAccessTokenExpiry",
        "datetime",
        "The date of when the access token expires in ISO 8601 format.",
        "",
        DATETIME,
    );
    model.required(
        "providerRefreshToken",
        "string",
        "Session Provider Refresh Token.",
        "",
        "MTQ0NjJkZmQ5OTM2NDE1ZTZjNGZmZjI3",
    );
    model.rules["providerRefreshToken"]["credential"] = json!(true);
    model.rules["providerRefreshToken"]["format"] = json!("password");
    model.required("ip", "string", "IP in use when the session was created.", "", "127.0.0.1");
    client_details(&mut model);
    model.required("current", "boolean", "Returns true if this the current user session.", false, true);
    model.required("factors", "string", "Returns a list of active session factors.", json!([]), json!(["email"]));
    model.rules["factors"]["array"] = json!(true);
    model.required(
        "secret",
        "string",
        "Secret used to authenticate the user. Only included if the request was made with an API key",
        "",
        "5e5bb8c16897e",
    );
    model.rules["secret"]["sensitive"] = json!(true);
    model.rules["secret"]["format"] = json!("password");
    model.required(
        "mfaUpdatedAt",
        "datetime",
        "Most recent date in ISO 8601 format when the session successfully passed MFA challenge.",
        "",
        DATETIME,
    );
    model
}

fn device() -> Model {
    let mut model = Model::named("Device");
    model.required("$id", "string", "Device ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Device creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Device update date in ISO 8601 format.", "", DATETIME);
    model.required("expire", "datetime", "Device expiration date in ISO 8601 format.", "", DATETIME);
    model.required("activeSessionId", "string", "ID of the session that is currently active on the device. Empty when no session is active, for example right after the active session was deleted.", "", "5e5bb8c16897e");
    model.required(
        "sessions",
        "session",
        "List of sessions the device holds. Switch between them to change the active account.",
        json!([]),
        json!([]),
    );
    model.rules["sessions"]["array"] = json!(true);
    model.required("secret", "string", "Secret used to authenticate the device. Carried by the device cookie; only included in the response if the request was made with an API key.", "", "5e5bb8c16897e");
    model.rules["secret"]["sensitive"] = json!(true);
    model.rules["secret"]["format"] = json!("password");
    model
}

fn identity() -> Model {
    let mut model = Model::named("Identity");
    model.required("$id", "string", "Identity ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Identity creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Identity update date in ISO 8601 format.", "", DATETIME);
    model.required("userId", "string", "User ID.", "", "5e5bb8c16897e");
    model.required("provider", "string", "Identity Provider.", "", "email");
    model.required("providerUid", "string", "ID of the User in the Identity Provider.", "", "5e5bb8c16897e");
    model.required("providerEmail", "string", "Email of the User in the Identity Provider.", "", "user@example.com");
    model.required(
        "providerAccessToken",
        "string",
        "Identity Provider Access Token.",
        "",
        "MTQ0NjJkZmQ5OTM2NDE1ZTZjNGZmZjI3",
    );
    model.rules["providerAccessToken"]["credential"] = json!(true);
    model.rules["providerAccessToken"]["format"] = json!("password");
    model.required(
        "providerAccessTokenExpiry",
        "datetime",
        "The date of when the access token expires in ISO 8601 format.",
        "",
        DATETIME,
    );
    model.required(
        "providerRefreshToken",
        "string",
        "Identity Provider Refresh Token.",
        "",
        "MTQ0NjJkZmQ5OTM2NDE1ZTZjNGZmZjI3",
    );
    model.rules["providerRefreshToken"]["credential"] = json!(true);
    model.rules["providerRefreshToken"]["format"] = json!("password");
    model.required("providerIdToken", "string", "Identity Provider ID token (JWT) from the most recent native sign-in. Empty for identities created through the browser OAuth2 flow.", "", "eyJhbGciOiJSUzI1NiIsImtpZCI6IjBhYzNmMWQwNWExYjhlN2YifQ.eyJzdWIiOiIxMTAxNjk0ODQ0NzQzODYyNzYzMzQifQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c");
    model.rules["providerIdToken"]["credential"] = json!(true);
    model.rules["providerIdToken"]["format"] = json!("password");
    model
}

fn notification() -> Model {
    let mut model = Model::named("Notification");
    model.required("$id", "string", "Notification ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Notification creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Notification update date in ISO 8601 format.", "", DATETIME);
    model.optional("messageId", "string", "Stable message ID used for dedup.", "", "session.create");
    model.required("type", "string", "Notification type: info, warning, error. A monitor alert's notification takes its severity, which can also be critical.", "info", "info");
    model.required("channel", "string", "Channel: email, sms, push, console, webhook.", "", "email");
    model.required("resourceType", "string", "Resource type this notification is addressed to.", "", "users");
    model.required("resourceId", "string", "Resource ID this notification is addressed to.", "", "5e5bb8c16897e");
    model.required("parentResourceType", "string", "Parent resource type for the notification.", "", "projects");
    model.required("parentResourceId", "string", "Parent resource ID for the notification.", "", "5e5bb8c16897e");
    model.optional("projectId", "string", "Project the notification pertains to.", "", "5e5bb8c16897e");
    model.required(
        "teamId",
        "string",
        "Organization the notification pertains to. Empty when the notification is not about an organization.",
        "",
        "5e5bb8c16897e",
    );
    model.required(
        "subjectType",
        "string",
        "Kind of thing the notification is about, such as alerts. Empty when it is about nothing that changes.",
        "",
        "alerts",
    );
    model.required("subjectId", "string", "ID of the thing the notification is about. Each later change to it updates this notification. Empty when subjectType is empty.", "", "5e5bb8c16897e");
    model.required(
        "status",
        "string",
        "Where the subject stands: firing, acknowledged or resolved for an alert. Empty when subjectType is empty.",
        "",
        "firing",
    );
    model.required("title", "string", "Notification title.", "", "New sign-in detected");
    model.required("body", "string", "Notification body.", "", "A new device signed in to your account.");
    model.optional("read", "boolean", "Whether the notification has been read.", false, false);
    model.optional(
        "firstSeen",
        "datetime",
        "First time the notification was viewed from a notification logo.",
        Value::Null,
        DATETIME,
    );
    model.optional(
        "lastSeen",
        "datetime",
        "Most recent time the notification was viewed from a notification logo.",
        Value::Null,
        DATETIME,
    );
    model
}

fn token() -> Model {
    let mut model = Model::named("Token");
    model.required("$id", "string", "Token ID.", "", "bb8ea5c16897e");
    model.required("$createdAt", "datetime", "Token creation date in ISO 8601 format.", "", DATETIME);
    model.required("userId", "string", "User ID.", "", "5e5ea5c168bb8");
    model.required("secret", "string", "Token secret key. This will return an empty string unless the response is returned using an API key or as part of a webhook payload.", "", "");
    model.rules["secret"]["sensitive"] = json!(true);
    model.rules["secret"]["format"] = json!("password");
    model.required("expire", "datetime", "Token expiration date in ISO 8601 format.", "", DATETIME);
    model.required("phrase", "string", "Security phrase of a token. Empty if security phrase was not requested when creating a token. It includes randomly generated phrase which is also sent in the external resource such as email.", "", "Golden Fox");
    model
}

fn jwt() -> Model {
    let mut model = Model::named("JWT");
    model.required("jwt", "string", "JWT encoded string.", "", "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c");
    model.rules["jwt"]["format"] = json!("password");
    model
}

fn integrity_token() -> Model {
    let mut model = Model::named("Integrity Token");
    model.required("token", "string", "Integrity token. Send it in the X-Appwrite-Integrity header until it expires.", "", "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c");
    model.rules["token"]["format"] = json!("password");
    model.required("expire", "datetime", "Token expiration date in ISO 8601 format.", "", DATETIME);
    model.required(
        "ttl",
        "integer",
        "Token lifetime in seconds, so a client can refresh it without relying on its own clock.",
        0,
        3600,
    );
    model
}

fn integrity_challenge() -> Model {
    let mut model = Model::named("Integrity Challenge");
    model.required(
        "$id",
        "string",
        "Challenge ID. Send it back with the answer to receive an integrity token.",
        "",
        "bb8ea5c16897e9",
    );
    model.required("challenge", "string", "Play Integrity only: the value to attest. Pass its hex SHA-256 as the requestHash of the Play Integrity token. Empty for proof-of-work.", "", "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08");
    model.required("cloudProjectNumber", "string", "Play Integrity only: the Google Cloud project number to prepare the standard Play Integrity request with. Empty for proof-of-work.", "", "123456789012");
    model.required("nonce", "string", "Proof-of-work only: the nonce to hash. The answer is a string where the SHA-256 of nonce, a colon and the answer starts with at least `difficulty` zero bits. Empty for Play Integrity.", "", "5e5ea5c16897e5e5e3b4e9a3c7f0d2a1");
    model.required(
        "difficulty",
        "integer",
        "Proof-of-work only: leading zero bits the hash must have. 0 for Play Integrity.",
        0,
        18,
    );
    model.required("expire", "datetime", "Challenge expiration date in ISO 8601 format.", "", DATETIME);
    model
}

fn integrity_debug_token() -> Model {
    let mut model = Model::named("Integrity Debug Token");
    model.required("$id", "string", "Debug token ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Debug token creation date in ISO 8601 format.", "", DATETIME);
    model.required("name", "string", "Debug token name.", "", "Android emulator");
    model.required(
        "secret",
        "string",
        "Debug token secret, returned only when the token is created. Empty everywhere else.",
        "",
        "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
    );
    model.rules["secret"]["format"] = json!("password");
    model
}

fn locale() -> Model {
    let mut model = Model::named("Locale");
    model.required("ip", "string", "User IP address.", "", "127.0.0.1");
    model.required(
        "countryCode",
        "string",
        "Country code in [ISO 3166-1](http://en.wikipedia.org/wiki/ISO_3166-1) two-character format",
        "",
        "US",
    );
    model.required("country", "string", "Country name. This field support localization.", "", "United States");
    model.required("continentCode", "string", "Continent code. A two character continent code \"AF\" for Africa, \"AN\" for Antarctica, \"AS\" for Asia, \"EU\" for Europe, \"NA\" for North America, \"OC\" for Oceania, and \"SA\" for South America.", "", "NA");
    model.required("continent", "string", "Continent name. This field support localization.", "", "North America");
    model.required("eu", "boolean", "True if country is part of the European Union.", false, false);
    model.required(
        "currency",
        "string",
        "Currency code in [ISO 4217-1](http://en.wikipedia.org/wiki/ISO_4217) three-character format",
        "",
        "USD",
    );
    model
}

fn locale_code() -> Model {
    let mut model = Model::named("LocaleCode");
    model.required(
        "code",
        "string",
        "Locale codes in [ISO 639-1](https://en.wikipedia.org/wiki/List_of_ISO_639-1_codes)",
        "",
        "en-us",
    );
    model.required("name", "string", "Locale name", "", "US");
    model
}

pub fn register_account_models(models: &mut Models) {
    models.insert("presence".into(), presence());
    models.insert("log".into(), log());
    models.insert("user".into(), user(true));
    models.insert("algoMd5".into(), hash_options("AlgoMD5", "md5"));
    models.insert("algoSha".into(), hash_options("AlgoSHA", "sha"));
    models.insert("algoPhpass".into(), hash_options("AlgoPHPass", "phpass"));
    models.insert("algoBcrypt".into(), hash_options("AlgoBcrypt", "bcrypt"));
    models.insert("algoScrypt".into(), algo_scrypt());
    models.insert("algoScryptModified".into(), algo_scrypt_modified());
    models.insert("algoArgon2".into(), algo_argon2());
    models.insert("account".into(), user(false));
    models.insert("preferences".into(), preferences());
    models.insert("session".into(), session());
    models.insert("device".into(), device());
    models.insert("identity".into(), identity());
    models.insert("notification".into(), notification());
    models.insert("token".into(), token());
    models.insert("jwt".into(), jwt());
    models.insert("integrityToken".into(), integrity_token());
    models.insert("integrityChallenge".into(), integrity_challenge());
    models.insert("integrityDebugToken".into(), integrity_debug_token());
    models.insert("locale".into(), locale());
    models.insert("localeCode".into(), locale_code());
}
