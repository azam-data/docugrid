//! Reviews in the Smart Sign-Back Studio, kept between runs (Phase 13).
//!
//! A review is one exported PDF and the scans of its signed pages: what was
//! found on them, their ink and the brush strokes. Each has a folder in the
//! app's own data folder, called after the PDF's SHA-256, with a
//! `review.json` and three small pictures of every scan. Neither the PDF nor
//! the scan files are copied, and nothing goes into a report: a signature is
//! no business of whoever gets the `.dgd` file.
//!
//! The studio writes a review down after every change. Opening its PDF
//! again, from the list or wherever the PDF is now, brings it back. A review
//! without scans is not kept.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use dgd_vault::{read_limited, write_atomic};
use serde::{Deserialize, Serialize};
use signback_core::{Check, Ink};

use crate::ipc::{BrushStroke, ReviewView};
use crate::util::{file_name, now_ms, read_json, write_json};

/// Reviews kept; the one left alone longest goes first.
const MAX_REVIEWS: usize = 20;
const MAX_REVIEW_BYTES: usize = 32 * 1024 * 1024;
const MAX_PICTURE_BYTES: usize = 64 * 1024 * 1024;
const REVIEW_FILE: &str = "review.json";
const REVIEW_VERSION: u32 = 1;

/// A scan in the studio.
#[derive(Clone)]
pub(crate) struct ReviewScan {
    /// The studio's number for it, in this session only.
    pub(crate) id: u32,
    pub(crate) name: String,
    /// What was found; its ink is as the strokes left it.
    pub(crate) check: Check,
    /// The ink as found, so strokes can be taken back.
    pub(crate) original: Option<Ink>,
    pub(crate) strokes: Vec<BrushStroke>,
    /// The straightened scan, small.
    pub(crate) aligned_png: Vec<u8>,
    /// The PDF's page, small.
    pub(crate) page_png: Vec<u8>,
}

impl ReviewScan {
    /// Clears the ink again from as it was found, after `strokes` changed.
    pub(crate) fn redo_strokes(&mut self) {
        self.check.ink.clone_from(&self.original);
        if let Some(ink) = self.check.ink.as_mut() {
            for s in &self.strokes {
                clear(ink, s);
            }
        }
    }
}

/// Clears the ink under one stroke, filling gaps between far-apart points.
pub(crate) fn clear(ink: &mut Ink, s: &BrushStroke) {
    let r = s.radius_mm;
    let step = (r / 2.0).max(0.1);
    let mut last: Option<[f64; 2]> = None;
    for &p in &s.points {
        if let Some(q) = last {
            let d = ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
            let n = ((d / step).ceil() as usize).min(1_000);
            for i in 1..n {
                let t = i as f64 / n as f64;
                ink.erase(q[0] + (p[0] - q[0]) * t, q[1] + (p[1] - q[1]) * t, r);
            }
        }
        ink.erase(p[0], p[1], r);
        last = Some(p);
    }
}

/// `review.json`.
#[derive(Serialize, Deserialize)]
struct ReviewFile<'a> {
    version: u32,
    /// Where the PDF was when it was last opened.
    path: Cow<'a, str>,
    /// When the review last changed (milliseconds since 1970, UTC).
    at: u64,
    /// A signed PDF was saved since the last change.
    saved: bool,
    scans: Vec<KeptScan<'a>>,
}

#[derive(Serialize, Deserialize)]
struct KeptScan<'a> {
    name: Cow<'a, str>,
    check: Cow<'a, Check>,
    strokes: Cow<'a, [BrushStroke]>,
}

/// A review read back.
pub(crate) struct Restored {
    pub(crate) saved: bool,
    pub(crate) scans: Vec<ReviewScan>,
    /// Scans whose pictures are gone or damaged.
    pub(crate) lost: usize,
}

/// Whether `s` is a SHA-256 as the app writes it. Names from the UI and from
/// a file become part of a path only after this.
fn is_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The names of a scan's pictures: ink, straightened scan, page.
fn picture_names(check: &Check) -> Option<[String; 3]> {
    let sha = Some(check.scan_sha256.as_str()).filter(|s| is_sha256(s))?;
    Some(["ink", "scan", "page"].map(|what| format!("{}-{}-{what}.png", check.page, &sha[..16])))
}

/// The folder with the reviews.
#[derive(Debug, Clone, Default)]
pub(crate) struct Reviews {
    /// `None` keeps nothing.
    dir: Option<PathBuf>,
}

impl Reviews {
    pub(crate) fn new(dir: Option<PathBuf>) -> Self {
        Self { dir }
    }

    /// The folder of the review of the PDF with this SHA-256.
    fn place(&self, sha256: &str) -> Option<PathBuf> {
        let dir = self.dir.as_deref().filter(|_| is_sha256(sha256))?;
        Some(dir.join(sha256))
    }

    fn read(&self, sha256: &str) -> Option<ReviewFile<'static>> {
        read_json::<ReviewFile<'static>>(&self.place(sha256)?.join(REVIEW_FILE), MAX_REVIEW_BYTES)
            .filter(|r| r.version == REVIEW_VERSION)
    }

    /// Writes a review down as it is now. False when it isn't kept.
    pub(crate) fn keep(&self, sha256: &str, pdf: &Path, saved: bool, scans: &[ReviewScan]) -> bool {
        let (Some(place), Some(path)) = (self.place(sha256), pdf.to_str()) else {
            return false;
        };
        if scans.is_empty() {
            return self.forget(sha256).is_ok();
        }
        let new = !place.exists();
        let file = ReviewFile {
            version: REVIEW_VERSION,
            path: path.into(),
            at: now_ms(),
            saved,
            scans: scans
                .iter()
                .map(|s| KeptScan {
                    name: Cow::Borrowed(&s.name),
                    check: Cow::Borrowed(&s.check),
                    strokes: Cow::Borrowed(&s.strokes),
                })
                .collect(),
        };
        // The pictures first, so that the file never names one that isn't there.
        let mut used = BTreeSet::from([REVIEW_FILE.to_owned()]);
        for s in scans {
            match write_pictures(&place, s) {
                Some(names) => used.extend(names),
                None => return false,
            }
        }
        if write_json(&place.join(REVIEW_FILE), &file).is_err() {
            return false;
        }
        for entry in std::fs::read_dir(&place).into_iter().flatten().flatten() {
            if !used.contains(&*entry.file_name().to_string_lossy()) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
        if new {
            for old in self.list().iter().skip(MAX_REVIEWS) {
                let _ = self.forget(&old.id);
            }
        }
        true
    }

    /// The review of the PDF with this SHA-256, which has `pages` pages.
    pub(crate) fn restore(&self, sha256: &str, pages: usize) -> Option<Restored> {
        let place = self.place(sha256)?;
        let file = self.read(sha256)?;
        let all = file.scans.len();
        let mut taken = BTreeSet::new();
        let scans: Vec<ReviewScan> = file
            .scans
            .into_iter()
            .filter(|s| s.check.page < pages && taken.insert(s.check.page))
            .filter_map(|s| read_scan(&place, s))
            .collect();
        Some(Restored {
            saved: file.saved,
            lost: all - scans.len(),
            scans,
        })
    }

    /// Where the PDF of the review `id` was.
    pub(crate) fn pdf_path(&self, id: &str) -> Option<PathBuf> {
        Some(PathBuf::from(self.read(id)?.path.into_owned()))
    }

    /// Deletes the review `id`, if there is one.
    pub(crate) fn forget(&self, id: &str) -> std::io::Result<()> {
        let Some(place) = self.place(id) else {
            return Ok(());
        };
        match std::fs::remove_dir_all(place) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// The reviews, the last one worked on first. Their PDFs are not looked
    /// at: one on a network drive that is away could hold the list up.
    pub(crate) fn list(&self) -> Vec<ReviewView> {
        let Some(dir) = self.dir.as_deref() else {
            return Vec::new();
        };
        let mut reviews: Vec<ReviewView> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let id = entry.file_name().into_string().ok()?;
                let file = self.read(&id)?;
                Some(ReviewView {
                    id,
                    file_name: file_name(Path::new(&*file.path)),
                    at: file.at,
                    scans: file.scans.len(),
                    saved: file.saved,
                })
            })
            .collect();
        reviews.sort_by_key(|r| std::cmp::Reverse(r.at));
        reviews
    }
}

/// Writes the pictures of `scan` that aren't there yet, and gives the names
/// of all of them. They never change: strokes are kept apart.
fn write_pictures(place: &Path, scan: &ReviewScan) -> Option<Vec<String>> {
    let [ink, aligned, page] = picture_names(&scan.check)?;
    std::fs::create_dir_all(place).ok()?;
    let write = |name: &str, png: &dyn Fn() -> Vec<u8>| {
        let path = place.join(name);
        path.exists() || write_atomic(&path, &png()).is_ok()
    };
    let ok = scan
        .original
        .as_ref()
        .is_none_or(|original| write(&ink, &|| original.png()))
        && write(&aligned, &|| scan.aligned_png.clone())
        && write(&page, &|| scan.page_png.clone());
    ok.then(|| vec![ink, aligned, page])
}

fn read_scan(place: &Path, kept: KeptScan<'_>) -> Option<ReviewScan> {
    let mut check = kept.check.into_owned();
    let [ink, aligned, page] = picture_names(&check)?;
    let read = |name: String| read_limited(&place.join(name), MAX_PICTURE_BYTES).ok();
    if let Some(found) = check.ink.as_mut()
        && !found.read_png(&read(ink)?)
    {
        return None;
    }
    let mut scan = ReviewScan {
        id: 0,
        name: kept.name.into_owned(),
        original: check.ink.clone(),
        check,
        strokes: kept.strokes.into_owned(),
        aligned_png: read(aligned)?,
        page_png: read(page)?,
    };
    scan.redo_strokes();
    Some(scan)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn sha(n: usize) -> String {
        format!("{n:064x}")
    }

    fn scan(page: usize) -> ReviewScan {
        let (w, h) = (40, 20);
        let ink = Ink {
            x_mm: 10.0,
            y_mm: 10.0,
            w_mm: 20.0,
            h_mm: 10.0,
            page_share: 0.01,
            width_px: w,
            height_px: h,
            rgba: [10, 20, 90, 200].repeat(w * h),
            page_width_mm: 210.0,
            page_height_mm: 297.0,
        };
        ReviewScan {
            id: 1,
            name: "সই.png".into(),
            check: Check {
                page,
                quarter_turns: 0,
                lined_up_by: signback_core::LinedUpBy::Content,
                marks_found: 4,
                spots_by_hand: 0,
                match_score: 0.98,
                outside_share: 0.0,
                ink: Some(ink.clone()),
                findings: Vec::new(),
                notes: Vec::new(),
                scan_sha256: sha(1000 + page),
                aligned: signback_core::raster::Rgb::empty(),
            },
            original: Some(ink),
            strokes: Vec::new(),
            aligned_png: b"scan".to_vec(),
            page_png: b"page".to_vec(),
        }
    }

    #[test]
    fn a_review_comes_back_with_its_strokes() {
        let dir = tempfile::tempdir().unwrap();
        let kept = Reviews::new(Some(dir.path().join("signback")));
        let mut one = scan(0);
        one.strokes.push(BrushStroke {
            points: vec![[12.0, 12.0], [18.0, 12.0]],
            radius_mm: 1.5,
        });
        one.redo_strokes();
        assert_ne!(
            one.check.ink.as_ref().unwrap().sha256(),
            one.original.as_ref().unwrap().sha256()
        );
        let pdf = Path::new("reports/board.pdf");
        let scans = [one, scan(1)];
        assert!(kept.keep(&sha(1), pdf, true, &scans));

        let list = kept.list();
        assert_eq!(list.len(), 1);
        assert_eq!(
            (list[0].file_name.as_str(), list[0].scans, list[0].saved),
            ("board.pdf", 2, true)
        );
        assert_eq!(kept.pdf_path(&sha(1)).unwrap(), pdf);

        let back = kept.restore(&sha(1), 2).unwrap();
        assert!(back.saved);
        assert_eq!((back.scans.len(), back.lost), (2, 0));
        for (b, s) in back.scans.iter().zip(&scans) {
            assert_eq!(b.name, s.name);
            assert_eq!(b.strokes, s.strokes);
            assert_eq!(
                b.check.ink.as_ref().unwrap().sha256(),
                s.check.ink.as_ref().unwrap().sha256()
            );
            assert_eq!(
                b.original.as_ref().unwrap().sha256(),
                s.original.as_ref().unwrap().sha256()
            );
            assert_eq!(b.aligned_png, s.aligned_png);
        }

        // Without its scans there is nothing to keep, and the pictures go.
        assert!(kept.keep(&sha(1), pdf, false, &scans[1..]));
        let place = dir.path().join("signback").join(sha(1));
        assert_eq!(std::fs::read_dir(&place).unwrap().count(), 4);
        assert!(kept.keep(&sha(1), pdf, false, &[]));
        assert!(!place.exists() && kept.restore(&sha(1), 2).is_none());
    }

    #[test]
    fn damaged_and_strange_reviews_do_no_harm() {
        let dir = tempfile::tempdir().unwrap();
        let kept = Reviews::new(Some(dir.path().join("signback")));
        assert!(kept.keep(
            &sha(1),
            Path::new("a.pdf"),
            false,
            &[scan(0), scan(1), scan(2)]
        ));
        let place = dir.path().join("signback").join(sha(1));
        // One picture is damaged, and the PDF has only two pages.
        let [ink, ..] = picture_names(&scan(0).check).unwrap();
        std::fs::write(place.join(ink), b"no picture").unwrap();
        let back = kept.restore(&sha(1), 2).unwrap();
        assert_eq!((back.scans.len(), back.lost), (1, 2));

        // Names that aren't a SHA-256 lead nowhere.
        let outside = dir.path().join("mine");
        std::fs::create_dir(&outside).unwrap();
        for id in ["../mine", "", "..", &sha(1).replace('0', "A")] {
            assert!(kept.forget(id).is_ok() && kept.pdf_path(id).is_none());
        }
        assert!(outside.exists() && place.exists());

        std::fs::write(place.join(REVIEW_FILE), b"{").unwrap();
        assert!(kept.restore(&sha(1), 2).is_none() && kept.list().is_empty());

        // Nowhere to keep them.
        let none = Reviews::default();
        assert!(!none.keep(&sha(1), Path::new("a.pdf"), false, &[scan(0)]));
        assert!(none.list().is_empty());
    }

    #[test]
    fn the_oldest_review_makes_room() {
        let dir = tempfile::tempdir().unwrap();
        let kept = Reviews::new(Some(dir.path().to_owned()));
        for n in 0..=MAX_REVIEWS {
            assert!(kept.keep(&sha(n), Path::new("a.pdf"), false, &[scan(0)]));
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let list = kept.list();
        assert_eq!(list.len(), MAX_REVIEWS);
        assert!(list.iter().all(|r| r.id != sha(0)));
    }
}
