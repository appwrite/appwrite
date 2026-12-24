//! How a source may be opened, and how much ffmpeg says about it.

use crate::{Error, Result, process, source};

/// How much ffmpeg says about its work.
///
/// Errors only by default, because the interesting output of an encode is the
/// file it wrote. Whatever else is printed reaches [`Listener::log`](crate::Listener::log).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Level {
    /// Nothing at all.
    Quiet,
    /// Only what went wrong.
    #[default]
    Error,
    /// Also what might be wrong.
    Warning,
    /// Also what is being done.
    Info,
    /// Also the details of how.
    Verbose,
    /// Everything there is to say.
    Debug,
}

impl Level {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Quiet => "quiet",
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Info => "info",
            Self::Verbose => "verbose",
            Self::Debug => "debug",
        }
    }
}

/// How sources may be opened: which protocols and containers ffmpeg may read
/// them with, and what a URL is requested with.
///
/// A media file can name other files and URLs. The two whitelists keep a source
/// someone else supplied from making ffmpeg open them.
#[derive(Clone, Default)]
pub struct Access {
    protocols: Vec<String>,
    formats: Vec<String>,
    options: Vec<(String, String)>,
    headers: Vec<(String, String)>,
}

impl std::fmt::Debug for Access {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Headers may carry a credential, so only their names are shown.
        f.debug_struct("Access")
            .field("protocols", &self.protocols)
            .field("formats", &self.formats)
            .field("options", &self.options)
            .field("headers", &self.headers.iter().map(|(name, _)| name).collect::<Vec<_>>())
            .finish()
    }
}

impl Access {
    /// Any protocol and any container ffmpeg supports.
    pub fn new() -> Self {
        Self::default()
    }

    /// Protocols a source may be opened with, nested opens included (`file`, or
    /// `https,tls,tcp` for a URL). None at all allows any.
    pub fn protocols<S: Into<String>>(mut self, protocols: impl IntoIterator<Item = S>) -> Result<Self> {
        self.protocols = names(protocols)?;
        Ok(self)
    }

    /// Containers a source may be read as (`mov`, `matroska`, ...). None at all
    /// allows any. Leaving out playlists such as `hls` and `concat` stops a source
    /// from opening others.
    pub fn formats<S: Into<String>>(mut self, formats: impl IntoIterator<Item = S>) -> Result<Self> {
        self.formats = names(formats)?;
        Ok(self)
    }

    /// A protocol option a URL is opened with, by ffmpeg's name for it
    /// (`request_size`, `multiple_requests`). A local file is opened without it:
    /// ffmpeg refuses a command that names an option the file has no use for.
    pub fn option(mut self, name: impl Into<String>, value: impl ToString) -> Result<Self> {
        let (name, value) = (name.into(), value.to_string());
        if !is_name(&name) {
            return Err(Error::input(format!("Invalid input option name: {name}")));
        }
        let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'/' | b'-');
        if value.is_empty() || !value.bytes().all(plain) {
            return Err(Error::input(format!("Invalid value for input option \"{name}\"")));
        }
        self.options.push((name, value));
        Ok(self)
    }

    /// A header a URL is requested with, for a source that wants a credential the
    /// URL cannot carry. Its value is kept out of every error.
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Result<Self> {
        let (name, value) = (name.into(), value.into());
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err(Error::input(format!("Invalid header name: {name}")));
        }
        // Joined into one argument a line each, so a value that carried a line
        // break would add a header of its own.
        if value.is_empty() || value.bytes().any(|b| b.is_ascii_control()) {
            return Err(Error::input(format!("Invalid value for header \"{name}\"")));
        }
        self.headers.push((name, value));
        Ok(self)
    }

    /// The arguments that decide how `path` is opened, placed before it. The
    /// whitelists restrict any source; options and headers belong to a URL alone.
    pub(crate) fn arguments(&self, path: &str) -> Vec<String> {
        let mut arguments = Vec::new();
        for (flag, names) in [("-protocol_whitelist", &self.protocols), ("-format_whitelist", &self.formats)] {
            if !names.is_empty() {
                arguments.extend([flag.to_owned(), names.join(",")]);
            }
        }
        if !source::remote(path) {
            return arguments;
        }
        for (name, value) in &self.options {
            arguments.extend([format!("-{name}"), value.clone()]);
        }
        if !self.headers.is_empty() {
            let lines = self.headers.iter().map(|(name, value)| format!("{name}: {value}\r\n")).collect();
            arguments.extend([process::HEADERS.to_owned(), lines]);
        }
        arguments
    }
}

fn is_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn names<S: Into<String>>(names: impl IntoIterator<Item = S>) -> Result<Vec<String>> {
    let mut list: Vec<String> = Vec::new();
    for name in names {
        let name = name.into();
        // Joined with commas into one argument, so a name must not carry one.
        if !is_name(&name) {
            return Err(Error::input(format!("Invalid protocol or format name: {name}")));
        }
        if !list.contains(&name) {
            list.push(name);
        }
    }
    Ok(list)
}
