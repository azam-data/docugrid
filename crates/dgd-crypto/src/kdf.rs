//! Argon2id master key and HKDF-SHA-512 subkeys.

use argon2::{Algorithm, Argon2, Params, Version};
use hkdf::Hkdf;
use sha2::Sha512;
use zeroize::Zeroizing;

use crate::{CryptoError, Keyfile, Passphrase, SecretBytes};

/// Argon2id cost parameters, stored in every encrypted header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KdfParams {
    /// Memory in KiB.
    pub m_cost_kib: u32,
    /// Iterations.
    pub t_cost: u32,
    /// Lanes.
    pub p_cost: u32,
}

impl KdfParams {
    /// Blueprint values: `m = 256 MiB, t = 4, p = 4`.
    pub const BLUEPRINT: Self = Self {
        m_cost_kib: 256 * 1024,
        t_cost: 4,
        p_cost: 4,
    };
}

impl Default for KdfParams {
    fn default() -> Self {
        Self::BLUEPRINT
    }
}

/// Which Argon2 parameters a reader will accept from a file header.
///
/// The lower bounds stop a crafted file from silently using weak settings;
/// the upper bounds stop a hostile file from asking for gigabytes of RAM or
/// minutes of CPU before the passphrase is even checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KdfPolicy {
    pub min: KdfParams,
    pub max: KdfParams,
}

impl Default for KdfPolicy {
    fn default() -> Self {
        Self {
            min: KdfParams {
                m_cost_kib: 64 * 1024,
                t_cost: 3,
                p_cost: 1,
            },
            max: KdfParams {
                m_cost_kib: 1024 * 1024,
                t_cost: 16,
                p_cost: 16,
            },
        }
    }
}

impl KdfPolicy {
    /// Whether `params` are inside the accepted range.
    #[must_use]
    pub fn accepts(&self, params: &KdfParams) -> bool {
        (self.min.m_cost_kib..=self.max.m_cost_kib).contains(&params.m_cost_kib)
            && (self.min.t_cost..=self.max.t_cost).contains(&params.t_cost)
            && (self.min.p_cost..=self.max.p_cost).contains(&params.p_cost)
    }
}

/// The Argon2id output for one passphrase + salt, plus the keyfile (if any).
///
/// Held for as long as a document is open so that saving does not re-run
/// Argon2 (each save still gets fresh subkeys from a new per-save nonce).
#[derive(Debug)]
pub struct MasterKey {
    key: SecretBytes<32>,
    keyfile: Option<SecretBytes<32>>,
    salt: [u8; 32],
    params: KdfParams,
}

impl MasterKey {
    /// Creates a new master key for a document being protected for the first
    /// time (or re-protected after a passphrase change): random salt,
    /// blueprint Argon2id parameters.
    ///
    /// # Errors
    /// [`CryptoError::Random`] or [`CryptoError::Kdf`].
    pub fn create(
        passphrase: &Passphrase,
        keyfile: Option<&Keyfile>,
        params: KdfParams,
    ) -> Result<Self, CryptoError> {
        let mut salt = [0u8; 32];
        crate::random_bytes(&mut salt)?;
        Self::derive(passphrase, keyfile, salt, params)
    }

    /// Re-derives the master key for an existing salt and parameters.
    ///
    /// # Errors
    /// [`CryptoError::Kdf`] if Argon2 rejects the parameters or cannot
    /// allocate its memory.
    pub fn derive(
        passphrase: &Passphrase,
        keyfile: Option<&Keyfile>,
        salt: [u8; 32],
        params: KdfParams,
    ) -> Result<Self, CryptoError> {
        let argon_params = Params::new(params.m_cost_kib, params.t_cost, params.p_cost, Some(32))
            .map_err(|_| CryptoError::Kdf)?;
        let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
        let mut key = SecretBytes::<32>::zeroed();
        argon
            .hash_password_into(passphrase.as_bytes(), &salt, key.expose_mut())
            .map_err(|_| CryptoError::Kdf)?;
        Ok(Self {
            key,
            keyfile: keyfile.map(|k| k.secret().duplicate()),
            salt,
            params,
        })
    }

    /// The Argon2 salt (stored in the header).
    #[must_use]
    pub fn salt(&self) -> &[u8; 32] {
        &self.salt
    }

    /// The Argon2 parameters (stored in the header).
    #[must_use]
    pub fn params(&self) -> KdfParams {
        self.params
    }

    /// A second copy in its own locked page (for example one for the open
    /// document and one for the auto-recovery writer).
    #[must_use]
    pub fn duplicate(&self) -> Self {
        Self {
            key: self.key.duplicate(),
            keyfile: self.keyfile.as_ref().map(SecretBytes::duplicate),
            salt: self.salt,
            params: self.params,
        }
    }

    /// Whether a keyfile is mixed in.
    #[must_use]
    pub fn uses_keyfile(&self) -> bool {
        self.keyfile.is_some()
    }

    /// Whether every secret page of this key is locked in RAM.
    #[must_use]
    pub fn is_memory_locked(&self) -> bool {
        self.key.is_locked() && self.keyfile.as_ref().is_none_or(SecretBytes::is_locked)
    }

    /// Derives the four independent subkeys for one save (`file_nonce`).
    #[must_use]
    pub fn subkeys(&self, file_nonce: &[u8; 32]) -> Subkeys {
        let mut ikm = Zeroizing::new([0u8; 64]);
        ikm[..32].copy_from_slice(self.key.expose());
        let ikm_len = match &self.keyfile {
            Some(kf) => {
                ikm[32..].copy_from_slice(kf.expose());
                64
            }
            None => 32,
        };
        Subkeys::expand(&ikm[..ikm_len], file_nonce)
    }
}

/// The four 256-bit subkeys of blueprint §4.3.
#[derive(Debug)]
pub struct Subkeys {
    /// Inner AES-256-GCM-SIV key.
    pub enc_1: SecretBytes<32>,
    /// Outer XChaCha20-Poly1305 key.
    pub enc_2: SecretBytes<32>,
    /// Header authentication key (HMAC-SHA-512).
    pub hdr: SecretBytes<32>,
    /// Auto-recovery draft key.
    pub tmp: SecretBytes<32>,
}

const INFO_ENC_1: &[u8] = b"DocuGrid dgd v1 K_enc_1 AES-256-GCM-SIV";
const INFO_ENC_2: &[u8] = b"DocuGrid dgd v1 K_enc_2 XChaCha20-Poly1305";
const INFO_HDR: &[u8] = b"DocuGrid dgd v1 K_hdr HMAC-SHA-512";
const INFO_TMP: &[u8] = b"DocuGrid dgd v1 K_tmp recovery";

impl Subkeys {
    /// HKDF-SHA-512 expansion with domain-separated labels.
    #[must_use]
    pub fn expand(ikm: &[u8], salt: &[u8; 32]) -> Self {
        let hk = Hkdf::<Sha512>::new(Some(salt), ikm);
        let out = |info: &[u8]| {
            let mut key = SecretBytes::<32>::zeroed();
            // 32 bytes is far below HKDF-SHA-512's 255 * 64 byte limit.
            if hk.expand(info, key.expose_mut()).is_err() {
                unreachable!("HKDF output length is valid");
            }
            key
        };
        Self {
            enc_1: out(INFO_ENC_1),
            enc_2: out(INFO_ENC_2),
            hdr: out(INFO_HDR),
            tmp: out(INFO_TMP),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn fast() -> KdfParams {
        KdfParams {
            m_cost_kib: 8 * 1024,
            t_cost: 1,
            p_cost: 1,
        }
    }

    #[test]
    fn subkeys_are_independent_and_nonce_dependent() {
        let p = Passphrase::new("correct horse battery staple").unwrap();
        let mk = MasterKey::derive(&p, None, [1; 32], fast()).unwrap();
        let a = mk.subkeys(&[0; 32]);
        let b = mk.subkeys(&[1; 32]);
        assert_ne!(a.enc_1, a.enc_2);
        assert_ne!(a.enc_1, a.hdr);
        assert_ne!(a.hdr, a.tmp);
        assert_ne!(a.enc_1, b.enc_1);
        assert_eq!(a.enc_1, mk.subkeys(&[0; 32]).enc_1);
    }

    #[test]
    fn keyfile_changes_every_subkey() {
        let p = Passphrase::new("correct horse battery staple").unwrap();
        let kf = Keyfile::generate().unwrap();
        let a = MasterKey::derive(&p, None, [1; 32], fast()).unwrap();
        let b = MasterKey::derive(&p, Some(&kf), [1; 32], fast()).unwrap();
        let (sa, sb) = (a.subkeys(&[0; 32]), b.subkeys(&[0; 32]));
        assert_ne!(sa.enc_1, sb.enc_1);
        assert_ne!(sa.enc_2, sb.enc_2);
        assert_ne!(sa.hdr, sb.hdr);
        assert_ne!(sa.tmp, sb.tmp);
    }

    #[test]
    fn argon2id_known_answer() {
        // Reference value computed independently with libargon2 (Python
        // argon2-cffi `hash_secret_raw`, type ID, version 19).
        let p = Passphrase::new("password").unwrap();
        let mk = MasterKey::derive(
            &p,
            None,
            *b"somesaltsomesaltsomesaltsomesalt",
            KdfParams {
                m_cost_kib: 64,
                t_cost: 3,
                p_cost: 1,
            },
        )
        .unwrap();
        let hex: String = mk.key.expose().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, ARGON2ID_KAT);
    }

    const ARGON2ID_KAT: &str = "36dd1223887b05ce1683995344651bc4ef65eb829e49ffa3167d0c4abd6bc4f7";

    #[test]
    fn default_policy_accepts_blueprint_and_rejects_extremes() {
        let policy = KdfPolicy::default();
        assert!(policy.accepts(&KdfParams::BLUEPRINT));
        assert!(!policy.accepts(&fast()));
        assert!(!policy.accepts(&KdfParams {
            m_cost_kib: 4 * 1024 * 1024,
            ..KdfParams::BLUEPRINT
        }));
        assert!(!policy.accepts(&KdfParams {
            t_cost: 1000,
            ..KdfParams::BLUEPRINT
        }));
    }
}
