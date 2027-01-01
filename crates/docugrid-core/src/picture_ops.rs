//! Pictures on their way into the report's file (Phase 17).
//!
//! **Shrunk:** every picture, from a file, a paste, a command or a template,
//! comes in with no more pixels than it can show on all of the report's
//! largest page in use at 300 dots an inch ([`docugrid_media::import`]). A page
//! counts as A4 at least, since a small page is often made larger later.
//!
//! **Kept full** where the report says so ([`Session::set_full_pictures`]).
//! That is for pictures added from then on: what was left out before can't
//! come back, and those in the file are never touched.
//!
//! What was done is told ([`told`]), by each command that adds a picture.

use dgd_vault::read_limited;
use docugrid_media::{A4_MM, Asset, Format, ImportOptions, Size, Track};
use docugrid_typeset::theme::MasterPage;

use super::{OpenDoc, Result, Session};
use crate::host::{FileKind, Host};
use crate::ipc::{ImageView, Response};
use crate::util::{base64, base64_decode};

/// Largest picture file read, in bytes (the pipeline takes less).
const MAX_FILE: usize = 64 * 1024 * 1024;

const KEPT_FULL: &str = "Pictures added from now on keep all their pixels, which makes the file larger. Those already in the report stay as they are: add one again to have it at full size.";
const SHRUNK: &str = "Pictures added from now on are made smaller where they have more than the page can show. Those already in the report stay as they are.";

/// How a picture comes into a report with pages of these sizes, in
/// millimetres.
pub(crate) fn import_options(
    pages: impl Iterator<Item = (f64, f64)>,
    keep_full: bool,
) -> ImportOptions {
    ImportOptions {
        page_mm: pages.fold(A4_MM, |(w, h), (pw, ph)| (w.max(pw), h.max(ph))),
        keep_full,
        ..ImportOptions::default()
    }
}

impl OpenDoc {
    /// How a picture comes into this file: for the pages that its documents
    /// use, not for all that could be picked.
    fn picture_options(&self) -> ImportOptions {
        let sections = self.package.documents().flat_map(|(_, d)| &d.sections);
        let pages = sections
            .filter_map(|s| self.theme.master_pages.get(&s.master_page))
            .map(MasterPage::page_size_mm);
        import_options(pages, self.theme.keep_full_pictures)
    }
}

/// `4,000 × 3,000 pixels`.
fn pixels(size: Size) -> String {
    let grouped = |n: u32| match n {
        0..1_000 => n.to_string(),
        _ => format!("{},{:03}", n / 1_000, n % 1_000),
    };
    format!("{} × {} pixels", grouped(size.width), grouped(size.height))
}

/// `5.2 MB`, as Windows counts them.
fn room(bytes: usize) -> String {
    #[allow(clippy::cast_precision_loss)] // a picture's size
    let kb = bytes as f64 / 1024.0;
    if kb < 1_000.0 {
        format!("{} KB", kb.ceil())
    } else {
        format!("{:.1} MB", kb / 1024.0)
    }
}

/// What the report holds of a picture, beside its file ([`Asset::came`]).
fn size_of(asset: &Asset) -> Size {
    Size {
        bytes: asset.bytes.len(),
        width: asset.width,
        height: asset.height,
    }
}

/// What was done to the pictures that came in, in plain words; nothing for
/// those that came in as they were.
pub(crate) fn told<'a>(pictures: impl IntoIterator<Item = &'a (Size, Size)>) -> Option<String> {
    let changed: Vec<&(Size, Size)> = pictures
        .into_iter()
        .filter(|(came, now)| {
            let little = came.bytes / 10;
            (came.width, came.height) != (now.width, now.height)
                || came.bytes.abs_diff(now.bytes) > little.max(10 * 1024)
        })
        .collect();
    match changed[..] {
        [] => None,
        [&(came, now)] if (came.width, came.height) != (now.width, now.height) => Some(format!(
            "The picture was made smaller, to what the page can show: {} and {} before, {} and {} now.",
            pixels(came),
            room(came.bytes),
            pixels(now),
            room(now.bytes)
        )),
        [&(came, now)] => Some(format!(
            "The picture keeps its {} and takes {} in the report. Its file has {}.",
            pixels(now),
            room(now.bytes),
            room(came.bytes)
        )),
        _ => {
            let sum = |of: fn(&(Size, Size)) -> usize| room(changed.iter().map(|p| of(p)).sum());
            Some(format!(
                "{} pictures were packed for the report, to what the page can show: {} before, {} now.",
                changed.len(),
                sum(|(came, _)| came.bytes),
                sum(|(_, now)| now.bytes)
            ))
        }
    }
}

/// A picture's file and what the report holds of it, for [`told`].
pub(crate) fn before_and_now(asset: &Asset) -> (Size, Size) {
    (asset.came, size_of(asset))
}

pub(super) fn image_view(name: &str, bytes: &[u8], width: u32, height: u32) -> ImageView {
    let mime = match Format::sniff(bytes) {
        Some(Format::Png) => "image/png",
        Some(Format::Jpeg) => "image/jpeg",
        Some(Format::Svg) | None => "image/svg+xml",
    };
    ImageView {
        asset: name.to_owned(),
        mime: mime.into(),
        data_base64: base64(bytes),
        width,
        height,
        note: None,
    }
}

impl<H: Host> Session<H> {
    /// Brings a picture's bytes into the document through the image pipeline
    /// (type from the bytes, size limits, packed again).
    pub(super) fn import_picture(&mut self, bytes: &[u8], as_shapes: bool) -> Result<Asset> {
        let options = ImportOptions {
            track: as_shapes.then_some(Track::Vector),
            ..self.doc.picture_options()
        };
        let asset = docugrid_media::import(bytes, &options).map_err(|e| e.to_string())?;
        self.doc
            .package
            .add_asset(asset.format.ext(), asset.bytes.clone())
            .map_err(|e| e.to_string())?;
        self.doc.assets.insert(asset.clone());
        self.doc.changes.mark();
        Ok(asset)
    }

    fn import_image(&mut self, bytes: &[u8], as_shapes: bool) -> Result<Response> {
        let asset = self.import_picture(bytes, as_shapes)?;
        let drawn = asset.format == Format::Svg && Format::sniff(bytes) != Some(Format::Svg);
        let note = if drawn {
            Some("The picture was redrawn as shapes, which stay sharp at any size.".to_owned())
        } else {
            told([&before_and_now(&asset)])
        };
        Ok(Response::Image(ImageView {
            note,
            ..image_view(&asset.name, &asset.bytes, asset.width, asset.height)
        }))
    }

    /// Imports a picture that the person picks.
    pub(super) fn insert_image(&mut self, as_shapes: bool) -> Result<Response> {
        let Some(path) = self.host.pick_open(FileKind::Image) else {
            return Ok(Response::Cancelled);
        };
        let bytes = read_limited(&path, MAX_FILE).map_err(|e| e.to_string())?;
        self.import_image(&bytes, as_shapes)
    }

    /// Imports a picture sent as base64.
    pub(super) fn add_image(&mut self, data_base64: &str, as_shapes: bool) -> Result<Response> {
        let bytes = base64_decode(data_base64).ok_or("the picture is not valid base64")?;
        self.import_image(&bytes, as_shapes)
    }

    /// Keeps all the pixels of pictures added from now on, or only those that
    /// the page can show.
    pub(super) fn set_full_pictures(&mut self, on: bool) -> Result<Response> {
        let mut theme = self.doc.theme.clone();
        theme.keep_full_pictures = on;
        self.change_theme("Keep full pictures", theme, None)?;
        let note = if on { KEPT_FULL } else { SHRUNK };
        Ok(self.document_with(vec![note.to_owned()]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(bytes: usize, width: u32, height: u32) -> Size {
        Size {
            bytes,
            width,
            height,
        }
    }

    #[test]
    fn what_was_done_is_told_in_plain_words() {
        let mb = 1024 * 1024;
        let shrunk = (size(5 * mb, 4_000, 3_000), size(mb, 2_480, 1_860));
        assert_eq!(
            told([&shrunk]).as_deref(),
            Some(
                "The picture was made smaller, to what the page can show: 4,000 × 3,000 pixels and \
             5.0 MB before, 2,480 × 1,860 pixels and 1.0 MB now."
            )
        );
        let packed = (size(900 * 1024, 800, 600), size(300 * 1024, 800, 600));
        assert_eq!(
            told([&packed]).as_deref(),
            Some(
                "The picture keeps its 800 × 600 pixels and takes 300 KB in the report. Its file has \
             900 KB."
            )
        );
        let same = (size(50_000, 800, 600), size(49_000, 800, 600));
        assert_eq!(told([&same]), None);
        assert_eq!(
            told([&shrunk, &same, &packed]).as_deref(),
            Some(
                "2 pictures were packed for the report, to what the page can show: 5.9 MB before, \
             1.3 MB now."
            )
        );
    }

    #[test]
    fn a_page_counts_as_a4_at_least() {
        let page = |pages: &[(f64, f64)]| import_options(pages.iter().copied(), false).page_mm;
        assert_eq!(page(&[(148.0, 210.0)]), A4_MM);
        assert_eq!(page(&[(210.0, 297.0), (297.0, 210.0)]), (297.0, 297.0));
        assert_eq!(page(&[(297.0, 420.0)]), (297.0, 420.0));
    }
}
