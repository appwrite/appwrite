/// `trim()` of PHP.
pub fn trim(value: &str) -> &str {
    value.trim_matches([' ', '\n', '\r', '\t', '\u{b}', '\0'])
}
