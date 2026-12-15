//! The key behind a file's "saved here" mark over its saved SQL views
//! (part 4b-6b-2).
//!
//! A file whose mark checks out with this key was saved by this Windows
//! account with every view approved, so its views run without the Trust
//! Banner. The key is 32 random bytes kept in the app's local data folder,
//! sealed with DPAPI for the current user (no admin rights needed), so
//! another account, another PC, or a copy of the folder cannot read it or
//! forge a mark. It never goes into a document or to the frontend.
//!
//! Any failure leaves the app without a key: files then carry no mark, and
//! every saved view from a file waits in the Trust Banner. That is the safe
//! side, so nothing here is shown as an error.

use std::path::Path;

/// The sealed key's file name inside the app's local data folder.
#[cfg_attr(not(windows), allow(dead_code))]
const KEY_FILE: &str = "view-mark.key";

/// Loads this account's key from `dir`, making one the first time.
#[cfg(windows)]
pub fn load(dir: &Path) -> Option<[u8; 32]> {
    let path = dir.join(KEY_FILE);
    if let Ok(sealed) = read_small(&path)
        && let Some(key) = dpapi::unseal(&sealed)
    {
        return Some(key);
    }
    // First run, or the sealed file is damaged or from another account:
    // make a new key. Files marked with the old one show their views in
    // the Trust Banner again, which is safe.
    let mut key = [0_u8; 32];
    getrandom::fill(&mut key).ok()?;
    let sealed = dpapi::seal(&key)?;
    std::fs::create_dir_all(dir).ok()?;
    let tmp = dir.join(format!("{KEY_FILE}.new"));
    std::fs::write(&tmp, &sealed).ok()?;
    std::fs::rename(&tmp, &path).ok()?;
    Some(key)
}

/// No DPAPI outside Windows: no key, so no file is marked.
#[cfg(not(windows))]
pub fn load(_dir: &Path) -> Option<[u8; 32]> {
    None
}

#[cfg(windows)]
fn read_small(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut out = Vec::new();
    std::fs::File::open(path)?
        .take(4096)
        .read_to_end(&mut out)?;
    Ok(out)
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod dpapi {
    use std::ptr;

    use windows_sys::Win32::Foundation::{HLOCAL, LocalFree};
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };

    /// Extra entropy, so this key's blob is useless to any other program
    /// that calls DPAPI as the same user without knowing it.
    const ENTROPY: &[u8] = b"DocuGrid saved-here view mark key v1";

    fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(bytes.len()).unwrap_or(0),
            // DPAPI only reads input blobs.
            pbData: bytes.as_ptr().cast_mut(),
        }
    }

    /// Copies DPAPI's output and frees it.
    fn take(out: &CRYPT_INTEGER_BLOB) -> Vec<u8> {
        if out.pbData.is_null() {
            return Vec::new();
        }
        let len = usize::try_from(out.cbData).unwrap_or(0);
        // SAFETY: on success DPAPI returns `cbData` readable bytes at
        // `pbData`, allocated with LocalAlloc; they are copied, wiped and
        // freed exactly once here.
        unsafe {
            let v = std::slice::from_raw_parts(out.pbData, len).to_vec();
            ptr::write_bytes(out.pbData, 0, len);
            let mem: HLOCAL = out.pbData.cast();
            LocalFree(mem);
            v
        }
    }

    pub fn seal(key: &[u8; 32]) -> Option<Vec<u8>> {
        let input = blob(key);
        let entropy = blob(ENTROPY);
        let mut out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };
        // SAFETY: every pointer is valid for the call; the description and
        // prompt are optional and null; DPAPI writes only to `out`.
        let ok = unsafe {
            CryptProtectData(
                &input,
                ptr::null(),
                &entropy,
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        let sealed = take(&out);
        (ok != 0 && !sealed.is_empty()).then_some(sealed)
    }

    pub fn unseal(sealed: &[u8]) -> Option<[u8; 32]> {
        let input = blob(sealed);
        let entropy = blob(ENTROPY);
        let mut out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };
        // SAFETY: as in `seal`; the description out-pointer is null.
        let ok = unsafe {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                &entropy,
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        let mut plain = take(&out);
        let key = <[u8; 32]>::try_from(plain.as_slice()).ok();
        plain.fill(0);
        if ok == 0 { None } else { key }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    #[cfg(windows)]
    #[test]
    fn the_key_is_made_once_then_read_back() {
        let dir = std::env::temp_dir().join(format!("dgd-viewkey-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = super::load(&dir).expect("a key");
        let b = super::load(&dir).expect("the same key");
        assert_eq!(a, b);
        let sealed = std::fs::read(dir.join(super::KEY_FILE)).unwrap_or_default();
        assert!(!sealed.windows(32).any(|w| w == a), "the key is sealed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(not(windows))]
    #[test]
    fn there_is_no_key_off_windows() {
        assert_eq!(super::load(std::path::Path::new(".")), None);
    }
}
