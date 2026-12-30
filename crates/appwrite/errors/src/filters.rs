//! Noise: events dropped before they are stored, since no one can act on them.

use crate::event::Event;

/// Why an event is noise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Noise {
    /// Sent by a crawler or a link scanner.
    Bot,
    /// Raised in a browser extension's script.
    Extension,
    /// A cross-origin script's error, which the browser hides: no message, no frames.
    ScriptError,
    /// A browser warning that breaks nothing.
    Benign,
    /// A hydration or DOM error on a page a translator or a password manager changed.
    MutatedPage,
}

impl Noise {
    pub fn as_str(self) -> &'static str {
        match self {
            Noise::Bot => "bot",
            Noise::Extension => "extension",
            Noise::ScriptError => "script_error",
            Noise::Benign => "benign",
            Noise::MutatedPage => "mutated_page",
        }
    }
}

const EXTENSIONS: &[&str] = &[
    "chrome-extension://",
    "moz-extension://",
    "safari-extension://",
    "safari-web-extension://",
    "ms-browser-extension://",
];

const BENIGN: &[&str] = &[
    "ResizeObserver loop limit exceeded",
    "ResizeObserver loop completed with undelivered notifications",
    // Outlook's link scanner rejects with this when it opens a link in an email.
    "Object Not Found Matching Id:",
];

const HYDRATION: &[&str] = &[
    "Hydration failed because",
    "There was an error while hydrating",
    "Text content does not match server-rendered HTML",
    "Minified React error #418",
    "Minified React error #423",
    "Minified React error #425",
    "Failed to execute 'removeChild' on 'Node'",
    "Failed to execute 'insertBefore' on 'Node'",
];

/// Tags an SDK sets when the page was changed under the app.
const MUTATED: &[&str] = &["translated", "mutated"];

/// Whether the event is noise, and why. `user_agent` is the client's, as the API received it.
pub fn noise(event: &Event, user_agent: &str) -> Option<Noise> {
    if utopia_user_agent::detection::bot(user_agent.as_bytes()).is_some() {
        return Some(Noise::Bot);
    }
    let raised = event.exception.last();
    let frames = raised.and_then(|exception| exception.stacktrace.as_ref()).map_or(&[][..], |s| &s.frames);
    // The innermost frame says whose code threw: an extension that wraps page code still shows it.
    if frames.last().is_some_and(|frame| {
        [&frame.abs_path, &frame.filename].iter().any(|file| EXTENSIONS.iter().any(|scheme| file.starts_with(scheme)))
    }) {
        return Some(Noise::Extension);
    }
    let value = raised.map(|exception| exception.value.as_str()).filter(|value| !value.is_empty());
    let text = value.unwrap_or(&event.message);
    if frames.is_empty() && text.trim().trim_end_matches('.').eq_ignore_ascii_case("Script error") {
        return Some(Noise::ScriptError);
    }
    if BENIGN.iter().any(|benign| text.contains(benign)) {
        return Some(Noise::Benign);
    }
    let mutated = MUTATED.iter().any(|tag| event.tags.get(*tag).is_some_and(|value| value == "true"));
    if mutated && HYDRATION.iter().any(|hydration| text.contains(hydration)) {
        return Some(Noise::MutatedPage);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Exception, Frame, Stacktrace};

    const CHROME: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

    fn raised(value: &str, files: &[&str]) -> Event {
        let frames = files.iter().map(|file| Frame { abs_path: (*file).into(), ..Frame::default() }).collect();
        let exception = Exception {
            kind: "Error".into(),
            value: value.into(),
            stacktrace: Some(Stacktrace { frames }),
            ..Exception::default()
        };
        Event { exception: vec![exception], ..Event::default() }
    }

    #[test]
    fn an_application_error_is_kept() {
        assert_eq!(noise(&raised("x is undefined", &["https://example.com/app.js"]), CHROME), None);
        assert_eq!(noise(&Event { message: "Payment failed".into(), ..Event::default() }, ""), None);
    }

    #[test]
    fn bots_are_noise() {
        let event = raised("x is undefined", &["https://example.com/app.js"]);
        let googlebot = "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)";

        assert_eq!(noise(&event, googlebot), Some(Noise::Bot));
        assert_eq!(noise(&event, "Slackbot-LinkExpanding 1.0"), Some(Noise::Bot));
    }

    #[test]
    fn an_error_an_extension_raised_is_noise() {
        let extension = raised("boom", &["https://example.com/app.js", "chrome-extension://abc/content.js"]);
        let wrapped = raised("boom", &["moz-extension://abc/hook.js", "https://example.com/app.js"]);

        assert_eq!(noise(&extension, CHROME), Some(Noise::Extension));
        assert_eq!(noise(&wrapped, CHROME), None, "page code raised it, through an extension's wrapper");
    }

    #[test]
    fn a_script_error_without_frames_is_noise() {
        assert_eq!(noise(&raised("Script error.", &[]), CHROME), Some(Noise::ScriptError));
        assert_eq!(
            noise(&Event { message: "Script error".into(), ..Event::default() }, CHROME),
            Some(Noise::ScriptError)
        );
        assert_eq!(noise(&raised("Script error.", &["https://example.com/app.js"]), CHROME), None);
    }

    #[test]
    fn benign_browser_warnings_are_noise() {
        let resize = raised("ResizeObserver loop completed with undelivered notifications.", &[]);
        let outlook = raised("Non-Error promise rejection captured with value: Object Not Found Matching Id:2", &[]);

        assert_eq!(noise(&resize, CHROME), Some(Noise::Benign));
        assert_eq!(noise(&outlook, CHROME), Some(Noise::Benign));
    }

    #[test]
    fn hydration_errors_are_noise_only_on_a_changed_page() {
        let mut event = raised("Hydration failed because the server rendered HTML didn't match the client.", &[]);
        assert_eq!(noise(&event, CHROME), None);

        event.tags.insert("translated".into(), "true".into());
        assert_eq!(noise(&event, CHROME), Some(Noise::MutatedPage));

        let mut dom = raised("NotFoundError: Failed to execute 'removeChild' on 'Node'", &[]);
        dom.tags.insert("mutated".into(), "true".into());
        assert_eq!(noise(&dom, CHROME), Some(Noise::MutatedPage));
    }
}
