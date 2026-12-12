//! Locked, zeroised secret memory.
//!
//! This is one of the two modules in the workspace allowed to use `unsafe`
//! (the other is `crashguard`). Each [`SecretBytes`] owns a whole,
//! page-aligned memory page so that locking or unlocking it never affects a
//! page another secret shares (Windows `VirtualLock` is not reference
//! counted: one `VirtualUnlock` releases the whole page).
#![allow(unsafe_code)]

use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::fmt;
use std::ptr::NonNull;
use std::sync::OnceLock;

use zeroize::Zeroize;

/// A fixed-size secret held in its own locked memory page.
///
/// * Allocated page-aligned and zeroed; the page is locked in RAM so it is
///   never written to the page file / swap (best effort: see [`Self::is_locked`]).
/// * On Linux the page is also marked `MADV_DONTDUMP` (excluded from core dumps).
/// * Zeroised with volatile writes, unlocked and freed on drop.
/// * Never `Clone`, never printed: `Debug` shows only the length.
pub struct SecretBytes<const N: usize> {
    ptr: NonNull<u8>,
    layout: Layout,
    locked: bool,
}

// SAFETY: `SecretBytes` exclusively owns its allocation (no aliasing, no
// interior mutability through `&self`), exactly like `Box<[u8; N]>`.
unsafe impl<const N: usize> Send for SecretBytes<N> {}
// SAFETY: shared references only allow reads of the owned bytes.
unsafe impl<const N: usize> Sync for SecretBytes<N> {}

fn page_size() -> usize {
    static PAGE: OnceLock<usize> = OnceLock::new();
    *PAGE.get_or_init(|| {
        let size = sys::page_size();
        if size.is_power_of_two() && size >= 4096 {
            size
        } else {
            4096
        }
    })
}

impl<const N: usize> SecretBytes<N> {
    /// Allocates a zeroed, locked secret.
    ///
    /// # Panics
    /// Panics only if `N` is larger than one memory page or the allocator is
    /// out of memory (the same condition under which `Box::new` aborts).
    #[must_use]
    pub fn zeroed() -> Self {
        let page = page_size();
        assert!(N > 0 && N <= page, "secret must fit in one page");
        let layout = match Layout::from_size_align(page, page) {
            Ok(layout) => layout,
            Err(_) => unreachable!("page size is a non-zero power of two"),
        };
        // SAFETY: `layout` has non-zero size.
        let raw = unsafe { alloc_zeroed(layout) };
        let Some(ptr) = NonNull::new(raw) else {
            std::alloc::handle_alloc_error(layout)
        };
        // SAFETY: `ptr` points to `layout.size()` bytes we own.
        let locked = unsafe { sys::lock(ptr.as_ptr(), layout.size()) };
        Self {
            ptr,
            layout,
            locked,
        }
    }

    /// Builds a secret by copying `bytes` and wiping the source.
    #[must_use]
    pub fn from_mut(bytes: &mut [u8; N]) -> Self {
        let mut secret = Self::zeroed();
        secret.expose_mut().copy_from_slice(bytes);
        bytes.zeroize();
        secret
    }

    /// Fills a new secret from the OS CSPRNG.
    ///
    /// # Errors
    /// Fails if the OS RNG is unavailable.
    pub fn random() -> Result<Self, crate::CryptoError> {
        let mut secret = Self::zeroed();
        crate::random_bytes(secret.expose_mut())?;
        Ok(secret)
    }

    /// Read access to the secret bytes. Keep the borrow short.
    #[must_use]
    pub fn expose(&self) -> &[u8; N] {
        // SAFETY: the allocation is at least N bytes, aligned, initialised
        // (zeroed at allocation) and exclusively owned by `self`.
        unsafe { &*(self.ptr.as_ptr().cast::<[u8; N]>()) }
    }

    /// Write access to the secret bytes.
    pub fn expose_mut(&mut self) -> &mut [u8; N] {
        // SAFETY: as in `expose`, and `&mut self` guarantees uniqueness.
        unsafe { &mut *(self.ptr.as_ptr().cast::<[u8; N]>()) }
    }

    /// Whether the OS confirmed that the page is locked in RAM.
    #[must_use]
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// Copies the secret into a new locked page.
    #[must_use]
    pub fn duplicate(&self) -> Self {
        let mut copy = Self::zeroed();
        copy.expose_mut().copy_from_slice(self.expose());
        copy
    }
}

impl<const N: usize> Drop for SecretBytes<N> {
    fn drop(&mut self) {
        // SAFETY: we own `layout.size()` initialised bytes at `ptr`.
        let all = unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.layout.size()) };
        all.zeroize();
        if self.locked {
            // SAFETY: same region that was locked in `zeroed`.
            unsafe { sys::unlock(self.ptr.as_ptr(), self.layout.size()) };
        }
        // SAFETY: allocated in `zeroed` with exactly this layout.
        unsafe { dealloc(self.ptr.as_ptr(), self.layout) };
    }
}

impl<const N: usize> fmt::Debug for SecretBytes<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SecretBytes<{N}>(redacted, locked: {})", self.locked)
    }
}

impl<const N: usize> PartialEq for SecretBytes<N> {
    /// Constant-time comparison.
    fn eq(&self, other: &Self) -> bool {
        use subtle::ConstantTimeEq;
        self.expose().ct_eq(other.expose()).into()
    }
}
impl<const N: usize> Eq for SecretBytes<N> {}

/// Tries to lock and unlock one page, reporting whether the OS allows it.
/// Used by the self-check tool on the Windows gate.
#[must_use]
pub fn memory_lock_supported() -> bool {
    SecretBytes::<32>::zeroed().is_locked()
}

#[cfg(windows)]
mod sys {
    use windows_sys::Win32::System::Memory::{VirtualLock, VirtualUnlock};
    use windows_sys::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};

    pub(super) fn page_size() -> usize {
        // SAFETY: GetSystemInfo fills the provided struct and cannot fail.
        let info = unsafe {
            let mut info: SYSTEM_INFO = std::mem::zeroed();
            GetSystemInfo(&mut info);
            info
        };
        usize::try_from(info.dwPageSize).unwrap_or(4096)
    }

    /// # Safety
    /// `ptr..ptr+len` must be memory owned by the caller.
    pub(super) unsafe fn lock(ptr: *mut u8, len: usize) -> bool {
        // SAFETY: caller guarantees the region is valid.
        unsafe { VirtualLock(ptr.cast(), len) != 0 }
    }

    /// # Safety
    /// Region previously locked by `lock`.
    pub(super) unsafe fn unlock(ptr: *mut u8, len: usize) {
        // SAFETY: caller guarantees the region is valid and locked.
        unsafe {
            VirtualUnlock(ptr.cast(), len);
        }
    }
}

#[cfg(unix)]
mod sys {
    pub(super) fn page_size() -> usize {
        // SAFETY: sysconf has no preconditions.
        let size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        usize::try_from(size).unwrap_or(4096)
    }

    /// # Safety
    /// `ptr..ptr+len` must be page-aligned memory owned by the caller.
    pub(super) unsafe fn lock(ptr: *mut u8, len: usize) -> bool {
        #[cfg(any(target_os = "linux", target_os = "android"))]
        // SAFETY: valid owned, page-aligned region; advice only affects dumps.
        unsafe {
            libc::madvise(ptr.cast(), len, libc::MADV_DONTDUMP);
        }
        // SAFETY: valid owned region.
        unsafe { libc::mlock(ptr.cast(), len) == 0 }
    }

    /// # Safety
    /// Region previously locked by `lock`.
    pub(super) unsafe fn unlock(ptr: *mut u8, len: usize) {
        // SAFETY: valid owned region.
        unsafe {
            libc::munlock(ptr.cast(), len);
        }
    }
}

#[cfg(not(any(windows, unix)))]
mod sys {
    pub(super) fn page_size() -> usize {
        4096
    }
    pub(super) unsafe fn lock(_ptr: *mut u8, _len: usize) -> bool {
        false
    }
    pub(super) unsafe fn unlock(_ptr: *mut u8, _len: usize) {}
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn zeroed_then_written_and_compared() {
        let mut a = SecretBytes::<32>::zeroed();
        assert_eq!(a.expose(), &[0u8; 32]);
        a.expose_mut()[0] = 7;
        let b = a.duplicate();
        assert_eq!(a, b);
        let c = SecretBytes::<32>::zeroed();
        assert_ne!(a, c);
    }

    #[test]
    fn from_mut_wipes_source() {
        let mut src = [9u8; 32];
        let s = SecretBytes::from_mut(&mut src);
        assert_eq!(src, [0u8; 32]);
        assert_eq!(s.expose(), &[9u8; 32]);
    }

    #[test]
    fn debug_is_redacted() {
        let mut src = [0x41u8; 32];
        let s = SecretBytes::from_mut(&mut src);
        let shown = format!("{s:?}");
        assert!(shown.contains("redacted"));
        assert!(!shown.contains("41") && !shown.contains("65"));
    }

    #[test]
    fn each_secret_has_its_own_page() {
        let a = SecretBytes::<32>::zeroed();
        let b = SecretBytes::<32>::zeroed();
        let pa = a.ptr.as_ptr() as usize / page_size();
        let pb = b.ptr.as_ptr() as usize / page_size();
        assert_ne!(pa, pb);
        assert_eq!(a.ptr.as_ptr() as usize % page_size(), 0);
    }
}
