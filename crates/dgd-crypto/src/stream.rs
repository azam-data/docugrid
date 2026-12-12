//! The encrypted container: header + chunked AES-256-GCM-SIV / XChaCha20-Poly1305 cascade.
//!
//! ```text
//! offset  len  field
//!      0    8  magic  "DGPQ\0\x01\0\0" (document) | "DGRC\0\x01\0\0" (recovery draft)
//!      8    2  format_version (u16 LE) = 1
//!     10    2  flags (u16 LE): bit 0 = keyfile required; other bits must be 0
//!     12    1  kdf_id   = 1 (Argon2id v1.3)
//!     13    1  suite_id = 1 (AES-256-GCM-SIV inner, XChaCha20-Poly1305 outer)
//!     14    2  reserved = 0
//!     16    4  Argon2 m_cost KiB (u32 LE)
//!     20    4  Argon2 t_cost (u32 LE)
//!     24    4  Argon2 p_cost (u32 LE)
//!     28    4  chunk_size (u32 LE) = 65536
//!     32   32  Argon2 salt
//!     64   32  file_nonce (fresh on every save)
//!     96   64  HMAC-SHA-512(K_hdr, bytes 0..96)
//!    160    …  chunks: XChaCha20-Poly1305(K_enc_2, AES-256-GCM-SIV(K_enc_1, plaintext))
//!               = plaintext length + 32 bytes. Every chunk but the last carries exactly
//!               65536 plaintext bytes; the last carries 0..=65536 and is always present.
//! ```
//!
//! Associated data for chunk `i`:
//! `format_version (u16 BE) || SHA-512(header bytes 0..160) || i (u64 BE) || is_final (u8)`.
//!
//! Nonces are derived from the chunk index. That is safe because the keys are
//! unique per save: they come from HKDF over a fresh random 256-bit
//! `file_nonce`, so no (key, nonce) pair is ever reused. AES-GCM-SIV is
//! additionally nonce-misuse resistant.

use aes_gcm_siv::Aes256GcmSiv;
use chacha20poly1305::XChaCha20Poly1305;
use chacha20poly1305::aead::{AeadInOut, KeyInit};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha512};
use zeroize::{Zeroize, Zeroizing};

use crate::{CryptoError, KdfParams, KdfPolicy, Keyfile, MasterKey, Passphrase, Subkeys};

/// Current container format version.
pub const FORMAT_VERSION: u16 = 1;
/// Plaintext bytes per chunk (64 KiB).
pub const CHUNK_SIZE: usize = 64 * 1024;
/// Ciphertext overhead per chunk: two 16-byte tags.
pub const CHUNK_OVERHEAD: usize = 32;
/// Header length in bytes.
pub const HEADER_LEN: usize = 160;

const AUTH_LEN: usize = 96;
const FLAG_KEYFILE: u16 = 0x0001;
const KDF_ARGON2ID_13: u8 = 1;
const SUITE_GCMSIV_XCHACHA: u8 = 1;

/// The two 8-byte magic headers produced by this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContainerMagic;

impl ContainerMagic {
    /// Encrypted document (`.dgd`, Mode A).
    pub const DOCUMENT: [u8; 8] = *b"DGPQ\x00\x01\x00\x00";
    /// Encrypted auto-recovery draft.
    pub const RECOVERY: [u8; 8] = *b"DGRC\x00\x01\x00\x00";
}

/// What a sealed blob is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SealedKind {
    /// A saved `.dgd` document (keys `K_enc_1`, `K_enc_2`, `K_hdr`).
    Document,
    /// An auto-recovery draft (keys derived from `K_tmp`).
    Recovery,
}

impl SealedKind {
    fn magic(self) -> [u8; 8] {
        match self {
            Self::Document => ContainerMagic::DOCUMENT,
            Self::Recovery => ContainerMagic::RECOVERY,
        }
    }
}

/// Limits applied when opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenLimits {
    /// Accepted Argon2 parameters.
    pub kdf: KdfPolicy,
    /// Largest plaintext that will be decrypted (bytes).
    pub max_plaintext: usize,
}

impl Default for OpenLimits {
    fn default() -> Self {
        Self {
            kdf: KdfPolicy::default(),
            max_plaintext: 1024 * 1024 * 1024,
        }
    }
}

/// Parsed (not yet authenticated) header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptedHeader {
    pub kind: SealedKind,
    pub version: u16,
    pub keyfile_required: bool,
    pub params: KdfParams,
    pub salt: [u8; 32],
    pub file_nonce: [u8; 32],
    raw: [u8; HEADER_LEN],
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

impl EncryptedHeader {
    /// Parses and structurally validates a header. Nothing in it is trusted
    /// until [`open`] verifies its HMAC.
    ///
    /// # Errors
    /// [`CryptoError::BadMagic`], [`CryptoError::BadHeader`] or
    /// [`CryptoError::Truncated`].
    pub fn parse(bytes: &[u8]) -> Result<Self, CryptoError> {
        if bytes.len() < 8 {
            return Err(CryptoError::BadMagic);
        }
        let kind = match <[u8; 8]>::try_from(&bytes[..8]) {
            Ok(ContainerMagic::DOCUMENT) => SealedKind::Document,
            Ok(ContainerMagic::RECOVERY) => SealedKind::Recovery,
            _ => return Err(CryptoError::BadMagic),
        };
        if bytes.len() < HEADER_LEN {
            return Err(CryptoError::Truncated);
        }
        let h = &bytes[..HEADER_LEN];
        let version = u16::from_le_bytes([h[8], h[9]]);
        if version != FORMAT_VERSION {
            return Err(CryptoError::BadHeader("unsupported format version"));
        }
        let flags = u16::from_le_bytes([h[10], h[11]]);
        if flags & !FLAG_KEYFILE != 0 {
            return Err(CryptoError::BadHeader("unknown flags"));
        }
        if h[12] != KDF_ARGON2ID_13 || h[13] != SUITE_GCMSIV_XCHACHA {
            return Err(CryptoError::BadHeader("unsupported algorithm"));
        }
        if h[14] != 0 || h[15] != 0 {
            return Err(CryptoError::BadHeader("reserved bytes set"));
        }
        if usize::try_from(u32_at(h, 28)).ok() != Some(CHUNK_SIZE) {
            return Err(CryptoError::BadHeader("unsupported chunk size"));
        }
        let mut raw = [0u8; HEADER_LEN];
        raw.copy_from_slice(h);
        let mut salt = [0u8; 32];
        salt.copy_from_slice(&h[32..64]);
        let mut file_nonce = [0u8; 32];
        file_nonce.copy_from_slice(&h[64..96]);
        Ok(Self {
            kind,
            version,
            keyfile_required: flags & FLAG_KEYFILE != 0,
            params: KdfParams {
                m_cost_kib: u32_at(h, 16),
                t_cost: u32_at(h, 20),
                p_cost: u32_at(h, 24),
            },
            salt,
            file_nonce,
            raw,
        })
    }
}

type HmacSha512 = Hmac<Sha512>;

fn new_mac(key: &[u8; 32]) -> HmacSha512 {
    match <HmacSha512 as hmac::KeyInit>::new_from_slice(key) {
        Ok(m) => m,
        Err(_) => unreachable!("HMAC accepts any key length"),
    }
}

/// Chunk keys for one sealed blob.
struct ChunkCipher {
    inner: Aes256GcmSiv,
    outer: XChaCha20Poly1305,
    hdr: crate::SecretBytes<32>,
}

impl ChunkCipher {
    fn new(kind: SealedKind, master: &MasterKey, file_nonce: &[u8; 32]) -> Self {
        let doc = master.subkeys(file_nonce);
        let keys = match kind {
            SealedKind::Document => doc,
            // Recovery drafts: every key comes from K_tmp, so the document
            // keys never touch draft files.
            SealedKind::Recovery => Subkeys::expand(doc.tmp.expose(), file_nonce),
        };
        let Ok(inner) = Aes256GcmSiv::new_from_slice(keys.enc_1.expose()) else {
            unreachable!("32-byte key")
        };
        let Ok(outer) = XChaCha20Poly1305::new_from_slice(keys.enc_2.expose()) else {
            unreachable!("32-byte key")
        };
        Self {
            inner,
            outer,
            hdr: keys.hdr,
        }
    }
}

fn nonces(index: u64) -> (aes_gcm_siv::Nonce, chacha20poly1305::XNonce) {
    let mut n12 = [0u8; 12];
    n12[4..].copy_from_slice(&index.to_be_bytes());
    let mut n24 = [0u8; 24];
    n24[16..].copy_from_slice(&index.to_be_bytes());
    (n12.into(), n24.into())
}

fn chunk_aad(header_hash: &[u8; 64], index: u64, is_final: bool) -> [u8; 75] {
    let mut aad = [0u8; 75];
    aad[..2].copy_from_slice(&FORMAT_VERSION.to_be_bytes());
    aad[2..66].copy_from_slice(header_hash);
    aad[66..74].copy_from_slice(&index.to_be_bytes());
    aad[74] = u8::from(is_final);
    aad
}

fn header_hash(raw: &[u8; HEADER_LEN]) -> [u8; 64] {
    let mut out = [0u8; 64];
    out.copy_from_slice(&Sha512::digest(raw));
    out
}

/// Encrypts `plaintext` under `master` with a fresh per-save nonce.
///
/// # Errors
/// [`CryptoError::Random`] if no nonce can be drawn, or
/// [`CryptoError::TooLarge`] for sizes that overflow.
pub fn seal(
    kind: SealedKind,
    master: &MasterKey,
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let mut file_nonce = [0u8; 32];
    crate::random_bytes(&mut file_nonce)?;
    let cipher = ChunkCipher::new(kind, master, &file_nonce);

    let mut raw = [0u8; HEADER_LEN];
    raw[..8].copy_from_slice(&kind.magic());
    raw[8..10].copy_from_slice(&FORMAT_VERSION.to_le_bytes());
    let flags = if master.uses_keyfile() {
        FLAG_KEYFILE
    } else {
        0
    };
    raw[10..12].copy_from_slice(&flags.to_le_bytes());
    raw[12] = KDF_ARGON2ID_13;
    raw[13] = SUITE_GCMSIV_XCHACHA;
    let p = master.params();
    raw[16..20].copy_from_slice(&p.m_cost_kib.to_le_bytes());
    raw[20..24].copy_from_slice(&p.t_cost.to_le_bytes());
    raw[24..28].copy_from_slice(&p.p_cost.to_le_bytes());
    let chunk_size = u32::try_from(CHUNK_SIZE).map_err(|_| CryptoError::TooLarge)?;
    raw[28..32].copy_from_slice(&chunk_size.to_le_bytes());
    raw[32..64].copy_from_slice(master.salt());
    raw[64..96].copy_from_slice(&file_nonce);
    let mut mac = new_mac(cipher.hdr.expose());
    mac.update(&raw[..AUTH_LEN]);
    raw[AUTH_LEN..].copy_from_slice(&mac.finalize().into_bytes());
    let hh = header_hash(&raw);

    let n_chunks = plaintext.len() / CHUNK_SIZE + 1;
    let total = n_chunks
        .checked_mul(CHUNK_OVERHEAD)
        .and_then(|o| o.checked_add(plaintext.len()))
        .and_then(|o| o.checked_add(HEADER_LEN))
        .ok_or(CryptoError::TooLarge)?;
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&raw);

    // One reusable working buffer: plaintext copies live only here and are
    // wiped as soon as they are encrypted.
    let mut work: Zeroizing<Vec<u8>> =
        Zeroizing::new(Vec::with_capacity(CHUNK_SIZE + CHUNK_OVERHEAD));
    for i in 0..n_chunks {
        let start = i * CHUNK_SIZE;
        let end = (start + CHUNK_SIZE).min(plaintext.len());
        let is_final = i + 1 == n_chunks;
        let index = u64::try_from(i).map_err(|_| CryptoError::TooLarge)?;
        let aad = chunk_aad(&hh, index, is_final);
        let (n12, n24) = nonces(index);
        work.clear();
        work.extend_from_slice(&plaintext[start..end]);
        cipher
            .inner
            .encrypt_in_place(&n12, &aad, &mut *work)
            .map_err(|_| CryptoError::TooLarge)?;
        cipher
            .outer
            .encrypt_in_place(&n24, &aad, &mut *work)
            .map_err(|_| CryptoError::TooLarge)?;
        out.extend_from_slice(&work);
    }
    work.zeroize();
    debug_assert_eq!(out.len(), total);
    Ok(out)
}

/// Opens a sealed blob with a passphrase (and keyfile if the header says so).
/// Runs Argon2id once and returns the master key so the caller can re-save
/// without asking again.
///
/// # Errors
/// Any [`CryptoError`]. A wrong passphrase, wrong keyfile or modified file
/// all give [`CryptoError::Authentication`].
pub fn open(
    bytes: &[u8],
    passphrase: &Passphrase,
    keyfile: Option<&Keyfile>,
    limits: &OpenLimits,
) -> Result<(SealedKind, MasterKey, Zeroizing<Vec<u8>>), CryptoError> {
    let header = EncryptedHeader::parse(bytes)?;
    if !limits.kdf.accepts(&header.params) {
        return Err(CryptoError::KdfParamsRejected);
    }
    match (header.keyfile_required, keyfile) {
        (true, None) => return Err(CryptoError::KeyfileRequired),
        (false, Some(_)) => return Err(CryptoError::KeyfileNotUsed),
        _ => {}
    }
    // Cheap size checks before the expensive KDF.
    plaintext_len(bytes.len(), limits)?;
    let master = MasterKey::derive(passphrase, keyfile, header.salt, header.params)?;
    let (kind, plain) = open_with_master(bytes, &master, limits)?;
    Ok((kind, master, plain))
}

fn plaintext_len(total: usize, limits: &OpenLimits) -> Result<(usize, usize), CryptoError> {
    let body = total
        .checked_sub(HEADER_LEN)
        .ok_or(CryptoError::Truncated)?;
    if body < CHUNK_OVERHEAD {
        return Err(CryptoError::Truncated);
    }
    let full = CHUNK_SIZE + CHUNK_OVERHEAD;
    let n_chunks = body.div_ceil(full);
    let last = body - (n_chunks - 1) * full;
    if last < CHUNK_OVERHEAD {
        return Err(CryptoError::Truncated);
    }
    let plain = body - n_chunks * CHUNK_OVERHEAD;
    if plain > limits.max_plaintext {
        return Err(CryptoError::TooLarge);
    }
    Ok((n_chunks, plain))
}

/// Opens a sealed blob with an already-derived master key (no Argon2).
///
/// # Errors
/// As [`open`]. A blob sealed under a different salt, parameters or keyfile
/// setting fails with [`CryptoError::Authentication`].
pub fn open_with_master(
    bytes: &[u8],
    master: &MasterKey,
    limits: &OpenLimits,
) -> Result<(SealedKind, Zeroizing<Vec<u8>>), CryptoError> {
    let header = EncryptedHeader::parse(bytes)?;
    if header.salt != *master.salt()
        || header.params != master.params()
        || header.keyfile_required != master.uses_keyfile()
    {
        return Err(CryptoError::Authentication);
    }
    let (n_chunks, plain_len) = plaintext_len(bytes.len(), limits)?;
    let cipher = ChunkCipher::new(header.kind, master, &header.file_nonce);

    let mut mac = new_mac(cipher.hdr.expose());
    mac.update(&header.raw[..AUTH_LEN]);
    mac.verify_slice(&header.raw[AUTH_LEN..])
        .map_err(|_| CryptoError::Authentication)?;
    let hh = header_hash(&header.raw);

    // Reserve the exact size so the plaintext buffer never reallocates (a
    // reallocation would leave an un-wiped copy behind in freed memory).
    let mut out: Zeroizing<Vec<u8>> = Zeroizing::new(Vec::with_capacity(plain_len));
    let mut work: Zeroizing<Vec<u8>> =
        Zeroizing::new(Vec::with_capacity(CHUNK_SIZE + CHUNK_OVERHEAD));
    let body = &bytes[HEADER_LEN..];
    let full = CHUNK_SIZE + CHUNK_OVERHEAD;
    for i in 0..n_chunks {
        let start = i * full;
        let end = (start + full).min(body.len());
        let is_final = i + 1 == n_chunks;
        let index = u64::try_from(i).map_err(|_| CryptoError::TooLarge)?;
        let aad = chunk_aad(&hh, index, is_final);
        let (n12, n24) = nonces(index);
        work.clear();
        work.extend_from_slice(&body[start..end]);
        let result = cipher
            .outer
            .decrypt_in_place(&n24, &aad, &mut *work)
            .and_then(|()| cipher.inner.decrypt_in_place(&n12, &aad, &mut *work));
        if result.is_err() {
            // Wipe whatever was already decrypted: a failed open releases nothing.
            out.zeroize();
            return Err(CryptoError::Authentication);
        }
        out.extend_from_slice(&work);
    }
    work.zeroize();
    debug_assert_eq!(out.len(), plain_len);
    Ok((header.kind, out))
}
