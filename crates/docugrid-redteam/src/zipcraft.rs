//! A tiny ZIP writer that does whatever it is told, so the corpus can build
//! archives no honest writer would: names that climb out of the folder,
//! sizes that lie, wrong checksums, symlinks, overlapping entries and so on.

use std::io::Write;

use flate2::Compression;
use flate2::write::DeflateEncoder;

/// One entry as it will be written.
#[derive(Debug, Clone)]
pub struct Entry {
    /// Raw name bytes (not checked in any way).
    pub name: Vec<u8>,
    /// Bytes stored in the archive (already compressed when `deflate`).
    pub stored: Vec<u8>,
    /// Compression method written in the headers (0 store, 8 deflate).
    pub method: u16,
    /// CRC-32 written in the headers.
    pub crc: u32,
    /// Uncompressed size written in the headers.
    pub size: u32,
    /// General-purpose flags (bit 0: encrypted).
    pub flags: u16,
    /// "Version made by" high byte: 3 = Unix (so external attributes are
    /// Unix modes), 0 = DOS.
    pub made_by_os: u8,
    /// External attributes (Unix mode in the high 16 bits when Unix).
    pub external: u32,
    /// Extra field bytes (both headers).
    pub extra: Vec<u8>,
}

impl Entry {
    /// An honest stored entry.
    #[must_use]
    pub fn stored(name: impl AsRef<[u8]>, data: &[u8]) -> Self {
        Self {
            name: name.as_ref().to_vec(),
            stored: data.to_vec(),
            method: 0,
            crc: crc32fast::hash(data),
            size: u32::try_from(data.len()).unwrap_or(u32::MAX),
            flags: 0,
            made_by_os: 0,
            external: 0,
            extra: Vec::new(),
        }
    }

    /// An honest deflated entry.
    #[must_use]
    pub fn deflated(name: impl AsRef<[u8]>, data: &[u8]) -> Self {
        let mut e = Self::stored(name, data);
        e.stored = deflate(data);
        e.method = 8;
        e
    }
}

/// Raw deflate of `data`.
#[must_use]
pub fn deflate(data: &[u8]) -> Vec<u8> {
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::best());
    // Writing to a Vec cannot fail.
    let _ = enc.write_all(data);
    enc.finish().unwrap_or_default()
}

/// Options for the archive as a whole.
#[derive(Debug, Clone, Default)]
pub struct Archive {
    /// Entries in order.
    pub entries: Vec<Entry>,
    /// Bytes put before the first entry.
    pub prefix: Vec<u8>,
    /// Archive comment.
    pub comment: Vec<u8>,
    /// Point every central-directory record at the first local header
    /// (overlapping entries).
    pub overlap: bool,
    /// Write 0xFFFF entry counts in the end record, as ZIP64 archives do.
    pub zip64_marker: bool,
}

fn u16le(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn u32le(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn len16(n: usize) -> u16 {
    u16::try_from(n).unwrap_or(u16::MAX)
}
fn len32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

impl Archive {
    /// An archive of these entries.
    #[must_use]
    pub fn of(entries: Vec<Entry>) -> Self {
        Self {
            entries,
            ..Self::default()
        }
    }

    /// The archive bytes.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = self.prefix.clone();
        let mut offsets = Vec::with_capacity(self.entries.len());
        for e in &self.entries {
            offsets.push(len32(out.len()));
            u32le(&mut out, 0x0403_4b50);
            u16le(&mut out, 20);
            u16le(&mut out, e.flags);
            u16le(&mut out, e.method);
            u16le(&mut out, 0); // time
            u16le(&mut out, 0x21); // date 1980-01-01
            u32le(&mut out, e.crc);
            u32le(&mut out, len32(e.stored.len()));
            u32le(&mut out, e.size);
            u16le(&mut out, len16(e.name.len()));
            u16le(&mut out, len16(e.extra.len()));
            out.extend_from_slice(&e.name);
            out.extend_from_slice(&e.extra);
            out.extend_from_slice(&e.stored);
        }
        let cd_start = len32(out.len());
        for (i, e) in self.entries.iter().enumerate() {
            let offset = if self.overlap {
                offsets.first().copied().unwrap_or(0)
            } else {
                offsets[i]
            };
            u32le(&mut out, 0x0201_4b50);
            u16le(&mut out, u16::from(e.made_by_os) << 8 | 20);
            u16le(&mut out, 20);
            u16le(&mut out, e.flags);
            u16le(&mut out, e.method);
            u16le(&mut out, 0);
            u16le(&mut out, 0x21);
            u32le(&mut out, e.crc);
            u32le(&mut out, len32(e.stored.len()));
            u32le(&mut out, e.size);
            u16le(&mut out, len16(e.name.len()));
            u16le(&mut out, len16(e.extra.len()));
            u16le(&mut out, 0); // comment
            u16le(&mut out, 0); // disk
            u16le(&mut out, 0); // internal attrs
            u32le(&mut out, e.external);
            u32le(&mut out, offset);
            out.extend_from_slice(&e.name);
            out.extend_from_slice(&e.extra);
        }
        let cd_len = len32(out.len()) - cd_start;
        let count = if self.zip64_marker {
            u16::MAX
        } else {
            len16(self.entries.len())
        };
        u32le(&mut out, 0x0605_4b50);
        u16le(&mut out, 0);
        u16le(&mut out, 0);
        u16le(&mut out, count);
        u16le(&mut out, count);
        u32le(&mut out, cd_len);
        u32le(
            &mut out,
            if self.zip64_marker {
                u32::MAX
            } else {
                cd_start
            },
        );
        u16le(&mut out, len16(self.comment.len()));
        out.extend_from_slice(&self.comment);
        out
    }
}
