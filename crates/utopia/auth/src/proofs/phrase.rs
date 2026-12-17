//! Two-word passphrases that are easy to read out and type.

use super::{Proof, proof_hash};
use crate::hash::random_int;
use crate::hashes::Argon2;
use crate::phrase_words::{ADJECTIVES, NOUNS};
use crate::{Error, Hash};

/// A two-word passphrase, "Adjective noun", such as `Brave kangaroo`.
///
/// PHP: `Utopia\Auth\Proofs\Phrase`.
///
/// ```
/// use utopia_auth::proofs::{Phrase, Proof};
///
/// let phrase = Phrase::new().generate()?;
/// // The adjective, then the noun (which can be two words, as `ice cream`).
/// let words: Vec<&[u8]> = phrase.splitn(2, |b| *b == b' ').collect();
/// assert_eq!(words.len(), 2);
/// assert!(words[0][0].is_ascii_uppercase());
/// # Ok::<(), utopia_auth::Error>(())
/// ```
///
/// ```php
/// use Utopia\Auth\Proofs\Phrase;
///
/// $phrase = (new Phrase())->generate();
/// echo count(explode(' ', $phrase, 2)), "\n"; // 2
/// ```
#[derive(Debug, Clone)]
pub struct Phrase {
    hash: Box<dyn Hash>,
}

impl Default for Phrase {
    /// The same as [`Phrase::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl Phrase {
    /// Passphrases hashed with Argon2.
    ///
    /// PHP: `new Phrase()`.
    pub fn new() -> Self {
        Self { hash: Box::new(Argon2::new()) }
    }

    /// A new passphrase: a random adjective, a space and a random noun.
    ///
    /// PHP: `generate()`.
    pub fn phrase(&self) -> String {
        let adjective = ADJECTIVES[random_int(ADJECTIVES.len() as u64 - 1) as usize];
        let noun = NOUNS[random_int(NOUNS.len() as u64 - 1) as usize];
        format!("{adjective} {noun}")
    }

    /// The adjectives and nouns passphrases are made of: every passphrase is
    /// one of these adjectives, a space and one of these nouns.
    pub fn words() -> (&'static [&'static str], &'static [&'static str]) {
        (&ADJECTIVES, &NOUNS)
    }
}

impl Proof for Phrase {
    proof_hash!();

    /// A new passphrase as bytes, the same as [`Phrase::phrase`].
    fn generate(&self) -> Result<Vec<u8>, Error> {
        Ok(self.phrase().into_bytes())
    }
}
