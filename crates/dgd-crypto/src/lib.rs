//! DocuGrid Mode A encryption (blueprint v2.2 §4.3).
//!
//! * **Key derivation**: Argon2id (`m = 256 MiB, t = 4, p = 4`, random 256-bit
//!   salt) turns the passphrase into a 256-bit master key. HKDF-SHA-512 then
//!   mixes in the optional 256-bit keyfile and a fresh per-save nonce and
//!   derives independent subkeys `K_enc_1`, `K_enc_2`, `K_hdr` and `K_tmp`.
//! * **Payload**: the plaintext (the `.dgd` ZIP) is cut into 64 KiB chunks.
//!   Each chunk is sealed with AES-256-GCM-SIV (`K_enc_1`) and the result again
//!   with XChaCha20-Poly1305 (`K_enc_2`). Every chunk's associated data binds
//!   `format_version || SHA-512(header) || chunk_index || is_final`, so
//!   truncation, reordering, splicing and appending are all detected.
//! * **Header**: authenticated with HMAC-SHA-512 under `K_hdr`, so a wrong
//!   passphrase, wrong keyfile or edited header fails before any payload is
//!   touched.
//! * **RAM hygiene**: every key lives in a [`SecretBytes`] page that is locked
//!   in RAM (`VirtualLock` on Windows, `mlock` elsewhere), excluded from core
//!   dumps where the OS allows it, and zeroised on drop. [`CrashDumpGuard`]
//!   switches off Windows Error Reporting heap capture while an encrypted
//!   document is open.
//!
//! The format is described byte by byte in `docs/phase-1.md`.

mod crashguard;
mod error;
mod kdf;
mod keyfile;
mod passphrase;
mod secret;
mod stream;

pub use crashguard::{CrashDumpGuard, CrashDumpProtection};
pub use error::CryptoError;
pub use kdf::{KdfParams, KdfPolicy, MasterKey, Subkeys};
pub use keyfile::{KEYFILE_LEN, Keyfile};
pub use passphrase::{
    GENERATED_WORDS, MAX_PASSPHRASE_BYTES, MIN_ENTROPY_BITS, Passphrase, Strength,
    generate_passphrase,
};
pub use secret::{SecretBytes, memory_lock_supported};
pub use stream::{
    CHUNK_OVERHEAD, CHUNK_SIZE, ContainerMagic, EncryptedHeader, FORMAT_VERSION, HEADER_LEN,
    OpenLimits, SealedKind, open, open_with_master, seal,
};

/// Fills `buf` from the operating system's CSPRNG.
///
/// # Errors
/// Returns [`CryptoError::Random`] if the OS RNG is unavailable.
pub fn random_bytes(buf: &mut [u8]) -> Result<(), CryptoError> {
    getrandom::fill(buf).map_err(|_| CryptoError::Random)
}
