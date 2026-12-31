//! Appwrite parameter validators (`Appwrite\Auth\Validator\*`,
//! `Appwrite\Utopia\Database\Validator\CustomId`).

pub mod cron;
pub mod hash;
pub mod public_url;

pub use cron::Cron;

use std::collections::HashSet;

use serde_json::Value;
use utopia_database::validator::key::Key;
use utopia_database::validator::uid::Uid;
use utopia_validators::object::{Url, Validator};

/// Maximum UID length for SQL adapters.
pub const MAX_UID: i64 = 36;

/// `CustomId`: `unique()` or a valid key.
#[derive(Debug, Clone, Copy, Default)]
pub struct CustomId;

impl Validator for CustomId {
    fn description(&self) -> String {
        ProjectCustomId(MAX_UID).description()
    }

    fn is_valid(&self, value: &Value) -> bool {
        ProjectCustomId(MAX_UID).is_valid(value)
    }
}

/// `CustomId(false, $dbForProject->getMaxUidLength())`: a [`CustomId`] as long as the project's
/// database allows.
#[derive(Debug, Clone, Copy)]
pub struct ProjectCustomId(pub i64);

impl Validator for ProjectCustomId {
    fn description(&self) -> String {
        Key::new(false, self.0).description()
    }

    fn is_valid(&self, value: &Value) -> bool {
        match value {
            Value::String(s) => s == "unique()" || Key::new(false, self.0).accepts(s.as_bytes()),
            _ => false,
        }
    }
}

/// `RoleId`: a [`CustomId`] a role can name, as a user's and a team's must. A role leaves out the
/// identifier `0`, which PHP takes as empty.
#[derive(Debug, Clone, Copy, Default)]
pub struct RoleId;

impl Validator for RoleId {
    fn description(&self) -> String {
        CustomId.description()
    }

    fn is_valid(&self, value: &Value) -> bool {
        value != "0" && CustomId.is_valid(value)
    }
}

/// `APP_LIMIT_ROLE_LENGTH`: `project-<projectId>-<role>` is 9 template
/// characters around two 36-character IDs.
pub const LIMIT_ROLE_LENGTH: i64 = 81;

/// `APP_LIMIT_ARRAY_PARAMS_SIZE`.
pub const LIMIT_ARRAY_PARAMS_SIZE: usize = 100;

/// `Key(maxLength: APP_LIMIT_ROLE_LENGTH)`: a team role.
#[derive(Debug, Clone, Copy, Default)]
pub struct Role;

impl Validator for Role {
    fn description(&self) -> String {
        Key::new(false, LIMIT_ROLE_LENGTH).description()
    }

    fn is_valid(&self, value: &Value) -> bool {
        match value {
            Value::String(s) => Key::new(false, LIMIT_ROLE_LENGTH).accepts(s.as_bytes()),
            _ => false,
        }
    }
}

/// `ArrayList(new Key(maxLength: APP_LIMIT_ROLE_LENGTH), APP_LIMIT_ARRAY_PARAMS_SIZE)`: team roles.
pub fn roles() -> utopia_validators::object::ArrayList<Role> {
    utopia_validators::object::ArrayList::new(Role, LIMIT_ARRAY_PARAMS_SIZE)
}

/// `UID` validator (36 chars).
pub fn uid() -> Uid {
    Uid::new(MAX_UID)
}

/// `new UID($dbForProject->getMaxUidLength())`: the modules that size ids by the project's adapter
/// (Functions, Sites, Messaging) rather than the fixed 36 of [`uid`].
pub fn uid_for(db: &utopia_database::Database) -> Uid {
    Uid::new(db.max_uid_length())
}

/// `timezone_identifiers_list()`, which leaves out the aliases kept for backward compatibility.
pub fn timezones() -> Vec<&'static str> {
    let current = |name: &&str| php_std::datetime::TzInfo::get(name).is_some_and(|zone| zone.data().bc);
    php_std::datetime::identifiers().filter(current).collect()
}

/// `Appwrite\Network\Validator\PublicURL` without its DNS lookup, which a validator cannot await
/// (`utopia_dns::lookup::PublicHostname`): an http(s) URL whose host is a known public domain or
/// an IP address.
#[derive(Debug, Clone, Copy)]
pub struct PublicUrl;

impl Validator for PublicUrl {
    fn description(&self) -> String {
        "Value must be a valid URL (http, https) whose hostname is a known public domain".to_owned()
    }

    fn check(&self, value: &Value) -> Result<(), String> {
        let url = Url { allowed_schemes: vec!["http".to_owned(), "https".to_owned()], ..Url::default() };
        url.check(value)?;
        let url = value.as_str().and_then(|url| php_std::url::parse_url(url.as_bytes()));
        let host = url.and_then(|url| url.host().map(|host| String::from_utf8_lossy(&host).into_owned()));
        let host = host.unwrap_or_default();
        let is_address = host.trim_matches(['[', ']']).parse::<std::net::IpAddr>().is_ok();
        if is_address || utopia_domains::Domain::new(&host).is_ok_and(|domain| domain.is_known()) {
            return Ok(());
        }
        Err(format!("Hostname '{host}' is not a known public domain."))
    }

    fn is_valid(&self, value: &Value) -> bool {
        self.check(value).is_ok()
    }
}

/// `KeywordId($keyword, $maxLength)`: the keyword or a valid UID of at most so many characters.
#[derive(Debug, Clone, Copy)]
pub struct KeywordId(pub &'static str, pub i64);

impl Validator for KeywordId {
    fn description(&self) -> String {
        format!("{}. Can also be the keyword {}", Uid::new(self.1).description(), self.0)
    }

    fn is_valid(&self, value: &Value) -> bool {
        match value {
            Value::String(s) => s == self.0 || Key::new(false, self.1).accepts(s.as_bytes()),
            _ => false,
        }
    }
}

const CALLING_CODES: &[&str] = &[
    "1", "7", "20", "27", "30", "31", "32", "33", "34", "36", "39", "40", "41", "43", "44", "45", "46", "47", "48",
    "49", "51", "52", "53", "54", "55", "56", "57", "58", "60", "61", "62", "63", "64", "65", "66", "81", "82", "84",
    "86", "90", "91", "92", "93", "94", "95", "98", "211", "212", "213", "216", "218", "220", "221", "222", "223",
    "224", "225", "226", "227", "228", "229", "230", "231", "232", "233", "234", "235", "236", "237", "238", "239",
    "240", "241", "242", "243", "244", "245", "246", "247", "248", "249", "250", "251", "252", "253", "254", "255",
    "256", "257", "258", "260", "261", "262", "263", "264", "265", "266", "267", "268", "269", "290", "291", "297",
    "298", "299", "350", "351", "352", "353", "354", "355", "356", "357", "358", "359", "370", "371", "372", "373",
    "374", "375", "376", "377", "378", "380", "381", "382", "383", "385", "386", "387", "389", "420", "421", "423",
    "500", "501", "502", "503", "504", "505", "506", "507", "508", "509", "590", "591", "592", "593", "594", "595",
    "596", "597", "598", "599", "670", "671", "672", "673", "674", "675", "676", "677", "678", "679", "680", "681",
    "682", "683", "685", "686", "687", "688", "689", "690", "691", "692", "850", "852", "853", "855", "856", "880",
    "886", "960", "961", "962", "963", "964", "965", "966", "967", "968", "970", "971", "972", "973", "974", "975",
    "976", "977", "992", "993", "994", "995", "996", "998",
];

/// `CallingCode::fromPhoneNumber`.
pub fn calling_code(number: &str) -> Option<&'static str> {
    let digits: String = number.chars().filter(|c| !matches!(c, '+' | ' ' | '(' | ')' | '-')).collect();
    let digits = digits.strip_prefix("00").or_else(|| digits.strip_prefix("011")).unwrap_or(&digits);
    for len in [3, 2, 1] {
        if let Some(prefix) = digits.get(..len)
            && let Some(code) = CALLING_CODES.iter().find(|c| **c == prefix)
        {
            return Some(code);
        }
    }
    None
}

/// `Appwrite\Auth\Validator\Phone`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Phone {
    pub allow_empty: bool,
}

impl Validator for Phone {
    fn description(&self) -> String {
        "Phone number must start with a '+' can have a maximum of fifteen digits.".to_owned()
    }

    fn is_valid(&self, value: &Value) -> bool {
        let Value::String(s) = value else {
            return false;
        };
        if self.allow_empty && s.is_empty() {
            return true;
        }
        utopia_validators::phone(s.as_bytes()) && calling_code(s).is_some()
    }
}

/// `Appwrite\Auth\Validator\Password` (8..256 bytes).
#[derive(Debug, Clone, Copy, Default)]
pub struct Password {
    pub allow_empty: bool,
}

impl Password {
    fn ok(value: &Value, allow_empty: bool) -> bool {
        match value {
            Value::String(s) => (allow_empty && s.is_empty()) || (8..=256).contains(&s.len()),
            _ => false,
        }
    }
}

impl Validator for Password {
    fn description(&self) -> String {
        "Password must be between 8 and 256 characters long.".to_owned()
    }

    fn is_valid(&self, value: &Value) -> bool {
        Self::ok(value, self.allow_empty)
    }
}

/// `PasswordStrength($policy, $allowEmpty)`.
#[derive(Debug, Clone, Default)]
pub struct PasswordStrength {
    pub min: usize,
    pub uppercase: bool,
    pub lowercase: bool,
    pub number: bool,
    pub symbols: bool,
    pub allow_empty: bool,
}

impl PasswordStrength {
    /// Builds the validator from `auths.passwordStrength`.
    pub fn from_policy(policy: Option<&Value>, allow_empty: bool) -> Self {
        let get_bool = |k: &str| policy.and_then(|p| p.get(k)).map(php_std::value::truthy).unwrap_or(false);
        let min = policy
            .and_then(|p| p.get("min"))
            .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
            .unwrap_or(8) as usize;
        Self {
            min,
            uppercase: get_bool("uppercase"),
            lowercase: get_bool("lowercase"),
            number: get_bool("number"),
            symbols: get_bool("symbols"),
            allow_empty,
        }
    }
}

impl Validator for PasswordStrength {
    fn description(&self) -> String {
        let mut rules = vec![format!("between {} and 256 characters long", self.min)];
        if self.uppercase {
            rules.push("include an uppercase letter".into());
        }
        if self.lowercase {
            rules.push("include a lowercase letter".into());
        }
        if self.number {
            rules.push("include a number".into());
        }
        if self.symbols {
            rules.push("include a symbol".into());
        }
        format!("Password must be {}.", rules.join(", "))
    }

    fn is_valid(&self, value: &Value) -> bool {
        if !Password::ok(value, self.allow_empty) {
            return false;
        }
        let Value::String(s) = value else { return false };
        if self.allow_empty && s.is_empty() {
            return true;
        }
        if s.len() < self.min {
            return false;
        }
        if self.uppercase && !s.bytes().any(|b| b.is_ascii_uppercase()) {
            return false;
        }
        if self.lowercase && !s.bytes().any(|b| b.is_ascii_lowercase()) {
            return false;
        }
        if self.number && !s.bytes().any(|b| b.is_ascii_digit()) {
            return false;
        }
        if self.symbols && !symbol().is_match(s.as_bytes()) {
            return false;
        }
        true
    }
}

/// `PasswordDictionary($dictionary, $enabled, $allowEmpty, $denyList)`.
pub struct PasswordDictionary<'a> {
    pub dictionary: &'a HashSet<String>,
    pub enabled: bool,
    pub allow_empty: bool,
    /// The project's own blocked passwords (`auths.passwordDictionaryDenyList`).
    pub deny_list: Vec<String>,
}

impl Validator for PasswordDictionary<'_> {
    fn description(&self) -> String {
        "Password must be between 8 and 256 characters long, and must not be a common or custom blocked password."
            .to_owned()
    }

    fn is_valid(&self, value: &Value) -> bool {
        if !Password::ok(value, self.allow_empty) {
            return false;
        }
        match value {
            Value::String(s) => !(self.enabled && (self.dictionary.contains(s) || self.deny_list.contains(s))),
            _ => false,
        }
    }
}

/// `PersonalData($userId, $email, $name, $phone, strict: false, $allowEmpty,
/// $denyList)`.
pub fn personal_data_ok(
    password: Option<&str>,
    user_id: &str,
    email: Option<&str>,
    name: Option<&str>,
    phone: Option<&str>,
    allow_empty: bool,
    deny_list: &[String],
) -> bool {
    let Some(password) = password else { return false };
    if !Password::ok(&Value::String(password.to_owned()), allow_empty) {
        return false;
    }
    if allow_empty && password.is_empty() {
        return true;
    }
    let pw = password.to_lowercase();
    let check = |needle: &str| !needle.is_empty() && pw.contains(&needle.to_lowercase());
    // PHP's `$field && strpos(...)` skips a falsy field, and "0" is falsy: a password with a 0 in it
    // is not personal data because a field is "0".
    fn field(value: Option<&str>) -> Option<&str> {
        value.filter(|value| *value != "0")
    }
    if field(Some(user_id)).is_some_and(check) {
        return false;
    }
    if let Some(email) = field(email) {
        if check(email) {
            return false;
        }
        if let Some(local) = email.split('@').next()
            && check(local)
        {
            return false;
        }
    }
    if field(name).is_some_and(check) {
        return false;
    }
    if let Some(phone) = field(phone)
        && (check(&phone.replace('+', "")) || check(phone))
    {
        return false;
    }
    !deny_list.iter().any(|term| check(term))
}

/// `PasswordStrength`'s symbol rule, `/[^\p{L}\p{N}\s]/u`, through PCRE2 as PHP runs it.
fn symbol() -> &'static php_std::pcre::Regex {
    static SYMBOL: std::sync::LazyLock<std::sync::Arc<php_std::pcre::Regex>> = std::sync::LazyLock::new(|| {
        php_std::pcre::Regex::compiled(br"/[^\p{L}\p{N}\s]/u")
            .unwrap_or_else(|e| panic!("invalid symbol pattern: {}", String::from_utf8_lossy(&e.message)))
    });
    &SYMBOL
}

/// Reads the common-password dictionary file (one password per line).
pub fn load_dictionary(path: &std::path::Path) -> HashSet<String> {
    match std::fs::read_to_string(path) {
        Ok(content) => content.split('\n').map(str::to_owned).collect(),
        Err(e) => {
            tracing::warn!(path = %path.display(), error = %e, "password dictionary unavailable");
            HashSet::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn phones() {
        let p = Phone::default();
        assert!(p.is_valid(&json!("+16175551212")));
        assert!(p.is_valid(&json!("+910000000000")));
        assert!(p.is_valid(&json!("+2250701234567")));
        assert!(!p.is_valid(&json!("+800000000000")));
        assert!(!p.is_valid(&json!("16175551212")));
        assert!(!p.is_valid(&json!("")));
        assert!(Phone { allow_empty: true }.is_valid(&json!("")));
    }

    #[test]
    fn phones_of_every_locale_country() {
        let codes: std::collections::BTreeMap<String, String> =
            serde_json::from_str(include_str!("../../../../app/config/locale/phones.json")).unwrap();
        // Vatican City was assigned 379 but uses Italy's 39.
        let refused: Vec<_> = codes
            .iter()
            .filter(|(country, code)| *country != "VA" && !Phone::default().is_valid(&json!(format!("+{code}1234567"))))
            .collect();
        assert!(refused.is_empty(), "{refused:?}");
    }

    #[test]
    fn ids() {
        assert!(CustomId.is_valid(&json!("unique()")));
        assert!(CustomId.is_valid(&json!("user1")));
        assert!(!CustomId.is_valid(&json!("_x")));
        assert!(CustomId.is_valid(&json!("0")));
        for (id, valid) in [("0", false), ("", false), ("_x", false), ("00", true), ("0a", true), ("unique()", true)] {
            assert_eq!(RoleId.is_valid(&json!(id)), valid, "{id}");
        }
        assert!(KeywordId("recent()", MAX_UID).is_valid(&json!("recent()")));
        assert_eq!(
            KeywordId("recent()", MAX_UID).description(),
            "UID must contain at most 36 chars. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a leading period, hyphen, or underscore. Can also be the keyword recent()"
        );
    }

    #[test]
    fn passwords() {
        let s = PasswordStrength::from_policy(Some(&json!({"min": 8, "uppercase": true})), false);
        assert!(!s.is_valid(&json!("password")));
        assert!(s.is_valid(&json!("Password")));
        assert_eq!(s.description(), "Password must be between 8 and 256 characters long, include an uppercase letter.");
        assert!(personal_data_ok(Some("secret-pass"), "user1", Some("zz@b.com"), Some("John"), None, false, &[]));
        assert!(!personal_data_ok(Some("john-secret"), "user1", None, Some("John"), None, false, &[]));
    }

    #[test]
    fn personal_data_skips_a_zero_field() {
        // A field of "0" is falsy in PHP and checks nothing; a "0" inside a longer field still counts.
        assert!(personal_data_ok(Some("password01"), "0", Some("0"), Some("0"), Some("0"), false, &[]));
        assert!(!personal_data_ok(Some("password01"), "user1", None, Some("d01"), None, false, &[]));
        // A deny-list term is skipped only when empty, as `$term !== ''` does.
        assert!(!personal_data_ok(Some("password01"), "user1", None, None, None, false, &["0".to_owned()]));
    }

    #[test]
    fn personal_data_lowercases_unicode() {
        assert!(!personal_data_ok(Some("xxjürgen99"), "user1", None, Some("JÜRGEN"), None, false, &[]));
        assert!(!personal_data_ok(Some("ÄRGER-pass"), "user1", None, None, None, false, &["ärger".to_owned()]));
    }

    #[test]
    fn symbols_are_neither_letters_numbers_nor_space() {
        let s = PasswordStrength::from_policy(Some(&json!({"symbols": true})), false);
        assert!(s.is_valid(&json!("abcdefgh!")));
        // Ⓐ is So: alphabetic to Rust's `char::is_alphanumeric`, a symbol to `\p{L}`.
        assert!(s.is_valid(&json!("abcdefghⒶ")));
        // Letters, numbers and white space of any script are not symbols.
        assert!(!s.is_valid(&json!("abcdefghé")));
        assert!(!s.is_valid(&json!("abcdefgh٣")));
        assert!(!s.is_valid(&json!("abcdefghⅫ")));
        assert!(!s.is_valid(&json!("abcd efgh\u{3000}")));
    }

    #[test]
    fn deny_lists() {
        let deny = vec!["Acme".to_owned(), String::new()];
        // Personal data: a blocked term anywhere, case-insensitively; an empty term blocks nothing.
        assert!(!personal_data_ok(Some("my-acme-pass"), "user1", None, None, None, false, &deny));
        assert!(personal_data_ok(Some("other-pass"), "user1", None, None, None, false, &deny));
        // Dictionary: the whole password, exactly, and only when the dictionary is enabled.
        let dictionary = HashSet::new();
        let deny_list = vec!["acmecorp1".to_owned()];
        let mut validator =
            PasswordDictionary { dictionary: &dictionary, enabled: true, allow_empty: false, deny_list };
        assert!(!validator.is_valid(&json!("acmecorp1")));
        assert!(validator.is_valid(&json!("Acmecorp1")));
        assert!(validator.is_valid(&json!("acmecorp12")));
        validator.enabled = false;
        assert!(validator.is_valid(&json!("acmecorp1")));
    }

    #[test]
    fn a_public_url_names_a_known_domain_or_an_address() {
        for url in [
            "https://appwrite.io/a?b=c",
            "http://example.co.uk:8080",
            "http://93.184.216.34/",
            "http://[2606:4700::1]/",
        ] {
            assert_eq!(PublicUrl.check(&url.into()), Ok(()), "{url}");
        }
        for (url, host) in [
            ("http://localhost/", "localhost"),
            ("http://appwrite/v1", "appwrite"),
            ("http://db.internal", "db.internal"),
            ("http://metadata.svc.cluster.local", "metadata.svc.cluster.local"),
        ] {
            let reason = format!("Hostname '{host}' is not a known public domain.");
            assert_eq!(PublicUrl.check(&url.into()), Err(reason), "{url}");
        }
        for url in ["", "example.com", "ftp://example.com/a", "file:///etc/passwd", "javascript:alert(1)"] {
            assert!(PublicUrl.check(&url.into()).is_err_and(|reason| reason.contains("URL")), "{url}");
        }
    }
}
