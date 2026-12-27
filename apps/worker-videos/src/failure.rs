//! Why a job failed, and what of it the owner of the video is told.

use utopia_video::Failure as Run;

/// A failure that is the owner's to fix, by its type in `app/config/errors.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    VideoNotValid,
    CaptionNotValid,
    FileNotFound,
    BucketNotFound,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VideoNotValid => "video_not_valid",
            Self::CaptionNotValid => "video_caption_not_valid",
            Self::FileNotFound => "storage_file_not_found",
            Self::BucketNotFound => "storage_bucket_not_found",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::VideoNotValid => "The requested file is not a valid video or audio file.",
            Self::CaptionNotValid => "The requested file is not a valid caption file.",
            Self::FileNotFound => "The requested file could not be found.",
            Self::BucketNotFound => "Storage bucket with the requested ID could not be found.",
        }
    }
}

/// Why a stage of a job did not finish.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The source or caption is at fault. Trying again cannot help.
    #[error("{message}")]
    Rejected {
        kind: Kind,
        message: String,
        /// The ffprobe run that rejected it.
        run: Option<Run>,
    },
    /// The rendition left the state this run put it in, so its work is no longer wanted.
    #[error("Encode halted: rendition left started")]
    Halted,
    #[error(transparent)]
    Video(utopia_video::Error),
    #[error(transparent)]
    Database(#[from] utopia_database::Error),
    #[error(transparent)]
    Storage(#[from] utopia_storage::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// What a listener stopped ffmpeg with is one of these already.
impl From<utopia_video::Error> for Error {
    fn from(error: utopia_video::Error) -> Self {
        match error {
            utopia_video::Error::Interrupted(interrupt) => match interrupt.downcast::<Self>() {
                Ok(own) => *own,
                Err(other) => Self::Other(other.to_string()),
            },
            other => Self::Video(other),
        }
    }
}

impl Error {
    pub fn rejected(kind: Kind) -> Self {
        Self::Rejected { kind, message: kind.description().to_owned(), run: None }
    }

    pub fn other(message: impl Into<String>) -> Self {
        Self::Other(message.into())
    }

    /// The ffmpeg or ffprobe run behind the failure.
    pub fn run(&self) -> Option<&Run> {
        match self {
            Self::Video(utopia_video::Error::Runtime(run)) => Some(run),
            Self::Rejected { run, .. } => run.as_ref(),
            _ => None,
        }
    }

    /// The type of a failure that is the owner's.
    pub fn kind(&self) -> Option<Kind> {
        match self {
            Self::Rejected { kind, .. } => Some(*kind),
            _ => None,
        }
    }

    /// What the owner is told. Only a failure that is theirs is shown as it is: everything else is
    /// internal, with the detail left on the span.
    pub fn reason(&self, stage: &str) -> String {
        match self {
            Self::Rejected { message, .. } => without_paths(message),
            _ => format!(
                "An internal error occurred during the {stage} stage. Please try again, and contact support if the \
                 problem persists."
            ),
        }
    }
}

/// The last line of a run's stderr, without paths: the one that says why a file was rejected ("moov
/// atom not found", "Invalid data found when processing input").
pub fn verdict(run: &Run) -> String {
    run.output
        .replace('\r', "\n")
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty() && *line != "Conversion failed!")
        .map(without_paths)
        .unwrap_or_default()
}

/// `text` without absolute paths and URLs: a presigned source URL is a credential.
fn without_paths(text: &str) -> String {
    let words: Vec<&str> = text
        .split([' ', '\r', '\n', '\t'])
        .filter(|word| {
            let bare = word.trim_start_matches(['"', '\'', '(', '[', ':', ',']);
            !word.is_empty() && !bare.starts_with('/') && !bare.contains("://")
        })
        .collect();
    words.join(" ").chars().take(2048).collect()
}

/// `text` with the query string cut off every URL in it, so a presigned source never reaches a span
/// with its signature. A URL runs to the next space or line break.
pub fn without_signatures(text: &str) -> String {
    let unsigned = |word: &str| match word.split_once('?') {
        Some((url, _)) if url.contains("://") => url.to_owned(),
        _ => word.to_owned(),
    };
    text.split('\n')
        .map(|line| line.split(' ').map(unsigned).collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_failure_of_the_owner_is_shown_as_it_is() {
        let own = Error::Rejected {
            kind: Kind::VideoNotValid,
            message: "Not a video (ffprobe: \"/storage/x.mp4: moov atom not found\" https://s3/x?sig=1)".into(),
            run: None,
        };
        assert_eq!(own.reason("probe"), "Not a video (ffprobe: moov atom not found\"");

        let internal = Error::other("connection refused by 10.0.0.1").reason("upload");
        assert_eq!(
            internal,
            "An internal error occurred during the upload stage. Please try again, and contact support if the problem \
             persists."
        );
    }

    #[test]
    fn a_verdict_is_the_last_line_that_says_something() {
        let mut run = Run::new(utopia_video::Cause::Exit(1), "failed");
        assert_eq!(verdict(&run), "");
        run.output =
            "[mov] stream 0\n/tmp/a.mp4: Invalid data found when processing input\r\nConversion failed!\n\n".into();
        assert_eq!(verdict(&run), "Invalid data found when processing input");
    }

    #[test]
    fn a_signature_is_cut_off_every_url() {
        assert_eq!(
            without_signatures("ffmpeg -i https://s3/a.mp4?X-Amz-Signature=abc' -y what?\nOpening http://b/c?d e"),
            "ffmpeg -i https://s3/a.mp4 -y what?\nOpening http://b/c e"
        );
    }

    #[test]
    fn what_a_listener_stops_ffmpeg_with_comes_back_as_itself() {
        let interrupted = utopia_video::Error::Interrupted(Box::new(Error::Halted));
        assert!(matches!(Error::from(interrupted), Error::Halted));
    }

    #[test]
    fn every_kind_is_an_error_the_api_knows() {
        let errors = concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/config/errors.json");
        let errors: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(errors).unwrap()).unwrap();
        for kind in [Kind::VideoNotValid, Kind::CaptionNotValid, Kind::FileNotFound, Kind::BucketNotFound] {
            assert_eq!(errors[kind.as_str()]["description"], kind.description());
        }
    }
}
