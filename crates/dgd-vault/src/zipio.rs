//! Hardened in-memory ZIP reading and deterministic ZIP writing.
//!
//! Packages are never extracted to disk. Reading happens entirely in memory,
//! in two passes:
//!
//! 1. **Structure.** The end-of-central-directory record must sit at the
//!    very end (no archive comment, no ZIP64, no multi-disk), the central
//!    directory must end exactly where it begins, the archive must start
//!    with a local header (no prepended data or polyglots), and the entry
//!    count must agree with what the ZIP library parsed (catches duplicate
//!    names a library might silently merge). Every entry is then checked
//!    *before any data is decompressed*: name on the allow-list, no
//!    duplicates, no directories, symlinks or encrypted entries, only
//!    Stored/Deflate, declared sizes within limits, compression ratio within
//!    limits, the local header naming the same entry as the central
//!    directory, and entry data ranges inside the archive and not
//!    overlapping (overlapping entries are how non-recursive zip bombs work).
//! 2. **Data.** Each entry is decompressed into a zeroizing buffer, reading
//!    at most its declared size plus one byte; anything that is longer or
//!    shorter than declared, or fails its CRC, is rejected.

use std::collections::BTreeSet;
use std::io::{Cursor, Read, Write};

use zeroize::Zeroizing;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};

use crate::names::{PartKind, classify};
use crate::{SecureBuf, VaultError, VaultLimits};

const LOCAL_HEADER_SIG: [u8; 4] = *b"PK\x03\x04";
const EOCD_SIG: [u8; 4] = *b"PK\x05\x06";
const EOCD_LEN: usize = 22;
/// Entries smaller than this are not ratio-checked (tiny JSON compresses
/// very well and cannot hurt anyone).
const RATIO_FLOOR: u64 = 64 * 1024;

/// One decoded entry.
pub(crate) struct Entry {
    pub name: String,
    pub kind: PartKind,
    pub data: Zeroizing<Vec<u8>>,
}

struct Eocd {
    entries: usize,
    cd_offset: usize,
}

fn le16(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn check_structure(zip: &[u8]) -> Result<Eocd, VaultError> {
    if zip.len() < EOCD_LEN + 4 || zip[..4] != LOCAL_HEADER_SIG {
        return Err(VaultError::malformed(
            "package must start with a ZIP local header",
        ));
    }
    let at = zip.len() - EOCD_LEN;
    let e = &zip[at..];
    if e[..4] != EOCD_SIG {
        return Err(VaultError::malformed(
            "end-of-directory record must end the file (no archive comment)",
        ));
    }
    let (disk, cd_disk) = (le16(e, 4), le16(e, 6));
    let (on_disk, total) = (le16(e, 8), le16(e, 10));
    let (cd_size, cd_offset) = (le32(e, 12), le32(e, 16));
    let comment = le16(e, 20);
    if total == u16::MAX || cd_size == u32::MAX || cd_offset == u32::MAX {
        return Err(VaultError::malformed("ZIP64 packages are not accepted"));
    }
    if disk != 0 || cd_disk != 0 || on_disk != total || comment != 0 {
        return Err(VaultError::malformed(
            "multi-disk archives and comments are not accepted",
        ));
    }
    let cd_offset = cd_offset as usize;
    if cd_offset.checked_add(cd_size as usize) != Some(at) {
        return Err(VaultError::malformed(
            "central directory does not end at the end-of-directory record",
        ));
    }
    Ok(Eocd {
        entries: usize::from(total),
        cd_offset,
    })
}

/// One entry's data, if it is there and at most `max` bytes, with none of the
/// checks on the others: to say why a package can't be read.
pub(crate) fn peek(zip: &[u8], name: &str, max: usize) -> Option<Zeroizing<Vec<u8>>> {
    check_structure(zip).ok()?;
    let mut archive = ZipArchive::new(Cursor::new(zip)).ok()?;
    let entry = archive.by_name(name).ok()?;
    let mut data = Zeroizing::new(Vec::new());
    let limit = u64::try_from(max).ok()? + 1;
    entry.take(limit).read_to_end(&mut data).ok()?;
    (data.len() <= max).then_some(data)
}

/// Reads and checks every entry of a package ZIP.
pub(crate) fn read_entries(zip: &[u8], limits: &VaultLimits) -> Result<Vec<Entry>, VaultError> {
    let eocd = check_structure(zip)?;
    if eocd.entries > limits.max_entries {
        return Err(VaultError::Limit("too many entries"));
    }
    let mut archive = ZipArchive::new(Cursor::new(zip))
        .map_err(|e| VaultError::malformed(format!("unreadable ZIP: {e}")))?;
    if archive.len() != eocd.entries {
        return Err(VaultError::malformed(
            "entry count disagrees with the directory (duplicate names?)",
        ));
    }

    // ---- Pass 1: metadata only, nothing decompressed.
    let mut seen = BTreeSet::new();
    let mut ranges = Vec::with_capacity(archive.len());
    let mut plan = Vec::with_capacity(archive.len());
    let mut total: u64 = 0;
    for i in 0..archive.len() {
        let f = archive
            .by_index_raw(i)
            .map_err(|e| VaultError::malformed(format!("entry {i}: {e}")))?;
        let raw = f.name_raw().to_vec();
        let name = std::str::from_utf8(&raw)
            .map_err(|_| VaultError::unsafe_entry(&raw, "name is not UTF-8"))?
            .to_owned();
        if f.is_dir() {
            return Err(VaultError::unsafe_entry(
                &raw,
                "directory entries are not allowed",
            ));
        }
        if f.is_symlink() {
            return Err(VaultError::unsafe_entry(
                &raw,
                "symbolic links are not allowed",
            ));
        }
        if f.encrypted() {
            return Err(VaultError::unsafe_entry(
                &raw,
                "ZIP-encrypted entries are not allowed",
            ));
        }
        let kind = classify(&name)
            .ok_or_else(|| VaultError::unsafe_entry(&raw, "not on the allow-list"))?;
        if !seen.insert(name.clone()) {
            return Err(VaultError::unsafe_entry(&raw, "duplicate entry"));
        }
        let (size, packed) = (f.size(), f.compressed_size());
        match f.compression() {
            CompressionMethod::Stored => {
                if size != packed {
                    return Err(VaultError::malformed(format!(
                        "{name}: stored entry with mismatched sizes"
                    )));
                }
            }
            CompressionMethod::Deflated => {}
            _ => {
                return Err(VaultError::unsafe_entry(
                    &raw,
                    "compression method not allowed",
                ));
            }
        }
        if size > limits.max_entry as u64 {
            return Err(VaultError::Limit("entry larger than allowed"));
        }
        if size > RATIO_FLOOR && size / packed.max(1) > limits.max_ratio {
            return Err(VaultError::Limit("compression ratio too high (zip bomb?)"));
        }
        total = total.saturating_add(size);
        if total > limits.max_total as u64 {
            return Err(VaultError::Limit("package expands beyond the allowed size"));
        }
        let start = f.header_start();
        let data_start = f
            .data_start()
            .ok_or_else(|| VaultError::malformed(format!("{name}: no data offset")))?;
        let end = data_start
            .checked_add(packed)
            .ok_or_else(|| VaultError::malformed(format!("{name}: bad size")))?;
        if end > eocd.cd_offset as u64 || start >= data_start {
            return Err(VaultError::malformed(format!(
                "{name}: data outside the archive body"
            )));
        }
        // The local header must name the same part as the central
        // directory; otherwise one byte can quietly rename a part.
        let local = usize::try_from(start).map_err(|_| VaultError::malformed("bad offset"))?;
        let name_len = zip
            .get(local + 26..local + 28)
            .map(|b| usize::from(u16::from_le_bytes([b[0], b[1]])))
            .ok_or_else(|| VaultError::malformed(format!("{name}: truncated local header")))?;
        if zip.get(local + 30..local + 30 + name_len) != Some(raw.as_slice()) {
            return Err(VaultError::malformed(format!(
                "{name}: local header names a different entry"
            )));
        }
        ranges.push((start, end));
        plan.push((name, kind, size));
    }
    ranges.sort_unstable();
    if ranges.windows(2).any(|w| w[1].0 < w[0].1) {
        return Err(VaultError::malformed("entries overlap (zip bomb?)"));
    }

    // ---- Pass 2: decompress, bounded by the declared sizes.
    let mut out = Vec::with_capacity(plan.len());
    let mut chunk = Zeroizing::new(vec![0u8; 64 * 1024]);
    for (i, (name, kind, size)) in plan.into_iter().enumerate() {
        let mut f = archive
            .by_index(i)
            .map_err(|e| VaultError::malformed(format!("{name}: {e}")))?;
        let size = usize::try_from(size).map_err(|_| VaultError::Limit("entry too large"))?;
        // Grow as real data arrives rather than trusting the declared size
        // for the allocation.
        let mut data = SecureBuf::with_capacity(size.min(1024 * 1024));
        loop {
            let want = chunk.len().min(size + 1 - data.len());
            let n = f
                .read(&mut chunk[..want])
                .map_err(|e| VaultError::malformed(format!("{name}: {e}")))?;
            if n == 0 {
                break;
            }
            data.write_all(&chunk[..n])
                .map_err(|_| VaultError::Limit("out of memory"))?;
            if data.len() > size {
                return Err(VaultError::malformed(format!(
                    "{name}: longer than its declared size"
                )));
            }
        }
        if data.len() != size {
            return Err(VaultError::malformed(format!(
                "{name}: shorter than its declared size"
            )));
        }
        out.push(Entry {
            name,
            kind,
            data: data.into_inner(),
        });
    }
    Ok(out)
}

/// Writes entries, in the order given, as a deterministic ZIP: fixed
/// timestamps (1980-01-01), fixed permissions, no extra fields, no comment.
pub(crate) fn write_entries<'a>(
    entries: impl IntoIterator<Item = (&'a str, PartKind, &'a [u8])>,
    size_hint: usize,
) -> Result<SecureBuf, VaultError> {
    let target = SecureBuf::with_capacity(size_hint.saturating_add(4096));
    let mut zip = ZipWriter::new(target);
    for (name, kind, data) in entries {
        if classify(name) != Some(kind) {
            return Err(VaultError::unsafe_entry(
                name.as_bytes(),
                "not on the allow-list",
            ));
        }
        let method = if kind.deflate(name) {
            CompressionMethod::Deflated
        } else {
            CompressionMethod::Stored
        };
        let options = SimpleFileOptions::default()
            .compression_method(method)
            .last_modified_time(DateTime::DEFAULT)
            .unix_permissions(0o644);
        zip.start_file(name, options)
            .map_err(|e| VaultError::malformed(format!("{name}: {e}")))?;
        zip.write_all(data)?;
    }
    zip.finish()
        .map_err(|e| VaultError::malformed(format!("finishing ZIP: {e}")))
}
