//! The container of a font file: a list of named tables.

/// A table's name, such as `glyf`.
pub(crate) type Tag = [u8; 4];

/// The most tables read from one font.
const MAX_TABLES: usize = 256;

pub(crate) fn be16(b: &[u8]) -> u16 {
    u16::from_be_bytes([b[0], b[1]])
}

pub(crate) fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

fn slice(data: &[u8], at: usize, len: usize) -> Option<&[u8]> {
    data.get(at..at.checked_add(len)?)
}

/// Where the face `index` of a font file starts.
fn face_at(data: &[u8], index: u32) -> Option<usize> {
    if slice(data, 0, 4)? == b"ttcf" {
        let at = usize::try_from(index)
            .ok()?
            .checked_mul(4)?
            .checked_add(12)?;
        usize::try_from(be32(slice(data, at, 4)?)).ok()
    } else {
        (index == 0).then_some(0)
    }
}

/// One face of a font file: what kind it is, and its tables.
#[derive(Debug, Clone)]
pub(crate) struct Tables<'a> {
    pub flavor: Tag,
    pub list: Vec<(Tag, &'a [u8])>,
}

impl<'a> Tables<'a> {
    /// The tables of face `index`, or `None` when the file is malformed.
    pub(crate) fn read(data: &'a [u8], index: u32) -> Option<Self> {
        let face = face_at(data, index)?;
        let head = slice(data, face, 12)?;
        let count = usize::from(be16(&head[4..6]));
        if count > MAX_TABLES {
            return None;
        }
        let records = slice(data, face.checked_add(12)?, count * 16)?;
        let mut list: Vec<(Tag, &[u8])> = Vec::with_capacity(count);
        for rec in records.chunks_exact(16) {
            let tag = [rec[0], rec[1], rec[2], rec[3]];
            let start = usize::try_from(be32(&rec[8..12])).ok()?;
            let len = usize::try_from(be32(&rec[12..16])).ok()?;
            if list.iter().any(|(t, _)| *t == tag) {
                return None;
            }
            list.push((tag, slice(data, start, len)?));
        }
        Some(Self {
            flavor: [head[0], head[1], head[2], head[3]],
            list,
        })
    }

    pub(crate) fn get(&self, tag: Tag) -> Option<&'a [u8]> {
        self.list.iter().find(|(t, _)| *t == tag).map(|(_, d)| *d)
    }
}

/// A font file of one face holding `tables`.
pub(crate) fn build(flavor: Tag, tables: &[(Tag, &[u8])]) -> Vec<u8> {
    let mut tables = tables.to_vec();
    // Sorted by name, as readers expect.
    tables.sort_by_key(|t| t.0);
    let n = u16::try_from(tables.len()).unwrap_or(0);
    let mut out = Vec::new();
    out.extend_from_slice(&flavor);
    out.extend_from_slice(&n.to_be_bytes());
    out.extend_from_slice(&[0; 6]); // searchRange etc.: not used by readers
    let mut at = 12 + 16 * tables.len();
    let mut body = Vec::new();
    for (tag, data) in &tables {
        out.extend_from_slice(tag);
        out.extend_from_slice(&[0; 4]); // checksum: not checked
        out.extend_from_slice(&u32::try_from(at).unwrap_or(0).to_be_bytes());
        out.extend_from_slice(&u32::try_from(data.len()).unwrap_or(0).to_be_bytes());
        body.extend_from_slice(data);
        let padded = data.len().next_multiple_of(4);
        body.resize(body.len() + padded - data.len(), 0);
        at += padded;
    }
    out.extend(body);
    out
}
