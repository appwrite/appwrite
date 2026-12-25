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

/// Containers that hold their media themselves. Playlists such as `hls`, `dash` and
/// `concat` name other files and URLs, so they are not among them.
const FORMATS: [&str; 25] = [
    "aac",
    "ac3",
    "aiff",
    "amr",
    "asf",
    "avi",
    "caf",
    "dv",
    "eac3",
    "flac",
    "flv",
    "h264",
    "hevc",
    "m4v",
    "matroska",
    "mov",
    "mp3",
    "mpeg",
    "mpegts",
    "mpegvideo",
    "mxf",
    "ogg",
    "w64",
    "wav",
    "wv",
];

/// The protocols a source may be opened with.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Protocols {
    /// What a source of its kind needs: a file its own, a URL those of the web.
    Needed,
    Any,
    Only(Vec<String>),
}

/// How sources may be opened: which protocols and containers ffmpeg may read
/// them with, and what a URL is requested with.
///
/// A media file can name other files and URLs. Unless told otherwise, ffmpeg reads
/// only containers that hold their media themselves, over the protocols their source
/// needs, so a source someone else supplied cannot make it open them.
#[derive(Clone)]
pub struct Access {
    protocols: Protocols,
    /// None at all allows any.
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

impl Default for Access {
    fn default() -> Self {
        Self::new()
    }
}

impl Access {
    /// Ordinary containers, over `file` for a local source and the web's protocols
    /// for a URL.
    pub fn new() -> Self {
        Self {
            protocols: Protocols::Needed,
            formats: FORMATS.map(str::to_owned).into(),
            options: Vec::new(),
            headers: Vec::new(),
        }
    }

    /// Any protocol and any container ffmpeg supports, playlists included. Only for
    /// sources you trust: a playlist can make ffmpeg read any file this process can,
    /// or request any URL it can reach, with the headers given here.
    pub fn unrestricted() -> Self {
        Self { protocols: Protocols::Any, formats: Vec::new(), ..Self::new() }
    }

    /// The only protocols a source may be opened with, nested opens included
    /// (`file`, or `https,tls,tcp` for a URL). At least one is needed.
    pub fn protocols<S: Into<String>>(mut self, protocols: impl IntoIterator<Item = S>) -> Result<Self> {
        self.protocols = Protocols::Only(names(protocols)?);
        Ok(self)
    }

    /// The only containers a source may be read as (`mov`, `matroska`, ...). At least
    /// one is needed. Allowing a playlist such as `hls` or `concat` lets a source open
    /// others.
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
        self.options.retain(|(known, _)| *known != name);
        self.options.push((name, value));
        Ok(self)
    }

    /// A header a URL is requested with, for a source that wants a credential the
    /// URL cannot carry. Its value is kept out of every error.
    ///
    /// ffmpeg sends it to every host the request is redirected to, and it can be read
    /// in the arguments of the running process, as the URL itself can.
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
        self.headers.retain(|(known, _)| !known.eq_ignore_ascii_case(&name));
        self.headers.push((name, value));
        Ok(self)
    }

    /// The arguments that decide how `path` is opened, placed before it. The
    /// whitelists restrict any source; options and headers belong to a URL alone.
    pub(crate) fn arguments(&self, path: &str) -> Vec<String> {
        let mut arguments = Vec::new();
        let protocols = match &self.protocols {
            Protocols::Any => None,
            Protocols::Only(names) => Some(names.join(",")),
            // httpproxy is what an environment that sends the web through a proxy uses.
            Protocols::Needed if source::remote(path) => Some("http,https,tls,tcp,httpproxy".to_owned()),
            Protocols::Needed => Some("file".to_owned()),
        };
        if let Some(protocols) = protocols {
            arguments.extend(["-protocol_whitelist".to_owned(), protocols]);
        }
        if !self.formats.is_empty() {
            arguments.extend(["-format_whitelist".to_owned(), self.formats.join(",")]);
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
    // Nothing at all would read as no limit.
    if list.is_empty() {
        return Err(Error::input("At least one protocol or format is needed"));
    }
    Ok(list)
}
