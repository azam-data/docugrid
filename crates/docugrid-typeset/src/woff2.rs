//! WOFF2, the packing of the fonts kept in a `.dgd` (Phase 17): a font's
//! tables one after the other, compressed together with Brotli.
//!
//! DocuGrid writes each table as it is (WOFF2's "null transform"), so what
//! is unpacked is exactly what was packed. It reads only such files, of one
//! face each: a `.dgd` holds no others.

use std::io::{Read, Write};

use crate::sfnt::{self, Tables, Tag, be16, be32};

/// The first bytes of a WOFF2 file.
pub const MAGIC: &[u8; 4] = b"wOF2";
/// Largest font unpacked, as for a font file on the PC.
const MAX_UNPACKED: usize = 40 * 1024 * 1024;
const HEADER: usize = 48;
const MAX_TABLES: usize = 128;
/// "This table is not transformed", which for `glyf` and `loca` is version 3.
const AS_IT_IS: u8 = 3 << 6;
/// The tag is written out, not one of [`KNOWN`].
const OTHER_TAG: usize = 63;
/// Fonts over this take Brotli's quickest good setting: the best one needs
/// seconds for them.
const BIG: usize = 1024 * 1024;

/// The tags that WOFF2 numbers.
#[rustfmt::skip]
const KNOWN: [&Tag; OTHER_TAG] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm",
    b"glyf", b"loca", b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp", b"hdmx", b"kern",
    b"LTSH", b"PCLT", b"VDMX", b"vhea", b"vmtx", b"BASE", b"GDEF", b"GPOS", b"GSUB", b"EBSC",
    b"JSTF", b"MATH", b"CBDT", b"CBLC", b"COLR", b"CPAL", b"SVG ", b"sbix", b"acnt", b"avar",
    b"bdat", b"bloc", b"bsln", b"cvar", b"fdsc", b"feat", b"fmtx", b"fvar", b"gvar", b"hsty",
    b"just", b"lcar", b"mort", b"morx", b"opbd", b"prop", b"trak", b"Zapf", b"Silf", b"Glat",
    b"Gloc", b"Feat", b"Sill",
];

/// Packs a font file of one face. `None` when it is malformed.
#[must_use]
pub fn pack(font: &[u8]) -> Option<Vec<u8>> {
    let Tables { flavor, mut list } = Tables::read(font, 0)?;
    // `loca` has to come right after `glyf`.
    list.sort_by_key(|(tag, _)| if tag == b"loca" { *b"glyg" } else { *tag });
    let mut directory = Vec::new();
    for (tag, data) in &list {
        let version = if matches!(tag, b"glyf" | b"loca") {
            AS_IT_IS
        } else {
            0
        };
        let known = KNOWN
            .iter()
            .position(|k| *k == tag)
            .and_then(|k| u8::try_from(k).ok());
        directory.push(version | known.unwrap_or(63));
        if known.is_none() {
            directory.extend_from_slice(tag);
        }
        write_length(&mut directory, u32::try_from(data.len()).ok()?);
    }
    let raw: usize = list.iter().map(|(_, d)| d.len()).sum();
    let params = brotli::enc::BrotliEncoderParams {
        quality: if raw > BIG { 9 } else { 11 },
        lgwin: 22,
        mode: brotli::enc::backward_references::BrotliEncoderMode::BROTLI_MODE_FONT,
        size_hint: raw,
        ..Default::default()
    };
    let mut writer = brotli::CompressorWriter::with_params(Vec::new(), 64 * 1024, &params);
    for (_, data) in &list {
        writer.write_all(data).ok()?;
    }
    let packed = writer.into_inner();

    let length = (HEADER + directory.len() + packed.len()).next_multiple_of(4);
    let mut out = Vec::with_capacity(length);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&flavor);
    out.extend_from_slice(&u32::try_from(length).ok()?.to_be_bytes());
    out.extend_from_slice(&u16::try_from(list.len()).ok()?.to_be_bytes());
    out.extend_from_slice(&[0; 2]);
    out.extend_from_slice(&u32::try_from(unpacked_size(&list)).ok()?.to_be_bytes());
    out.extend_from_slice(&u32::try_from(packed.len()).ok()?.to_be_bytes());
    out.resize(HEADER, 0); // no version, metadata or private data
    out.extend(directory);
    out.extend(packed);
    out.resize(length, 0);
    Some(out)
}

fn unpacked_size(tables: &[(Tag, &[u8])]) -> usize {
    let data: usize = tables
        .iter()
        .map(|(_, d)| d.len().next_multiple_of(4))
        .sum();
    12 + 16 * tables.len() + data
}

/// The font file that [`pack`] packed. `None` for anything else, and for a
/// font over the size limit: no more than that is ever unpacked.
#[must_use]
pub fn unpack(file: &[u8]) -> Option<Vec<u8>> {
    let header = file.get(..HEADER)?;
    if &header[..4] != MAGIC || &header[4..8] == b"ttcf" {
        return None;
    }
    let flavor = [header[4], header[5], header[6], header[7]];
    let count = usize::from(be16(&header[12..14]));
    let packed_len = usize::try_from(be32(&header[20..24])).ok()?;
    if count > MAX_TABLES {
        return None;
    }
    let mut rest = &file[HEADER..];
    let mut sizes: Vec<(Tag, usize)> = Vec::with_capacity(count);
    let mut total = 0usize;
    for _ in 0..count {
        let (&flags, after) = rest.split_first()?;
        rest = after;
        let known = usize::from(flags & 0x3f);
        let tag = if let Some(tag) = KNOWN.get(known) {
            **tag
        } else {
            let (tag, after) = rest.split_first_chunk::<4>()?;
            rest = after;
            *tag
        };
        let version = if matches!(&tag, b"glyf" | b"loca") {
            AS_IT_IS
        } else {
            0
        };
        if flags & 0xc0 != version || sizes.iter().any(|(t, _)| *t == tag) {
            return None;
        }
        let len = usize::try_from(read_length(&mut rest)?).ok()?;
        total = total.checked_add(len)?;
        if total > MAX_UNPACKED {
            return None;
        }
        sizes.push((tag, len));
    }
    let packed = rest.get(..packed_len)?;
    let mut raw = Vec::new();
    brotli::Decompressor::new(packed, 64 * 1024)
        .take(u64::try_from(total).ok()? + 1)
        .read_to_end(&mut raw)
        .ok()?;
    if raw.len() != total {
        return None;
    }
    let mut left = raw.as_slice();
    let mut tables = Vec::with_capacity(count);
    for (tag, len) in sizes {
        let (data, after) = left.split_at_checked(len)?;
        left = after;
        tables.push((tag, data));
    }
    Some(sfnt::build(flavor, &tables))
}

/// WOFF2's `UIntBase128`: 7 bits a byte, the highest first.
fn write_length(out: &mut Vec<u8>, n: u32) {
    for shift in (1..5).rev().map(|i| i * 7) {
        if n >> shift != 0 {
            out.push((n >> shift) as u8 | 0x80);
        }
    }
    out.push((n & 0x7f) as u8);
}

fn read_length(rest: &mut &[u8]) -> Option<u32> {
    let mut n = 0u32;
    for i in 0..5 {
        let (&byte, after) = rest.split_first()?;
        *rest = after;
        if (i == 0 && byte == 0x80) || n >> 25 != 0 {
            return None;
        }
        n = n << 7 | u32::from(byte & 0x7f);
        if byte & 0x80 == 0 {
            return Some(n);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn lengths_read_back() {
        for n in [
            0,
            1,
            127,
            128,
            16_383,
            16_384,
            2_097_152,
            268_435_456,
            u32::MAX,
        ] {
            let mut out = Vec::new();
            write_length(&mut out, n);
            let mut rest = out.as_slice();
            assert_eq!(read_length(&mut rest), Some(n));
            assert!(rest.is_empty());
        }
        assert_eq!(read_length(&mut [0x80, 1].as_slice()), None, "leading zero");
        assert_eq!(read_length(&mut [0xff; 5].as_slice()), None, "too long");
    }

    #[test]
    fn a_font_comes_back_table_for_table() {
        for font in crate::fonts::font_files() {
            let packed = pack(font).unwrap();
            assert!(packed.len() < font.len() * 7 / 10, "{}", packed.len());
            let back = unpack(&packed).unwrap();
            let (a, b) = (
                Tables::read(font, 0).unwrap(),
                Tables::read(&back, 0).unwrap(),
            );
            assert_eq!(a.flavor, b.flavor);
            assert_eq!(a.list.len(), b.list.len());
            for (tag, data) in &a.list {
                assert_eq!(b.get(*tag), Some(*data), "{}", tag.escape_ascii());
            }
        }
    }

    #[test]
    fn damaged_and_foreign_files_are_refused() {
        let good = pack(crate::fonts::font_files()[2]).unwrap();
        assert!(unpack(b"wOF2").is_none());
        assert!(unpack(&good[..good.len() / 2]).is_none(), "cut short");
        let change = |at: usize, to: u8| {
            let mut bad = good.clone();
            bad[at] = to;
            unpack(&bad)
        };
        assert!(change(0, b'x').is_none());
        assert!(change(12, 0xff).is_none(), "too many tables");
        // One that unpacks to more than it says, or says too much.
        let tables = [(*b"head", [0u8; 4096].as_slice())];
        let mut bomb = pack(&sfnt::build(*b"OTTO", &tables)).unwrap();
        assert!(unpack(&bomb).is_some());
        bomb[HEADER + 2] = 1; // 4096 is 0xa0 0x00: now 4097
        assert!(unpack(&bomb).is_none());
        bomb[HEADER + 1] = 0x01; // and now 1, with a stray byte
        assert!(unpack(&bomb).is_none());
        // No damage in the list of tables may pass for more than it holds.
        for at in HEADER..HEADER + 40 {
            let _ = change(at, 0xff);
            let _ = change(at, 0x8f);
        }
    }
}
