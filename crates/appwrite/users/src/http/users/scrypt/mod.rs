pub mod create;
pub mod modified;

use appwrite_core::{Error, ErrorType};

/// Setter failures PHP catches as `InvalidArgumentException` are invalid
/// arguments; anything else stays a 500.
pub(super) fn argument(e: utopia_auth::Error) -> Error {
    match e {
        utopia_auth::Error::InvalidArgument(m) => Error::with_message(ErrorType::GeneralArgumentInvalid, m),
        other => Error::internal(other.to_string()),
    }
}
