//! The project's policies, each with its own fields.
use crate::passkeys;
use appwrite_core::database::Project;
use appwrite_core::integrity;
use appwrite_core::platform::ProjectPolicy;
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize)]
pub(crate) struct PolicyList {
    pub total: i64,
    pub policies: Vec<Policy>,
}

#[derive(Serialize)]
pub(crate) struct Policy {
    #[serde(rename = "$id")]
    id: &'static str,
    #[serde(flatten)]
    settings: Settings,
}

#[derive(Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
enum Settings {
    Edition(serde_json::Map<String, Value>),
    Switch {
        enabled: bool,
    },
    DenyList {
        enabled: bool,
        deny_list: Vec<String>,
    },
    Limit {
        total: i64,
    },
    PasswordStrength {
        min: i64,
        uppercase: bool,
        lowercase: bool,
        number: bool,
        symbols: bool,
    },
    PasswordPwned {
        enabled: bool,
        sessions: bool,
        users: bool,
    },
    PasswordRotation {
        enabled: bool,
        max_age: i64,
    },
    SessionDuration {
        duration: i64,
    },
    MembershipPrivacy {
        user_id: bool,
        user_email: bool,
        user_phone: bool,
        user_name: bool,
        #[serde(rename = "userMFA")]
        user_mfa: bool,
        user_accessed_at: bool,
    },
    MfaFactors {
        totp: bool,
        email: bool,
        phone: bool,
        custom: bool,
    },
    Passkey {
        rp_id: String,
        origins: Vec<String>,
    },
    Integrity {
        mode: String,
        duration: i64,
    },
}

const YEAR: i64 = 31_536_000;

impl Policy {
    /// The policy with this ID, with the defaults a project starts with.
    pub fn new(id: &str, project: &Project, extra: &[ProjectPolicy]) -> Option<Self> {
        let switch = |key: &str, default: bool| Settings::Switch { enabled: project.auth_bool(key, default) };
        let limit = |key: &str| Settings::Limit { total: project.auth_int(key, 0) };
        let deny_list = |key: &str, list: &str| Settings::DenyList {
            enabled: project.auth_bool(key, false),
            deny_list: project.auth_strings(list),
        };

        let (id, settings) = match id {
            "password-dictionary" => {
                ("password-dictionary", deny_list("passwordDictionary", "passwordDictionaryDenyList"))
            }
            "password-history" => ("password-history", limit("passwordHistory")),
            "password-strength" => return Some(Self::password_strength(project.auth("passwordStrength"))),
            "password-personal-data" => {
                ("password-personal-data", deny_list("personalDataCheck", "personalDataDenyList"))
            }
            "password-pwned" => {
                let stored = project.auth("passwordPwned");
                let settings = Settings::PasswordPwned {
                    enabled: flag(stored, "enabled", true),
                    sessions: flag(stored, "sessions", false),
                    users: flag(stored, "users", false),
                };
                ("password-pwned", settings)
            }
            "password-rotation" => {
                let stored = project.auth("passwordRotation");
                let settings = Settings::PasswordRotation {
                    enabled: flag(stored, "enabled", false),
                    max_age: integer(stored, "maxAge", YEAR),
                };
                ("password-rotation", settings)
            }
            "session-alert" => ("session-alert", switch("sessionAlerts", false)),
            "session-duration" => {
                ("session-duration", Settings::SessionDuration { duration: project.auth_int("duration", YEAR) })
            }
            "session-invalidation" => ("session-invalidation", switch("invalidateSessions", true)),
            "session-limit" => ("session-limit", limit("maxSessions")),
            "user-limit" => ("user-limit", limit("limit")),
            "membership-privacy" => {
                let shown = |key: &str| project.auth_bool(key, false);
                let settings = Settings::MembershipPrivacy {
                    user_id: shown("membershipsUserId"),
                    user_email: shown("membershipsUserEmail"),
                    user_phone: shown("membershipsUserPhone"),
                    user_name: shown("membershipsUserName"),
                    user_mfa: shown("membershipsMfa"),
                    user_accessed_at: shown("membershipsUserAccessedAt"),
                };
                ("membership-privacy", settings)
            }
            "mfa-factors" => {
                let stored = project.auth("mfaFactors");
                let settings = Settings::MfaFactors {
                    totp: flag(stored, "totp", true),
                    email: flag(stored, "email", true),
                    phone: flag(stored, "phone", true),
                    custom: flag(stored, "custom", false),
                };
                ("mfa-factors", settings)
            }
            "deny-aliased-email" => ("deny-aliased-email", switch("canonicalEmails", false)),
            "deny-disposable-email" => ("deny-disposable-email", switch("disposableEmails", false)),
            "deny-free-email" => ("deny-free-email", switch("freeEmails", false)),
            "deny-corporate-email" => ("deny-corporate-email", switch("corporateEmails", false)),
            "deny-realtime-guests" => ("deny-realtime-guests", switch("realtimeGuests", false)),
            "passkey" => {
                let rp_id = project.auth("passkeyRpId").and_then(Value::as_str).unwrap_or_default().to_owned();
                ("passkey", Settings::Passkey { rp_id, origins: passkeys::origins(project) })
            }
            "account-devices" => ("account-devices", switch("accountDevices", true)),
            "integrity" => {
                let mode = project.auth("integrity").and_then(Value::as_str).unwrap_or("disabled").to_owned();
                let duration = project.auth_int("integrityDuration", integrity::DURATION);
                ("integrity", Settings::Integrity { mode, duration })
            }
            _ => {
                let policy = extra.iter().find(|policy| policy.id == id)?;
                let mut settings = (policy.settings)(project);
                settings.shift_remove("$id");
                (policy.id, Settings::Edition(settings))
            }
        };

        Some(Self { id, settings })
    }

    pub fn password_strength(stored: Option<&Value>) -> Self {
        let settings = Settings::PasswordStrength {
            min: integer(stored, "min", 8),
            uppercase: flag(stored, "uppercase", false),
            lowercase: flag(stored, "lowercase", false),
            number: flag(stored, "number", false),
            symbols: flag(stored, "symbols", false),
        };

        Self { id: "password-strength", settings }
    }
}

fn flag(stored: Option<&Value>, key: &str, default: bool) -> bool {
    stored.and_then(|settings| settings.get(key)).and_then(Value::as_bool).unwrap_or(default)
}

fn integer(stored: Option<&Value>, key: &str, default: i64) -> i64 {
    stored.and_then(|settings| settings.get(key)).and_then(Value::as_i64).unwrap_or(default)
}
