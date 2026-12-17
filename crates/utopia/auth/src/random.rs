//! Operating-system randomness for the PHP extension, including after a fork.
//! Rust services use the thread-local generator in the hash module.

/// The operating system could not provide random bytes.
///
/// PHP: `Random\RandomException`, "Could not gather sufficient random data".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RandomError;

impl RandomError {
    /// PHP's message for it.
    pub const MESSAGE: &'static str = "Could not gather sufficient random data";
}

impl std::fmt::Display for RandomError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(Self::MESSAGE)
    }
}

impl std::error::Error for RandomError {}

/// PHP `random_bytes($length)`: bytes from the operating system's CSPRNG, or
/// [`RandomError`] where PHP throws, so a caller across FFI can raise it instead of
/// unwinding.
pub fn random_bytes(length: usize) -> Result<Vec<u8>, RandomError> {
    let mut bytes = vec![0u8; length];
    getrandom::fill(&mut bytes).map_err(|_| RandomError)?;
    Ok(bytes)
}

/// `php_password_make_salt($length)`, the salt `password_hash()` draws: `$length * 3 / 4 + 1`
/// random bytes in base64, `+` as `.`, cut to `$length` characters (22 for bcrypt, 16 for
/// Argon2, which hashes these characters as its salt).
pub fn password_salt(length: usize) -> Result<Vec<u8>, RandomError> {
    let encoded = php_std::encoding::base64_encode(&random_bytes(length * 3 / 4 + 1)?);
    Ok(encoded.bytes().take(length).map(|b| if b == b'+' { b'.' } else { b }).collect())
}

/// The two length-based proof formats in the Auth package.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProofFormat {
    Code,
    Token,
}

impl ProofFormat {
    /// The length used when the constructor is called without arguments.
    pub const fn default_length(self) -> i64 {
        match self {
            Self::Code => 6,
            Self::Token => 256,
        }
    }

    /// The constructor and setter reject the same lengths.
    pub fn check(self, length: i64) -> Result<i64, &'static str> {
        if length > 0 {
            return Ok(length);
        }
        Err(match self {
            Self::Code => "Code length must be greater than 0",
            Self::Token => "Token length must be greater than 0",
        })
    }

    /// Generate a PHP proof from OS randomness. A token takes the high nibble
    /// of the last byte for odd lengths, just as substr(bin2hex(...)) does.
    pub fn generate(self, length: usize) -> Result<Vec<u8>, RandomError> {
        match self {
            Self::Token => {
                let mut token = php_std::encoding::bin2hex(&random_bytes(length.div_ceil(2))?).into_bytes();
                token.truncate(length);
                Ok(token)
            }
            Self::Code => {
                let mut digits = Vec::with_capacity(length);
                let mut buf = [0; 128];
                while digits.len() < length {
                    let count = (length - digits.len()).min(buf.len());
                    let chunk = &mut buf[..count];
                    getrandom::fill(chunk).map_err(|_| RandomError)?;
                    // Each digit has 25 representatives in 0..250.
                    digits.extend(chunk.iter().copied().filter(|&b| b < 250).map(|b| b'0' + b % 10));
                }
                Ok(digits)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn password_salts_are_php_salts() {
        for length in [16, 22] {
            let salt = super::password_salt(length).unwrap();
            assert_eq!(salt.len(), length);
            assert!(salt.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'.' || *b == b'/'));
        }
    }
}
