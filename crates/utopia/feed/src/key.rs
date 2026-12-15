//! Backend key shaping, matching `Utopia\Feed\Key`.
//!
//! Names may contain `:` (the delimiter keys join on), so `%` and `:` are escaped reversibly.

/// The key a feed's events live under (`feed:<escaped>`).
pub fn feed(name: &str) -> String {
    format!("feed:{}", escape(name))
}

/// The key a consumer's cursor position lives under (`feed:<feed>:cursor:<consumer>`).
pub fn cursor(feed_name: &str, consumer: &str) -> String {
    format!("feed:{}:cursor:{}", escape(feed_name), escape(consumer))
}

/// The key a feed's newest ID lives under (`feed:<escaped>:tip`).
pub fn tip(name: &str) -> String {
    format!("{}:tip", feed(name))
}

/// Escapes `%` first, then `:`, so the encoding stays reversible.
fn escape(name: &str) -> String {
    name.replace('%', "%25").replace(':', "%3A")
}
