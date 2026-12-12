//! A growable byte buffer that never leaves stale copies behind.
//!
//! `Vec<u8>` reallocates by copying into a new block and freeing the old one
//! without wiping it, so a document that grows while being written would
//! leave fragments of its plaintext in freed heap memory. `SecureBuf` grows
//! by hand: it copies into a fresh, larger buffer and wipes the old one, and
//! it wipes everything on drop.

use std::io::{self, Read, Seek, SeekFrom, Write};

use zeroize::Zeroizing;

/// Zeroizing, seekable in-memory buffer (used as the ZIP writer's target and
/// to collect decompressed entries).
#[derive(Default)]
pub struct SecureBuf {
    buf: Zeroizing<Vec<u8>>,
    pos: usize,
}

impl std::fmt::Debug for SecureBuf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecureBuf")
            .field("len", &self.buf.len())
            .finish_non_exhaustive()
    }
}

impl SecureBuf {
    /// An empty buffer with room for `capacity` bytes.
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            buf: Zeroizing::new(Vec::with_capacity(capacity)),
            pos: 0,
        }
    }

    /// Bytes written so far.
    #[must_use]
    pub fn len(&self) -> usize {
        self.buf.len()
    }

    /// Whether nothing has been written.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// The contents.
    #[must_use]
    pub fn as_slice(&self) -> &[u8] {
        &self.buf
    }

    /// Takes the contents out (still zeroized on drop).
    #[must_use]
    pub fn into_inner(self) -> Zeroizing<Vec<u8>> {
        self.buf
    }

    fn ensure_capacity(&mut self, needed: usize) -> io::Result<()> {
        if needed <= self.buf.capacity() {
            return Ok(());
        }
        let new_cap = needed.max(self.buf.capacity().saturating_mul(2)).max(4096);
        let mut grown: Zeroizing<Vec<u8>> = Zeroizing::new(Vec::new());
        grown
            .try_reserve_exact(new_cap)
            .map_err(|_| io::Error::new(io::ErrorKind::OutOfMemory, "out of memory"))?;
        grown.extend_from_slice(&self.buf);
        // Swap; the old buffer (whole capacity) is wiped as it drops here.
        self.buf = grown;
        Ok(())
    }
}

impl Write for SecureBuf {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let end = self
            .pos
            .checked_add(data.len())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "buffer overflow"))?;
        self.ensure_capacity(end)?;
        if self.pos > self.buf.len() {
            self.buf.resize(self.pos, 0);
        }
        let overlap = (self.buf.len() - self.pos).min(data.len());
        self.buf[self.pos..self.pos + overlap].copy_from_slice(&data[..overlap]);
        self.buf.extend_from_slice(&data[overlap..]);
        self.pos = end;
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Seek for SecureBuf {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let len = self.buf.len() as i128;
        let target = match to {
            SeekFrom::Start(n) => i128::from(n),
            SeekFrom::End(d) => len + i128::from(d),
            SeekFrom::Current(d) => self.pos as i128 + i128::from(d),
        };
        if target < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "seek before start",
            ));
        }
        self.pos = usize::try_from(target)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "seek too far"))?;
        Ok(self.pos as u64)
    }
}

impl Read for SecureBuf {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let available = self.buf.get(self.pos..).unwrap_or_default();
        let n = available.len().min(out.len());
        out[..n].copy_from_slice(&available[..n]);
        self.pos += n;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn behaves_like_a_cursor() {
        let mut b = SecureBuf::with_capacity(2);
        b.write_all(b"hello world").unwrap();
        b.seek(SeekFrom::Start(6)).unwrap();
        b.write_all(b"W").unwrap();
        b.seek(SeekFrom::End(2)).unwrap();
        b.write_all(b"!").unwrap();
        assert_eq!(b.as_slice(), b"hello World\0\0!");
        b.seek(SeekFrom::Start(0)).unwrap();
        let mut s = String::new();
        b.read_to_string(&mut s).unwrap();
        assert_eq!(s.len(), 14);
        assert!(b.seek(SeekFrom::Current(-100)).is_err());
    }

    #[test]
    fn growth_keeps_content() {
        let mut b = SecureBuf::default();
        for i in 0..100_000u32 {
            b.write_all(&i.to_le_bytes()).unwrap();
        }
        assert_eq!(b.len(), 400_000);
        assert_eq!(&b.as_slice()[399_996..], &99_999u32.to_le_bytes());
    }
}
