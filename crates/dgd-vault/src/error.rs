//! Errors returned by the vault.

use dgd_crypto::CryptoError;
use docugrid_ast::AstError;

/// Anything that can go wrong opening or saving a `.dgd` container.
#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    /// The file does not start with a DocuGrid magic header. Nothing past
    /// the first eight bytes was parsed.
    #[error("not a DocuGrid document")]
    BadMagic,
    /// The container is a different kind from the one expected (for example
    /// an auto-recovery draft offered as a document).
    #[error("expected {expected}, found {found}")]
    WrongKind {
        expected: &'static str,
        found: &'static str,
    },
    /// Encryption layer error (wrong passphrase, tampering, ...).
    #[error(transparent)]
    Crypto(#[from] CryptoError),
    /// `document.json` is not a valid Canonical AST.
    #[error("document.json: {0}")]
    Ast(#[from] AstError),
    /// The list of documents, or one of the documents on it, is not valid.
    #[error("{name}: {error}")]
    Listed { name: String, error: AstError },
    /// A later DocuGrid wrote the file, in a layout this one doesn't know.
    #[error("a newer version of DocuGrid made this file; update DocuGrid to open it")]
    Newer,
    /// The ZIP structure is malformed or uses a feature DocuGrid refuses
    /// (ZIP64, comments, prepended data, overlapping entries, ...).
    #[error("malformed package: {0}")]
    Malformed(String),
    /// An entry name or type that could escape the package or is not on the
    /// allow-list (path traversal, absolute paths, symlinks, ...).
    #[error("unsafe or unknown entry {name}: {reason}")]
    UnsafeEntry { name: String, reason: &'static str },
    /// A size, count or compression-ratio limit was exceeded.
    #[error("limit exceeded: {0}")]
    Limit(&'static str),
    /// A required part is missing.
    #[error("missing {0}")]
    Missing(&'static str),
    /// `manifest.json` is invalid or disagrees with the container.
    #[error("manifest.json: {0}")]
    Manifest(String),
    /// A part's content does not match its name or declared type.
    #[error("{name}: {reason}")]
    BadPart { name: String, reason: &'static str },
    /// File-system error while saving or listing drafts.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl VaultError {
    pub(crate) fn unsafe_entry(raw: &[u8], reason: &'static str) -> Self {
        // Show the name escaped and bounded: it is attacker-controlled.
        let shown: String = String::from_utf8_lossy(raw)
            .chars()
            .take(80)
            .flat_map(char::escape_debug)
            .collect();
        Self::UnsafeEntry {
            name: shown,
            reason,
        }
    }

    pub(crate) fn malformed(msg: impl Into<String>) -> Self {
        Self::Malformed(msg.into())
    }
}
