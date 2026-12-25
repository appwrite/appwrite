//! Numbers as command lines write them and as media files spell them.

/// `value` with up to three decimals, no trailing zeroes, and no decimal point
/// when it is whole.
pub(crate) fn decimal(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.is_empty() || text == "-0" { "0".to_owned() } else { text.to_owned() }
}

/// `value` rounded to `places` decimals.
pub(crate) fn round(value: f64, places: i32) -> f64 {
    let factor = 10f64.powi(places);
    (value * factor).round() / factor
}

/// The number `text` starts with, or 0. Probes and manifests write numbers as
/// text, sometimes with a unit behind them.
pub(crate) fn float(text: &str) -> f64 {
    let text = text.trim_start();
    let end = text
        .char_indices()
        .take_while(|&(at, c)| c.is_ascii_digit() || c == '.' || (at == 0 && (c == '-' || c == '+')))
        .last()
        .map_or(0, |(at, c)| at + c.len_utf8());
    // An exponent only counts when the whole text is a number.
    text.trim_end().parse().or_else(|_| text[..end].parse()).ok().filter(|value: &f64| value.is_finite()).unwrap_or(0.0)
}

/// The whole number `text` starts with, or 0.
pub(crate) fn integer(text: &str) -> i64 {
    // Exact for anything written as an integer; a float only for the rest.
    text.trim().parse().unwrap_or_else(|_| float(text) as i64)
}

/// The count `text` starts with, or 0.
pub(crate) fn count(text: &str) -> u64 {
    integer(text).try_into().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimals_are_written_the_way_command_lines_want_them() {
        assert_eq!(decimal(6.0), "6");
        assert_eq!(decimal(10.0), "10");
        assert_eq!(decimal(0.0), "0");
        assert_eq!(decimal(2.5), "2.5");
        assert_eq!(decimal(1.0 / 3.0), "0.333");
    }

    #[test]
    fn text_is_read_up_to_its_first_character_that_is_no_number() {
        assert_eq!(float("64.500000"), 64.5);
        assert_eq!(float("1.25x"), 1.25);
        assert_eq!(float("4.000000,"), 4.0);
        assert_eq!(float("N/A"), 0.0);
        assert_eq!(float(""), 0.0);
        assert_eq!(float("inf"), 0.0);
        assert_eq!(integer("9007199254740993"), 9_007_199_254_740_993);
        assert_eq!(integer("-90"), -90);
        assert_eq!(integer("25.9"), 25);
    }
}
