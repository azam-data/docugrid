//! Optional 256-bit random keyfile.
//!
//! On-disk layout (48 bytes, `.dgdkey`):
//!
//! | Offset | Len | Field |
//! |---|---|---|
//! | 0 | 8 | magic `DGKF\0\x01\0\0` |
//! | 8 | 32 | random key material |
//! | 40 | 8 | first 8 bytes of SHA-512(magic ‖ key) |
//!
//! Only files of exactly this shape are accepted, so a user cannot pick an
//! arbitrary photo or document as a "keyfile" by mistake, and a damaged
//! keyfile is reported as such instead of as a wrong passphrase.

use sha2::{Digest, Sha512};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

use crate::{CryptoError, SecretBytes};

const MAGIC: &[u8; 8] = b"DGKF\x00\x01\x00\x00";
/// Exact size of a keyfile on disk.
pub const KEYFILE_LEN: usize = 48;

/// A 256-bit keyfile secret.
#[derive(Debug)]
pub struct Keyfile {
    key: SecretBytes<32>,
}

fn checksum(key: &[u8; 32]) -> [u8; 8] {
    let mut h = Sha512::new();
    h.update(MAGIC);
    h.update(key);
    let digest = h.finalize();
    let mut out = [0u8; 8];
    out.copy_from_slice(&digest[..8]);
    out
}

impl Keyfile {
    /// Generates a new random keyfile.
    ///
    /// # Errors
    /// [`CryptoError::Random`] if the OS RNG fails.
    pub fn generate() -> Result<Self, CryptoError> {
        Ok(Self {
            key: SecretBytes::random()?,
        })
    }

    /// Parses keyfile bytes.
    ///
    /// # Errors
    /// [`CryptoError::BadKeyfile`] unless `bytes` is a well-formed keyfile.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, CryptoError> {
        if bytes.len() != KEYFILE_LEN || &bytes[..8] != MAGIC {
            return Err(CryptoError::BadKeyfile);
        }
        let mut raw = Zeroizing::new([0u8; 32]);
        raw.copy_from_slice(&bytes[8..40]);
        let expected = checksum(&raw);
        if !bool::from(expected.ct_eq(&bytes[40..48])) {
            return Err(CryptoError::BadKeyfile);
        }
        Ok(Self {
            key: SecretBytes::from_mut(&mut raw),
        })
    }

    /// Serialises the keyfile for writing to disk.
    #[must_use]
    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        let mut out = Zeroizing::new(Vec::with_capacity(KEYFILE_LEN));
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(self.key.expose());
        out.extend_from_slice(&checksum(self.key.expose()));
        out
    }

    pub(crate) fn secret(&self) -> &SecretBytes<32> {
        &self.key
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn round_trip() {
        let k = Keyfile::generate().unwrap();
        let bytes = k.to_bytes();
        assert_eq!(bytes.len(), KEYFILE_LEN);
        let back = Keyfile::from_bytes(&bytes).unwrap();
        assert_eq!(back.key, k.key);
    }

    #[test]
    fn rejects_wrong_size_magic_and_corruption() {
        let k = Keyfile::generate().unwrap();
        let good = k.to_bytes().to_vec();
        assert_eq!(
            Keyfile::from_bytes(&good[..47]).unwrap_err(),
            CryptoError::BadKeyfile
        );
        let mut longer = good.clone();
        longer.push(0);
        assert!(Keyfile::from_bytes(&longer).is_err());
        for i in 0..KEYFILE_LEN {
            let mut bad = good.clone();
            bad[i] ^= 0x01;
            assert_eq!(
                Keyfile::from_bytes(&bad).unwrap_err(),
                CryptoError::BadKeyfile,
                "flip at {i}"
            );
        }
        // An arbitrary 48-byte file (e.g. a random blob) is not a keyfile.
        assert!(Keyfile::from_bytes(&[0u8; KEYFILE_LEN]).is_err());
    }
}
