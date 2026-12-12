use thiserror::Error;

/// Every failure the crypto layer can report.
///
/// Authentication failures deliberately do not say *why* they failed (wrong
/// passphrase, wrong keyfile or tampering look the same), so an attacker
/// learns nothing from the error.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CryptoError {
    /// The file does not start with a DocuGrid encrypted magic header.
    #[error("not a DocuGrid encrypted container")]
    BadMagic,
    /// The header is malformed or uses an unsupported version or algorithm.
    #[error("unsupported or malformed encrypted header: {0}")]
    BadHeader(&'static str),
    /// Argon2 parameters in the header are outside the accepted policy.
    #[error("key-derivation parameters outside the accepted range")]
    KdfParamsRejected,
    /// The passphrase, keyfile or file contents are wrong or were modified.
    #[error("wrong passphrase or keyfile, or the file has been modified")]
    Authentication,
    /// The document needs a keyfile and none was supplied.
    #[error("this document needs its keyfile")]
    KeyfileRequired,
    /// A keyfile was supplied for a document that does not use one.
    #[error("this document does not use a keyfile")]
    KeyfileNotUsed,
    /// The bytes are not a valid DocuGrid keyfile.
    #[error("not a valid DocuGrid keyfile")]
    BadKeyfile,
    /// The ciphertext is shorter than a header plus one chunk, or has a chunk
    /// that is too short to hold its authentication tags.
    #[error("encrypted data is truncated")]
    Truncated,
    /// The decrypted size would exceed the configured limit.
    #[error("encrypted document is larger than the allowed limit")]
    TooLarge,
    /// The passphrase is empty, too long or not valid text.
    #[error("passphrase is empty or longer than allowed")]
    BadPassphrase,
    /// The passphrase is weaker than the minimum strength.
    #[error("passphrase is too weak ({bits} bits; at least {required} required)")]
    WeakPassphrase { bits: u32, required: u32 },
    /// The operating system's random number generator failed.
    #[error("system random number generator unavailable")]
    Random,
    /// Argon2 or memory allocation failed.
    #[error("key derivation failed")]
    Kdf,
}
