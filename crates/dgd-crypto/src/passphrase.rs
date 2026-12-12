//! Passphrases: normalisation, strength check (zxcvbn) and generator.

use std::fmt;

use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

use crate::CryptoError;

/// Minimum estimated strength (blueprint: "minimum ~80 bits").
pub const MIN_ENTROPY_BITS: u32 = 80;
/// Longest accepted passphrase, in UTF-8 bytes after normalisation.
pub const MAX_PASSPHRASE_BYTES: usize = 1024;
/// Words in a generated passphrase (8 × 11 bits = 88 bits).
pub const GENERATED_WORDS: usize = 8;

const WORDLIST: &str = include_str!("../data/bip39-english.txt");

/// A passphrase, Unicode NFC-normalised (so the same Bangla or Arabic text
/// typed through different input methods derives the same key) and wiped
/// from memory on drop.
pub struct Passphrase(Zeroizing<String>);

impl Passphrase {
    /// Normalises and wraps a passphrase. Does **not** check strength; use
    /// [`Passphrase::strength`] / [`Passphrase::new_strong`] when setting one.
    ///
    /// # Errors
    /// [`CryptoError::BadPassphrase`] if empty (after trimming nothing: spaces
    /// count) or longer than [`MAX_PASSPHRASE_BYTES`].
    pub fn new(text: &str) -> Result<Self, CryptoError> {
        let normalised: Zeroizing<String> = Zeroizing::new(text.nfc().collect());
        if normalised.is_empty() || normalised.len() > MAX_PASSPHRASE_BYTES {
            return Err(CryptoError::BadPassphrase);
        }
        Ok(Self(normalised))
    }

    /// Like [`Passphrase::new`] but also enforces [`MIN_ENTROPY_BITS`].
    /// `user_inputs` are words zxcvbn should treat as guessable (document
    /// title, author name, user name).
    ///
    /// # Errors
    /// [`CryptoError::BadPassphrase`] or [`CryptoError::WeakPassphrase`].
    pub fn new_strong(text: &str, user_inputs: &[&str]) -> Result<Self, CryptoError> {
        let p = Self::new(text)?;
        let s = p.strength(user_inputs);
        if s.acceptable {
            Ok(p)
        } else {
            Err(CryptoError::WeakPassphrase {
                bits: s.bits,
                required: MIN_ENTROPY_BITS,
            })
        }
    }

    /// Estimated strength (zxcvbn guesses, expressed in bits).
    #[must_use]
    pub fn strength(&self, user_inputs: &[&str]) -> Strength {
        let estimate = zxcvbn::zxcvbn(&self.0, user_inputs);
        let bits_f = estimate.guesses_log10() * std::f64::consts::LOG2_10;
        // Saturating float-to-int: never negative, capped well above any use.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let bits = bits_f.clamp(0.0, 1000.0).floor() as u32;
        let feedback = estimate
            .feedback()
            .map(|f| {
                let mut lines: Vec<String> = Vec::new();
                if let Some(w) = f.warning() {
                    lines.push(w.to_string());
                }
                lines.extend(f.suggestions().iter().map(ToString::to_string));
                lines
            })
            .unwrap_or_default();
        Strength {
            bits,
            acceptable: bits >= MIN_ENTROPY_BITS,
            feedback,
        }
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }

    /// The passphrase text, for showing a generated passphrase to the user
    /// once. Never log it.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Passphrase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Passphrase(redacted)")
    }
}

/// Result of a strength check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Strength {
    /// Estimated bits (log2 of zxcvbn's guess count).
    pub bits: u32,
    /// `bits >= MIN_ENTROPY_BITS`.
    pub acceptable: bool,
    /// zxcvbn's warning and suggestions, for the UI.
    pub feedback: Vec<String>,
}

fn words() -> impl Iterator<Item = &'static str> {
    WORDLIST.lines().filter(|l| !l.is_empty())
}

/// Generates an 8-word passphrase from the BIP-39 English list
/// (88 bits of true entropy, words separated by `-`).
///
/// # Errors
/// [`CryptoError::Random`] if the OS RNG fails.
pub fn generate_passphrase() -> Result<Passphrase, CryptoError> {
    let list: Vec<&str> = words().collect();
    debug_assert_eq!(list.len(), 2048);
    let mut raw = Zeroizing::new([0u8; GENERATED_WORDS * 2]);
    crate::random_bytes(raw.as_mut())?;
    let mut out = Zeroizing::new(String::with_capacity(GENERATED_WORDS * 9));
    for (i, pair) in raw.chunks_exact(2).enumerate() {
        // 2048 = 2^11: masking 11 bits of a uniform u16 is exactly uniform.
        let idx = usize::from(u16::from_le_bytes([pair[0], pair[1]]) & 0x07FF);
        if i > 0 {
            out.push('-');
        }
        out.push_str(list[idx]);
    }
    Passphrase::new(&out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn wordlist_is_the_published_bip39_english_list() {
        let digest = Sha256::digest(WORDLIST.as_bytes());
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "2f5eed53a4727b4bf8880d8f3f199efc90e58503646d9ff8eff3a2ed3b24dbda"
        );
        let list: Vec<&str> = words().collect();
        assert_eq!(list.len(), 2048);
        let mut sorted = list.clone();
        sorted.dedup();
        assert_eq!(sorted.len(), 2048);
    }

    #[test]
    fn generated_passphrases_are_strong_and_distinct() {
        let a = generate_passphrase().unwrap();
        let b = generate_passphrase().unwrap();
        assert_ne!(a.expose(), b.expose());
        assert_eq!(a.expose().split('-').count(), GENERATED_WORDS);
        let s = a.strength(&[]);
        assert!(s.acceptable, "generated passphrase rated {} bits", s.bits);
    }

    #[test]
    fn weak_passphrases_are_rejected() {
        for weak in [
            "password",
            "Password123!",
            "dhaka2026",
            "qwertyuiop",
            "aaaaaaaaaaaaaaaa",
        ] {
            let err = Passphrase::new_strong(weak, &[]).unwrap_err();
            assert!(matches!(err, CryptoError::WeakPassphrase { .. }), "{weak}");
        }
    }

    #[test]
    fn user_inputs_lower_the_score() {
        let p = Passphrase::new("QuarterlyTreasuryReport2026").unwrap();
        let alone = p.strength(&[]).bits;
        let with = p.strength(&["quarterly", "treasury", "report"]).bits;
        assert!(with < alone);
    }

    #[test]
    fn empty_and_oversized_rejected() {
        assert_eq!(Passphrase::new("").unwrap_err(), CryptoError::BadPassphrase);
        let long = "a".repeat(MAX_PASSPHRASE_BYTES + 1);
        assert_eq!(
            Passphrase::new(&long).unwrap_err(),
            CryptoError::BadPassphrase
        );
    }

    #[test]
    fn nfc_normalisation_unifies_input_methods() {
        // "é" precomposed vs. e + combining acute.
        let a = Passphrase::new("caf\u{e9}").unwrap();
        let b = Passphrase::new("cafe\u{301}").unwrap();
        assert_eq!(a.as_bytes(), b.as_bytes());
        // Bangla RRA: precomposed U+09DC vs. DDA + NUKTA. U+09DC is a
        // composition exclusion, so NFC yields the decomposed pair for both.
        let c = Passphrase::new("\u{09DC}").unwrap();
        let d = Passphrase::new("\u{09A1}\u{09BC}").unwrap();
        assert_eq!(c.as_bytes(), d.as_bytes());
    }

    #[test]
    fn debug_is_redacted() {
        let p = Passphrase::new("hunter2-hunter2").unwrap();
        assert_eq!(format!("{p:?}"), "Passphrase(redacted)");
    }
}
