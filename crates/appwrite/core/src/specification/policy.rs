//! Policy, platform and locale metadata.
use super::{DATETIME, Model, Models};
use serde_json::json;

fn policy_id(model: &mut Model) {
    model.required("$id", "string", "Policy ID.", "", "password-dictionary");
}

fn platform_fields(model: &mut Model) {
    model.required("$id", "string", "Platform ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Platform creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Platform update date in ISO 8601 format.", "", DATETIME);
    model.required("name", "string", "Platform name.", "", "My Web App");
    model.required(
        "type",
        "enum",
        "Platform type. Possible values are: windows, apple, android, linux, web.",
        "",
        "web",
    );
    model.rules["type"]["enum"] = json!(["windows", "apple", "android", "linux", "web"]);
    model.rules["type"]["enumSDKName"] = json!("PlatformType");
}

fn policy_password_dictionary() -> Model {
    let mut model = Model::named("Policy Password Dictionary");
    model.conditions.insert("$id".into(), json!("password-dictionary"));
    policy_id(&mut model);
    model.required("enabled", "boolean", "Whether password dictionary policy is enabled.", false, true);
    model.required(
        "denyList",
        "string",
        "Custom passwords blocked by case-sensitive equality when enabled.",
        json!([]),
        json!(["AcmeDefault123!"]),
    );
    model.rules["denyList"]["array"] = json!(true);
    model
}

fn policy_password_history() -> Model {
    let mut model = Model::named("Policy Password History");
    model.conditions.insert("$id".into(), json!("password-history"));
    policy_id(&mut model);
    model.required("total", "integer", "Password history length. A value of 0 means the policy is disabled.", 0, 5);
    model
}

fn policy_password_strength() -> Model {
    let mut model = Model::named("Policy Password Strength");
    model.conditions.insert("$id".into(), json!("password-strength"));
    policy_id(&mut model);
    model.required("min", "integer", "Minimum password length required for user passwords.", 8, 12);
    model.required(
        "uppercase",
        "boolean",
        "Whether passwords must include at least one uppercase letter.",
        false,
        true,
    );
    model.required(
        "lowercase",
        "boolean",
        "Whether passwords must include at least one lowercase letter.",
        false,
        true,
    );
    model.required("number", "boolean", "Whether passwords must include at least one number.", false, true);
    model.required("symbols", "boolean", "Whether passwords must include at least one symbol.", false, true);
    model
}

fn policy_password_personal_data() -> Model {
    let mut model = Model::named("Policy Password Personal Data");
    model.conditions.insert("$id".into(), json!("password-personal-data"));
    policy_id(&mut model);
    model.required("enabled", "boolean", "Whether password personal data policy is enabled.", false, true);
    model.required(
        "denyList",
        "string",
        "Custom terms blocked by case-insensitive substring matching when enabled.",
        json!([]),
        json!(["appwrite"]),
    );
    model.rules["denyList"]["array"] = json!(true);
    model
}

fn policy_password_pwned() -> Model {
    let mut model = Model::named("Policy Password Pwned");
    model.conditions.insert("$id".into(), json!("password-pwned"));
    policy_id(&mut model);
    model.required(
        "enabled",
        "boolean",
        "Whether passwords are checked against known data breaches and the result recorded on the user.",
        true,
        true,
    );
    model.required(
        "sessions",
        "boolean",
        "Whether a sign-in with a breached password is refused until the password is reset.",
        false,
        false,
    );
    model.required(
        "users",
        "boolean",
        "Whether a breached password is rejected when a user signs up or sets a new password.",
        false,
        false,
    );
    model
}

fn policy_password_rotation() -> Model {
    let mut model = Model::named("Policy Password Rotation");
    model.conditions.insert("$id".into(), json!("password-rotation"));
    policy_id(&mut model);
    model.required(
        "enabled",
        "boolean",
        "Whether expired passwords require a reset before email/password sign-in.",
        false,
        true,
    );
    model.required("maxAge", "integer", "Maximum password age in seconds.", 31536000, 31536000);
    model
}

fn policy_session_alert() -> Model {
    let mut model = Model::named("Policy Session Alert");
    model.conditions.insert("$id".into(), json!("session-alert"));
    policy_id(&mut model);
    model.required("enabled", "boolean", "Whether session alert policy is enabled.", false, true);
    model
}

fn policy_session_duration() -> Model {
    let mut model = Model::named("Policy Session Duration");
    model.conditions.insert("$id".into(), json!("session-duration"));
    policy_id(&mut model);
    model.required("duration", "integer", "Session duration in seconds.", 31536000, 3600);
    model
}

fn policy_session_invalidation() -> Model {
    let mut model = Model::named("Policy Session Invalidation");
    model.conditions.insert("$id".into(), json!("session-invalidation"));
    policy_id(&mut model);
    model.required("enabled", "boolean", "Whether session invalidation policy is enabled.", true, true);
    model
}

fn policy_session_limit() -> Model {
    let mut model = Model::named("Policy Session Limit");
    model.conditions.insert("$id".into(), json!("session-limit"));
    policy_id(&mut model);
    model.required(
        "total",
        "integer",
        "Maximum number of sessions allowed per user. A value of 0 means the policy is disabled.",
        0,
        10,
    );
    model
}

fn policy_user_limit() -> Model {
    let mut model = Model::named("Policy User Limit");
    model.conditions.insert("$id".into(), json!("user-limit"));
    policy_id(&mut model);
    model.required(
        "total",
        "integer",
        "Maximum number of users allowed in the project. A value of 0 means the policy is disabled.",
        0,
        100,
    );
    model
}

fn policy_membership_privacy() -> Model {
    let mut model = Model::named("Policy Membership Privacy");
    model.conditions.insert("$id".into(), json!("membership-privacy"));
    policy_id(&mut model);
    model.required("userId", "boolean", "Whether user ID is visible in memberships.", false, true);
    model.required("userEmail", "boolean", "Whether user email is visible in memberships.", false, true);
    model.required("userPhone", "boolean", "Whether user phone is visible in memberships.", false, true);
    model.required("userName", "boolean", "Whether user name is visible in memberships.", false, true);
    model.required("userMFA", "boolean", "Whether user MFA status is visible in memberships.", false, true);
    model.required(
        "userAccessedAt",
        "boolean",
        "Whether user last access time is visible in memberships.",
        false,
        true,
    );
    model
}

fn policy_mfa_factors() -> Model {
    let mut model = Model::named("Policy MFA Factors");
    model.conditions.insert("$id".into(), json!("mfa-factors"));
    policy_id(&mut model);
    model.required("totp", "boolean", "Whether TOTP can be used to complete an MFA challenge.", true, true);
    model.required("email", "boolean", "Whether email can be used to complete an MFA challenge.", true, true);
    model.required("phone", "boolean", "Whether phone (SMS) can be used to complete an MFA challenge.", true, true);
    model.required(
        "custom",
        "boolean",
        "Whether the custom factor can be used to complete an MFA challenge.",
        false,
        true,
    );
    model
}

fn policy_passkey() -> Model {
    let mut model = Model::named("Policy Passkey");
    model.conditions.insert("$id".into(), json!("passkey"));
    policy_id(&mut model);
    model.required(
        "rpId",
        "string",
        "Relying party ID passkeys are bound to. Empty until configured.",
        "",
        "example.com",
    );
    model.required("origins", "string", "Web origins passkeys work on, from the project's platforms on the relying party ID and a localhost web platform. Read-only.", json!([]), json!(["https://app.example.com", "http://localhost"]));
    model.rules["origins"]["array"] = json!(true);
    model
}

fn policy_deny_aliased_email() -> Model {
    let mut model = Model::named("Policy Deny Aliased Email");
    model.conditions.insert("$id".into(), json!("deny-aliased-email"));
    policy_id(&mut model);
    model.required("enabled", "boolean", "Whether the deny aliased email policy is enabled.", false, true);
    model
}

fn policy_deny_disposable_email() -> Model {
    let mut model = Model::named("Policy Deny Disposable Email");
    model.conditions.insert("$id".into(), json!("deny-disposable-email"));
    policy_id(&mut model);
    model.required("enabled", "boolean", "Whether the deny disposable email policy is enabled.", false, true);
    model
}

fn policy_deny_free_email() -> Model {
    let mut model = Model::named("Policy Deny Free Email");
    model.conditions.insert("$id".into(), json!("deny-free-email"));
    policy_id(&mut model);
    model.required("enabled", "boolean", "Whether the deny free email policy is enabled.", false, true);
    model
}

fn policy_deny_corporate_email() -> Model {
    let mut model = Model::named("Policy Deny Corporate Email");
    model.conditions.insert("$id".into(), json!("deny-corporate-email"));
    policy_id(&mut model);
    model.required("enabled", "boolean", "Whether the deny non-corporate email policy is enabled.", false, true);
    model
}

fn policy_deny_realtime_guests() -> Model {
    let mut model = Model::named("Policy Deny Realtime Guests");
    model.conditions.insert("$id".into(), json!("deny-realtime-guests"));
    policy_id(&mut model);
    model.required(
        "enabled",
        "boolean",
        "Whether guests are stopped from subscribing to realtime channels.",
        false,
        true,
    );
    model
}

fn policy_account_devices() -> Model {
    let mut model = Model::named("Policy Account Devices");
    model.conditions.insert("$id".into(), json!("account-devices"));
    policy_id(&mut model);
    model.required(
        "enabled",
        "boolean",
        "Whether account devices are enabled. When disabled, new account devices can no longer be created.",
        true,
        true,
    );
    model
}

fn policy_integrity() -> Model {
    let mut model = Model::named("Policy Integrity");
    model.conditions.insert("$id".into(), json!("integrity"));
    policy_id(&mut model);
    model.required(
        "mode",
        "enum",
        "How client requests without a valid integrity token are treated: disabled, monitor or enforced.",
        "disabled",
        "monitor",
    );
    model.rules["mode"]["enum"] = json!(["disabled", "monitor", "enforced"]);
    model.rules["mode"]["enumSDKName"] = json!("IntegrityMode");
    model.required("duration", "integer", "Integrity token lifetime in seconds.", 3600, 3600);
    model
}

fn auth_provider() -> Model {
    let mut model = Model::named("AuthProvider");
    model.required("key", "string", "Auth Provider.", "", "github");
    model.required("name", "string", "Auth Provider name.", "", "GitHub");
    model.required("appId", "string", "OAuth 2.0 application ID.", "", "259125845563242502");
    model.required("secret", "string", "OAuth 2.0 application secret. Might be JSON string if provider requires extra configuration. This property is write-only and always returned empty.", "", "");
    model.rules["secret"]["format"] = json!("password");
    model.required("enabled", "boolean", "Auth Provider is active and can be used to create session.", false, "");
    model
}

fn platform_web() -> Model {
    let mut model = Model::named("Platform Web");
    model.conditions.insert(
        "type".into(),
        json!([
            "web",
            "flutter-web",
            "unity",
            "flutter-macos",
            "flutter-ios",
            "react-native-ios",
            "apple-ios",
            "apple-macos",
            "apple-watchos",
            "apple-tvos",
            "flutter-android",
            "react-native-android",
            "flutter-windows",
            "flutter-linux"
        ]),
    );
    platform_fields(&mut model);
    model.required("hostname", "string", "Web app hostname. Empty string for other platforms.", "", "app.example.com");
    model.required("integrity", "string", "Provider that verifies requests from this web app: proof-of-work, turnstile or recaptcha. Empty when none is set up.", "", "proof-of-work");
    model.required(
        "key",
        "string",
        "Deprecated for old versions using alias endpoint to create universal platform.",
        "",
        "com.company.appname",
    );
    model.rules["key"]["hidden"] = json!(true);
    model
}

fn platform_apple() -> Model {
    let mut model = Model::named("Platform Apple");
    model.conditions.insert("type".into(), json!("apple"));
    platform_fields(&mut model);
    model.required("bundleIdentifier", "string", "Apple bundle identifier.", "", "com.company.appname");
    model
}

fn platform_android() -> Model {
    let mut model = Model::named("Platform Android");
    model.conditions.insert("type".into(), json!("android"));
    platform_fields(&mut model);
    model.required("applicationId", "string", "Android application ID.", "", "com.company.appname");
    model.required("fingerprints", "string", "SHA-256 fingerprints of the certificates the app is signed with. Passkeys created in the app are accepted when its signature matches one.", json!([]), "14:6D:E9:83:C5:73:06:50:D8:EE:B9:95:2F:34:FC:64:16:A0:83:42:E6:1D:BE:A8:8A:04:96:B2:3F:CF:44:E5");
    model.rules["fingerprints"]["array"] = json!(true);
    model.required(
        "integrity",
        "string",
        "Integrity provider that verifies requests from this app: play-integrity. Empty when none is set up.",
        "",
        "play-integrity",
    );
    model.required("cloudProjectNumber", "string", "Number of the Google Cloud project the app requests Play Integrity tokens with. Empty when Play Integrity is not set up.", "", "123456789012");
    model.required(
        "deviceIntegrity",
        "string",
        "Device level a Play Integrity token must meet: none, basic, device or strong.",
        "none",
        "none",
    );
    model.required(
        "allowUnrecognizedVersion",
        "boolean",
        "Whether versions of the app Google Play does not recognize pass Play Integrity.",
        false,
        false,
    );
    model
}

fn platform_windows() -> Model {
    let mut model = Model::named("Platform Windows");
    model.conditions.insert("type".into(), json!("windows"));
    platform_fields(&mut model);
    model.required("packageIdentifierName", "string", "Windows package identifier name.", "", "com.company.appname");
    model
}

fn platform_linux() -> Model {
    let mut model = Model::named("Platform Linux");
    model.conditions.insert("type".into(), json!("linux"));
    platform_fields(&mut model);
    model.required("packageName", "string", "Linux package name.", "", "com.company.appname");
    model
}

fn platform_list() -> Model {
    let mut model = Model::named("Platforms List");
    model.required("total", "integer", "Total number of platforms in the given project.", 0, 5);
    model.required(
        "platforms",
        json!(["platformWeb", "platformApple", "platformAndroid", "platformWindows", "platformLinux"]),
        "List of platforms.",
        json!([]),
        "",
    );
    model.rules["platforms"]["array"] = json!(true);
    model
}

fn variable() -> Model {
    let mut model = Model::named("Variable");
    model.required("$id", "string", "Variable ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Variable creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Variable creation date in ISO 8601 format.", "", DATETIME);
    model.required("key", "string", "Variable key.", "", "API_KEY");
    model.required(
        "description",
        "string",
        "Optional description for the variable.",
        "",
        "Stripe secret key used at checkout.",
    );
    model.required("value", "string", "Variable value.", "", "myPa$$word1");
    model.required(
        "secret",
        "boolean",
        "Variable secret flag. Secret variables can only be updated or deleted, but never read.",
        false,
        false,
    );
    model.required(
        "resourceType",
        "string",
        "Service to which the variable belongs. Possible values are \"project\", \"function\"",
        "",
        "function",
    );
    model.required("resourceId", "string", "ID of resource to which the variable belongs. If resourceType is \"project\", it is empty. If resourceType is \"function\", it is ID of the function.", "", "myAwesomeFunction");
    model
}

fn country() -> Model {
    let mut model = Model::named("Country");
    model.required("name", "string", "Country name.", "", "United States");
    model.required("code", "string", "Country two-character ISO 3166-1 alpha code.", "", "US");
    model
}

fn continent() -> Model {
    let mut model = Model::named("Continent");
    model.required("name", "string", "Continent name.", "", "Europe");
    model.required("code", "string", "Continent two letter code.", "", "EU");
    model
}

fn language() -> Model {
    let mut model = Model::named("Language");
    model.required("name", "string", "Language name.", "", "Italian");
    model.required("code", "string", "Language two-character ISO 639-1 code, or three-character ISO 639-2 code for languages without one, such as `sgn` for sign languages.", "", "it");
    model.required("nativeName", "string", "Language native name.", "", "Italiano");
    model
}

fn currency() -> Model {
    let mut model = Model::named("Currency");
    model.required("symbol", "string", "Currency symbol.", "", "$");
    model.required("name", "string", "Currency name.", "", "US dollar");
    model.required("symbolNative", "string", "Currency native symbol.", "", "$");
    model.required("decimalDigits", "integer", "Number of decimal digits.", 0, 2);
    model.required("rounding", "double", "Currency digit rounding.", 0, 0);
    model.required(
        "code",
        "string",
        "Currency code in [ISO 4217-1](http://en.wikipedia.org/wiki/ISO_4217) three-character format.",
        "",
        "USD",
    );
    model.required("namePlural", "string", "Currency plural name", "", "US dollars");
    model
}

fn phone() -> Model {
    let mut model = Model::named("Phone");
    model.required("code", "string", "Phone code.", "", "+1");
    model.required("countryCode", "string", "Country two-character ISO 3166-1 alpha code.", "", "US");
    model.required("countryName", "string", "Country name.", "", "United States");
    model
}

pub fn register_policy_models(models: &mut Models) {
    models.insert("policyPasswordDictionary".into(), policy_password_dictionary());
    models.insert("policyPasswordHistory".into(), policy_password_history());
    models.insert("policyPasswordStrength".into(), policy_password_strength());
    models.insert("policyPasswordPersonalData".into(), policy_password_personal_data());
    models.insert("policyPasswordPwned".into(), policy_password_pwned());
    models.insert("policyPasswordRotation".into(), policy_password_rotation());
    models.insert("policySessionAlert".into(), policy_session_alert());
    models.insert("policySessionDuration".into(), policy_session_duration());
    models.insert("policySessionInvalidation".into(), policy_session_invalidation());
    models.insert("policySessionLimit".into(), policy_session_limit());
    models.insert("policyUserLimit".into(), policy_user_limit());
    models.insert("policyMembershipPrivacy".into(), policy_membership_privacy());
    models.insert("policyMfaFactors".into(), policy_mfa_factors());
    models.insert("policyPasskey".into(), policy_passkey());
    models.insert("policyDenyAliasedEmail".into(), policy_deny_aliased_email());
    models.insert("policyDenyDisposableEmail".into(), policy_deny_disposable_email());
    models.insert("policyDenyFreeEmail".into(), policy_deny_free_email());
    models.insert("policyDenyCorporateEmail".into(), policy_deny_corporate_email());
    models.insert("policyDenyRealtimeGuests".into(), policy_deny_realtime_guests());
    models.insert("policyAccountDevices".into(), policy_account_devices());
    models.insert("policyIntegrity".into(), policy_integrity());
    models.insert("authProvider".into(), auth_provider());
    models.insert("platformWeb".into(), platform_web());
    models.insert("platformApple".into(), platform_apple());
    models.insert("platformAndroid".into(), platform_android());
    models.insert("platformWindows".into(), platform_windows());
    models.insert("platformLinux".into(), platform_linux());
    models.insert("platformList".into(), platform_list());
    models.insert("variable".into(), variable());
    models.insert("country".into(), country());
    models.insert("continent".into(), continent());
    models.insert("language".into(), language());
    models.insert("currency".into(), currency());
    models.insert("phone".into(), phone());
}
