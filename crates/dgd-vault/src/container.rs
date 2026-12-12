//! Container kinds and magic headers (blueprint §7).
//!
//! The first eight bytes decide how a file is handled, and nothing else is
//! parsed until they match a known kind:
//!
//! | Magic              | Kind                                        |
//! |--------------------|---------------------------------------------|
//! | `DGRD 00 01 00 00` | unprotected document: magic + ZIP package   |
//! | `DGPQ 00 01 00 00` | protected document: Mode A encrypted stream |
//! | `DGRC 00 01 00 00` | encrypted auto-recovery draft               |

use dgd_crypto::ContainerMagic;

use crate::VaultError;

/// Magic for an unprotected document (followed directly by the ZIP).
pub const PLAIN_MAGIC: [u8; 8] = *b"DGRD\x00\x01\x00\x00";

/// What a file is, decided from its magic header alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerKind {
    /// `DGRD`: unprotected document (or an unprotected document's draft).
    Plain,
    /// `DGPQ`: passphrase-protected document.
    Encrypted,
    /// `DGRC`: encrypted auto-recovery draft.
    EncryptedRecovery,
}

impl ContainerKind {
    /// Identifies a file from its first eight bytes.
    ///
    /// # Errors
    /// [`VaultError::BadMagic`] for anything else, including bare ZIPs,
    /// Office files and older or newer DocuGrid format versions.
    pub fn detect(bytes: &[u8]) -> Result<Self, VaultError> {
        let magic: [u8; 8] = bytes
            .get(..8)
            .and_then(|m| m.try_into().ok())
            .ok_or(VaultError::BadMagic)?;
        match magic {
            PLAIN_MAGIC => Ok(Self::Plain),
            ContainerMagic::DOCUMENT => Ok(Self::Encrypted),
            ContainerMagic::RECOVERY => Ok(Self::EncryptedRecovery),
            _ => Err(VaultError::BadMagic),
        }
    }

    /// Human-readable name used in errors.
    #[must_use]
    pub fn describe(self) -> &'static str {
        match self {
            Self::Plain => "an unprotected document",
            Self::Encrypted => "a protected document",
            Self::EncryptedRecovery => "an auto-recovery draft",
        }
    }
}
