//! What DocuGrid and the render worker say to each other.
//!
//! Each message is one frame on the worker's stdin or stdout:
//!
//! ```text
//! [u32 LE: header length][header: JSON][blob 0][blob 1]…
//! ```
//!
//! The JSON header carries the typed message and the length of each blob
//! that follows. Large binary data (the PDF, fonts, pictures) travels as
//! raw blobs, never inside the JSON.
//!
//! Fonts and files are sent once per worker: each is named by its BLAKE3
//! hash, the worker keeps what it was sent, and a later request names it by
//! hash only. The worker checks every blob's hash before it keeps it.

use std::collections::BTreeSet;
use std::io::{Read, Write};

use docugrid_typeset::{Job, Layer, LiveCall, LiveReply, PageMap};
use serde::{Deserialize, Serialize};

/// Largest request header (the markup travels as a blob).
pub const MAX_REQUEST_HEADER: u32 = 16 * 1024 * 1024;
/// Largest total of the blobs of one request.
pub const MAX_REQUEST_BLOBS: u64 = 512 * 1024 * 1024;
/// Largest response header.
pub const MAX_RESPONSE_HEADER: u32 = 64 * 1024 * 1024;
/// Largest total of the blobs of one response (a PDF, or preview pages).
pub const MAX_RESPONSE_BLOBS: u64 = 1024 * 1024 * 1024;
/// Most blobs in one message.
pub const MAX_BLOBS: usize = 100_000;
/// Most fonts and files the worker keeps, in bytes. The app starts a fresh
/// worker before it would send more.
pub const MAX_CACHE_BYTES: u64 = 384 * 1024 * 1024;
/// Worker exit code after a frame that is not a valid request.
pub const PROTOCOL_VIOLATION: u8 = 4;

/// A BLAKE3 hash, as 64 lower-case hex digits.
pub type Hash = String;

/// The hash of `bytes`, as [`Hash`].
#[must_use]
pub fn hash(bytes: &[u8]) -> Hash {
    blake3::hash(bytes).to_hex().to_string()
}

/// A font face: the hash of its file and the face's index in the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FontRef {
    /// Hash of the font file.
    pub hash: Hash,
    /// Face index (collections hold several).
    pub index: u32,
}

/// From DocuGrid to the worker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub enum Request {
    /// First message: the worker answers with [`Response::Hello`].
    Hello,
    /// Run a layout job. Blob 0 is the markup (UTF-8); blob `i + 1` is the
    /// data whose hash is `new_data[i]`, kept by the worker from now on.
    Run {
        /// What to make.
        job: Job,
        /// Hashes of the data in blobs 1 and up.
        new_data: Vec<Hash>,
        /// Virtual path and hash of each file the world serves.
        files: Vec<(String, Hash)>,
        /// Fonts beyond the bundled ones.
        fonts: Vec<FontRef>,
        /// The layer of each figure, in document order.
        figures: Vec<Layer>,
        /// How a long report is laid out in pieces (checked against the
        /// markup before use).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chunks: Option<docugrid_typeset::chunks::ChunkPlan>,
    },
    /// Load and calculate a spreadsheet (blob 0, `model.xlsx`) and throw it
    /// away: a file's spreadsheet is tried here first, where a time and
    /// memory limit can stop it, before DocuGrid loads it itself.
    CheckWorkbook,
    /// A call to the worker's live layout (the page editor). With
    /// [`LiveCall::Update`], the markup and new data follow as blobs and
    /// the other fields name the document's files and fonts, as for `Run`.
    Live {
        call: LiveCall,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        new_data: Vec<Hash>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<(String, Hash)>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        fonts: Vec<FontRef>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        figures: Vec<Layer>,
    },
    /// Check the grammar of the texts in the blobs (UTF-8). The worker keeps
    /// its rules for the next time.
    CheckGrammar { options: docugrid_grammar::Options },
    /// Stop.
    Shutdown,
}

/// How a job failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    /// Typst could not compile or lay the document out.
    Compile,
    /// The PDF could not be written.
    Export,
    /// The request was not usable (for example data it named was never
    /// sent).
    Request,
}

/// From the worker to DocuGrid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub enum Response {
    /// Answer to [`Request::Hello`]: what the worker sees of its sandbox.
    Hello {
        /// Worker version.
        version: String,
        /// The probes.
        sandbox: SandboxReport,
    },
    /// A PDF (blob 0).
    Pdf {
        /// Number of pages.
        pages: usize,
        /// Non-fatal notes from the layer pass.
        warnings: Vec<String>,
        /// Layers that received content.
        layers: BTreeSet<Layer>,
    },
    /// A document of a group: its PDF (blob 0), before the group is joined.
    Part(docugrid_typeset::group::PartInfo),
    /// Preview pages, one SVG per blob.
    Preview {
        /// Pages in the whole document.
        page_count: usize,
    },
    /// Where each block lands.
    PageMap(PageMap),
    /// Positions of the fonts used in the world's font list.
    UsedFonts(Vec<(usize, String)>),
    /// Answer to [`Request::CheckWorkbook`]: the spreadsheet loaded and
    /// calculated.
    WorkbookOk,
    /// Answer to [`Request::CheckGrammar`]: what was found in each text.
    Grammar(Vec<Vec<docugrid_grammar::Issue>>),
    /// The live layout's answer. Pages drawn as SVG come as blobs, one per
    /// page asked for, with an empty [`LiveReply::Svgs`].
    Live(LiveReply),
    /// The job failed.
    Error {
        /// What failed.
        kind: ErrorKind,
        /// Messages.
        messages: Vec<String>,
    },
    /// Answer to [`Request::Shutdown`].
    Bye,
}

/// What the worker sees of its sandbox (`None`: not known on this system).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxReport {
    /// Integrity level name ("Low", "Untrusted", …).
    pub integrity_level: Option<String>,
    /// Inside a Job Object.
    pub in_job: Option<bool>,
    /// Inside an AppContainer.
    pub app_container: Option<bool>,
    /// Starting a program is refused.
    pub child_process_blocked: Option<bool>,
    /// Writing to the user's Documents folder is refused.
    pub documents_write_blocked: Option<bool>,
}

/// A frame error.
#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    /// The pipe closed or failed.
    #[error("pipe: {0}")]
    Io(#[from] std::io::Error),
    /// Larger than allowed.
    #[error("message too large ({0} bytes)")]
    TooLarge(u64),
    /// Not a valid message.
    #[error("bad message: {0}")]
    Bad(String),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<T> {
    body: T,
    blobs: Vec<u64>,
}

/// Writes one message with its blobs.
///
/// # Errors
/// [`FrameError`] on a pipe error or a header that does not fit.
pub fn write_message<T: Serialize>(
    w: &mut impl Write,
    body: &T,
    blobs: &[&[u8]],
) -> Result<(), FrameError> {
    let env = Envelope {
        body,
        blobs: blobs.iter().map(|b| b.len() as u64).collect(),
    };
    let header = serde_json::to_vec(&env).map_err(|e| FrameError::Bad(e.to_string()))?;
    let len = u32::try_from(header.len()).map_err(|_| FrameError::TooLarge(header.len() as u64))?;
    w.write_all(&len.to_le_bytes())?;
    w.write_all(&header)?;
    for b in blobs {
        w.write_all(b)?;
    }
    w.flush()?;
    Ok(())
}

/// Reads one message with at most `max_header` header bytes and
/// `max_blobs` blob bytes in all.
///
/// # Errors
/// [`FrameError`] on a pipe error, an oversized or malformed message.
pub fn read_message<T: for<'de> Deserialize<'de>>(
    r: &mut impl Read,
    max_header: u32,
    max_blobs: u64,
) -> Result<(T, Vec<Vec<u8>>), FrameError> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len);
    if len > max_header {
        return Err(FrameError::TooLarge(u64::from(len)));
    }
    let mut header = vec![0u8; len as usize];
    r.read_exact(&mut header)?;
    let env: Envelope<T> =
        serde_json::from_slice(&header).map_err(|e| FrameError::Bad(e.to_string()))?;
    if env.blobs.len() > MAX_BLOBS {
        return Err(FrameError::Bad(format!("{} blobs", env.blobs.len())));
    }
    let total = env
        .blobs
        .iter()
        .try_fold(0u64, |a, b| a.checked_add(*b))
        .ok_or(FrameError::TooLarge(u64::MAX))?;
    if total > max_blobs {
        return Err(FrameError::TooLarge(total));
    }
    let mut blobs = Vec::with_capacity(env.blobs.len());
    for size in env.blobs {
        let size = usize::try_from(size).map_err(|_| FrameError::TooLarge(size))?;
        let mut b = vec![0u8; size];
        r.read_exact(&mut b)?;
        blobs.push(b);
    }
    Ok((env.body, blobs))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_message_and_its_blobs_round_trip() {
        let mut buf = Vec::new();
        let req = Request::Run {
            job: Job::Preview { max_pages: 2 },
            new_data: vec![hash(b"font")],
            files: vec![("assets/x.png".into(), hash(b"pic"))],
            fonts: vec![FontRef {
                hash: hash(b"font"),
                index: 0,
            }],
            figures: vec![Layer::Images],
            chunks: None,
        };
        write_message(&mut buf, &req, &[b"= Hi", b"font"]).unwrap();
        let (back, blobs): (Request, _) =
            read_message(&mut buf.as_slice(), MAX_REQUEST_HEADER, MAX_REQUEST_BLOBS).unwrap();
        assert_eq!(back, req);
        assert_eq!(blobs, vec![b"= Hi".to_vec(), b"font".to_vec()]);
    }

    #[test]
    fn oversized_and_malformed_messages_are_refused() {
        let mut buf = Vec::new();
        write_message(&mut buf, &Request::Hello, &[&[0u8; 64]]).unwrap();
        let r: Result<(Request, _), _> = read_message(&mut buf.as_slice(), MAX_REQUEST_HEADER, 10);
        assert!(matches!(r, Err(FrameError::TooLarge(64))));
        let r: Result<(Request, _), _> = read_message(&mut buf.as_slice(), 4, MAX_REQUEST_BLOBS);
        assert!(matches!(r, Err(FrameError::TooLarge(_))));
        let mut bad = Vec::new();
        bad.extend_from_slice(&7u32.to_le_bytes());
        bad.extend_from_slice(b"not js!");
        let r: Result<(Request, _), _> =
            read_message(&mut bad.as_slice(), MAX_REQUEST_HEADER, MAX_REQUEST_BLOBS);
        assert!(matches!(r, Err(FrameError::Bad(_))));
        // Unknown fields (for example raw paths) are refused.
        let mut extra = Vec::new();
        let h = br#"{"body":"hello","blobs":[],"path":"C:\\x"}"#;
        extra.extend_from_slice(&(h.len() as u32).to_le_bytes());
        extra.extend_from_slice(h);
        let r: Result<(Request, _), _> =
            read_message(&mut extra.as_slice(), MAX_REQUEST_HEADER, MAX_REQUEST_BLOBS);
        assert!(matches!(r, Err(FrameError::Bad(_))));
    }
}
