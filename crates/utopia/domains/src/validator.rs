//! Domain validation against the installed suffix list.
use serde_json::Value;
/// `Utopia\Domains\Validator\RegistrableDomain::isValid()`: a lowercase domain name, not an
/// IP address, under a known public suffix without being one.
pub fn registrable_domain(value: &str) -> bool {
    use utopia_validators::object::Validator as _;
    if php_std::string::strtolower(value.as_bytes()).as_ref() != value.as_bytes() {
        return false;
    }
    let valid = utopia_validators::object::Domain::default().is_valid(&Value::String(value.to_owned()));
    if !valid || utopia_validators::ip_str(value.as_bytes(), utopia_validators::IpType::All) {
        return false;
    }
    crate::Domain::new(value).is_ok_and(|domain| domain.is_known() && domain.suffix() != value)
}

/// PHP PublicDomain accepts URLs and an explicit allowlist of additional public domains.
pub fn public_domain(value: &str, allowed: &[&str]) -> bool {
    let host;
    let value = if php_std::filter::validate_url(value.as_bytes(), 0, None).unwrap_or(false) {
        let Some(bytes) = php_std::url::parse_url(value.as_bytes()).and_then(|u| u.host()) else { return false };
        host = String::from_utf8_lossy(&bytes).into_owned();
        &host
    } else {
        value
    };
    crate::Domain::new(value).is_ok_and(|d| d.is_known() || allowed.contains(&d.get()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suffixes_and_urls() {
        assert!(registrable_domain("app.example.co.uk"));
        for s in ["com", "github.io", "example.unknown", "EXAMPLE.com", "127.0.0.1", "https://example.com", "-a.com"] {
            assert!(!registrable_domain(s), "{s}");
        }
    }

    #[test]
    fn public_hosts_and_overrides() {
        assert!(public_domain("https://app.example.com:8443/path", &[]));
        assert!(public_domain("app.example.com", &[]));
        assert!(!public_domain("example.internal", &[]));
        assert!(public_domain("https://EXAMPLE.internal/path", &["example.internal"]));
        assert!(!public_domain("sub.example.internal", &["example.internal"]));
    }
}
