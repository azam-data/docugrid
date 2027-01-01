//! Phase 5 part 2b: the Smart Sign-Back Review Studio.
//!
//! Three steps in the Publish workspace: load the exported PDF and the
//! scans of its signed pages (each lined up and checked by
//! `signback-core`), look at the ink and the warnings and brush away
//! specks, then merge the ink and save the signed PDF with its SHA-256
//! record.
//!
//! The UI only ever sees file names, pictures and numbers. Paths stay
//! here. Checking a scan and merging take seconds, so they run as
//! [`Step::Later`] jobs that share the studio through a mutex.
//!
//! A signed PDF can be opened in turn, for the signatures of the next round:
//! its scans are compared with it as they would be with an export.
//!
//! In the app, the studio is written down after every change, so that a
//! review can be left and gone on with ([`crate::reviews`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use dgd_vault::{read_limited, write_atomic};
use signback_core::reference::MAX_PDF_BYTES;
use signback_core::scan::{MAX_SCAN_BYTES, preview_png};
use signback_core::{
    Exported, Ink, LineUp, LinedUpBy, Ready, Round, SignbackError, SignedPage, Verified,
    raster::Rgb,
};

use super::calc_ops::no_such;
use super::{Host, Response, Result, Session, Step};
use crate::host::FileKind;
use crate::ipc::{
    BrushStroke, FindingView, InkView, LineUpBy, ScanHint, ScanInfo, ScanSpot, ScanView,
    SignbackPageRecord, SignbackRecord,
};
use crate::reviews::{ReviewScan, Reviews, clear};
use crate::util::{base64, file_name};

/// Most scans the studio holds at once.
const MAX_SCANS: usize = 50;
/// Most strokes and points one erase request may carry.
const MAX_STROKES: usize = 50;
const MAX_POINTS: usize = 5_000;
/// Brush sizes allowed, mm (radius).
const BRUSH_MM: std::ops::RangeInclusive<f64> = 0.2..=15.0;
/// Width of the preview pictures, pixels.
const PREVIEW_WIDTH: usize = 700;
/// Width of the scan's picture to match spots on, pixels.
const SPOT_PREVIEW_WIDTH: usize = 1000;
/// Resolution the PDF page is drawn at for the preview.
const PAGE_PREVIEW_DPI: f64 = 80.0;

const MOVED: &str = "The PDF of this review was moved, renamed or changed. Press Open PDF… \
     and pick it where it is now: the review comes back with it.";

/// What the studio holds between requests.
#[derive(Clone)]
pub(super) struct Studio {
    pdf: Option<StudioPdf>,
    /// By page.
    scans: Vec<ReviewScan>,
    next: u32,
    /// The scan refused last, to try again another way.
    refused: Option<ScanFile>,
    reviews: Reviews,
    /// The review is written down as it is.
    kept: bool,
}

#[derive(Clone)]
struct StudioPdf {
    name: String,
    path: PathBuf,
    bytes: Arc<Vec<u8>>,
    pages: PageSizes,
    sha256: String,
    /// The sign-back rounds it went through before, and what else matters.
    ready: Arc<Ready>,
    /// A signed PDF was saved since the last change.
    saved: bool,
    /// Where that was, when it was saved in this session.
    signed: Option<PathBuf>,
}

/// A scan as it was picked.
#[derive(Clone)]
struct ScanFile {
    name: String,
    bytes: Arc<Vec<u8>>,
}

/// What the person said they looked at before saving.
#[derive(Debug, Clone, Copy)]
pub(super) struct Accepted {
    pub(super) findings: bool,
    pub(super) weaker_check: bool,
    pub(super) signature_break: bool,
}

/// Width and height of each page, mm.
type PageSizes = Vec<(f64, f64)>;

impl Studio {
    fn pdf(&self) -> Result<&StudioPdf> {
        self.pdf
            .as_ref()
            .ok_or_else(|| "Open the exported PDF first.".into())
    }

    /// Where the scan `id` stands among `scans`.
    fn find(&self, id: u32) -> Result<usize> {
        self.scans.iter().position(|s| s.id == id).ok_or_else(|| {
            let here: Vec<String> = self.scans.iter().map(|s| s.id.to_string()).collect();
            no_such("scan", &id.to_string(), "Scans here", &here)
        })
    }

    fn add(&mut self, mut scan: ReviewScan) -> u32 {
        self.next += 1;
        scan.id = self.next;
        self.scans.push(scan);
        self.scans.sort_by_key(|s| s.check.page);
        self.next
    }

    /// Writes the review down.
    fn keep(&mut self) {
        self.kept = self
            .pdf
            .as_ref()
            .is_some_and(|p| self.reviews.keep(&p.sha256, &p.path, p.saved, &self.scans));
    }

    /// The scans or their ink changed: what was saved is out of date.
    fn changed(&mut self) {
        if let Some(pdf) = &mut self.pdf {
            pdf.saved = false;
            pdf.signed = None;
        }
        self.keep();
    }

    /// The answer about the open PDF.
    fn view(&self, lost: usize) -> Result<Response> {
        let pdf = self.pdf()?;
        Ok(Response::SignbackPdf {
            file_name: pdf.name.clone(),
            pages: pdf.pages.len(),
            size_bytes: pdf.bytes.len() as u64,
            sha256: pdf.sha256.clone(),
            round: pdf.ready.rounds.len() + 1,
            signed_pages: signed_pages(&pdf.ready.rounds),
            digital_signatures: pdf.ready.digital_signatures,
            warning: pdf.ready.warning(),
            scans: self.scans.iter().map(|s| self.info(s)).collect(),
            saved: pdf.saved,
            kept: self.kept,
            lost,
        })
    }

    fn info(&self, s: &ReviewScan) -> ScanInfo {
        let check = &s.check;
        let (page_width_mm, page_height_mm) = self
            .pdf
            .as_ref()
            .and_then(|p| p.pages.get(check.page).copied())
            .unwrap_or_default();
        ScanInfo {
            scan: s.id,
            file_name: s.name.clone(),
            page: check.page + 1,
            page_width_mm,
            page_height_mm,
            quarter_turns: check.quarter_turns,
            lined_up_by: check.lined_up_by.into(),
            marks_found: check.marks_found,
            spots_by_hand: check.spots_by_hand,
            match_score: check.match_score,
            outside_share: check.outside_share,
            notes: check.notes.clone(),
            findings: check
                .findings
                .iter()
                .map(|f| FindingView {
                    kind: serde_json::to_value(f.kind)
                        .ok()
                        .and_then(|v| v.as_str().map(str::to_owned))
                        .unwrap_or_default(),
                    text: f.kind.describe().to_owned(),
                    x_mm: f.x_mm,
                    y_mm: f.y_mm,
                    w_mm: f.w_mm,
                    h_mm: f.h_mm,
                    area_mm2: f.area_mm2,
                })
                .collect(),
            tamper: check.has_tamper_findings(),
            has_ink: check.ink.as_ref().is_some_and(|i| !i.is_blank()),
            edits: s.strokes.len(),
        }
    }

    /// A scan with its pictures.
    fn show(&self, id: u32) -> Result<Response> {
        let s = &self.scans[self.find(id)?];
        Ok(Response::SignbackScan(ScanView {
            info: self.info(s),
            kept: self.kept,
            ink: s.check.ink.as_ref().and_then(ink_view),
            aligned_png: base64(&s.aligned_png),
            page_png: base64(&s.page_png),
        }))
    }

    /// The answer after the strokes of the scan at `at` changed.
    fn ink_changed(&mut self, at: usize) -> Response {
        self.changed();
        let scan = &self.scans[at];
        Response::SignbackInk {
            scan: scan.id,
            ink: scan.check.ink.as_ref().and_then(ink_view),
            edits: scan.strokes.len(),
            kept: self.kept,
        }
    }
}

impl Studio {
    /// What has to be looked at before saving and was not said to be, in
    /// words for people and for agents.
    fn not_looked_at(&self, yes: Accepted) -> Option<String> {
        let mut out = Vec::new();
        if !yes.findings && self.scans.iter().any(|s| s.check.has_tamper_findings()) {
            out.push(
                "Some pages have warnings about the printed content. Look at them and tick that \
                 you have checked them before saving (accept_findings)."
                    .to_owned(),
            );
        }
        let by_content = |s: &&ReviewScan| s.check.lined_up_by == LinedUpBy::Content;
        let weaker: Vec<String> = self
            .scans
            .iter()
            .filter(by_content)
            .map(|s| (s.check.page + 1).to_string())
            .collect();
        if !yes.weaker_check && !weaker.is_empty() {
            let pages = if weaker.len() == 1 { "Page" } else { "Pages" };
            let were = if weaker.len() == 1 { "was" } else { "were" };
            out.push(format!(
                "{pages} {} {were} lined up by the print, a weaker check than corner marks. \
                 Compare with the paper and tick that you did before saving \
                 (accept_weaker_check).",
                weaker.join(", ")
            ));
        }
        let ready = self.pdf.as_ref().map(|p| &p.ready);
        if !yes.signature_break
            && let Some(warning) = ready.and_then(|r| r.warning())
        {
            out.push(format!(
                "{warning} Tick that this is fine before saving (accept_signature_break)."
            ));
        }
        (!out.is_empty()).then(|| out.join(" "))
    }

    /// One to try a command on: it writes nothing down.
    fn copy(&self) -> Self {
        Self {
            reviews: Reviews::new(None),
            ..self.clone()
        }
    }

    /// The scans by number: page and strokes of the brush.
    fn scan_list(&self) -> BTreeMap<u32, (usize, usize)> {
        let scans = self.scans.iter();
        scans
            .map(|s| (s.id, (s.check.page + 1, s.strokes.len())))
            .collect()
    }

    /// What was done to `old`, in words, for a dry run.
    fn told(&self, old: &Self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(pdf) = &self.pdf
            && old.pdf.as_ref().is_none_or(|p| p.path != pdf.path)
        {
            out.push(format!("Open {} in the sign-back studio.", pdf.name));
        }
        let (was, now) = (old.scan_list(), self.scan_list());
        for (id, (page, strokes)) in &now {
            match was.get(id) {
                None => {
                    let mut text = format!("Add a scan of page {page} to the sign-back studio.");
                    let scan = self.scans.iter().find(|s| s.id == *id);
                    if scan.is_some_and(|s| s.check.lined_up_by == LinedUpBy::Content) {
                        text += " It is lined up by what is printed on the page, a weaker check \
                                 than corner marks.";
                    }
                    out.push(text);
                }
                Some((_, before)) if before < strokes => {
                    let n = strokes - before;
                    let strokes = if n == 1 { "stroke" } else { "strokes" };
                    out.push(format!(
                        "Clear ink from scan {id}, of page {page}, with {n} {strokes} of the brush."
                    ));
                }
                Some((_, before)) if before > strokes => out.push(format!(
                    "Bring back the ink that the last stroke of the brush cleared on scan {id}, of page {page}."
                )),
                Some(_) => {}
            }
        }
        for (id, (page, _)) in was.iter().filter(|(id, _)| !now.contains_key(id)) {
            out.push(format!(
                "Take scan {id}, of page {page}, out of the sign-back studio."
            ));
        }
        out
    }
}

/// A studio to try a command on, in place of `studio`.
pub(super) fn studio_to_try(studio: &SharedStudio) -> SharedStudio {
    Arc::new(Mutex::new(lock(studio).copy()))
}

/// What a command did to the studio `new`, which was a copy of `old`.
pub(super) fn studio_told(old: &SharedStudio, new: &SharedStudio) -> Vec<String> {
    lock(new).told(&lock(old))
}

/// The studio, shared with the jobs that run without the session.
pub(super) type SharedStudio = Arc<Mutex<Studio>>;

/// An empty studio, whose reviews are kept in `dir`.
pub(super) fn new_studio(dir: Option<PathBuf>) -> SharedStudio {
    Arc::new(Mutex::new(Studio {
        pdf: None,
        scans: Vec::new(),
        next: 0,
        refused: None,
        reviews: Reviews::new(dir),
        kept: false,
    }))
}

fn lock(studio: &SharedStudio) -> MutexGuard<'_, Studio> {
    // A job that panicked leaves the data as it was; carry on with it.
    studio
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl<H: Host> Session<H> {
    pub(super) fn signback_open_pdf(&mut self) -> Step {
        match self.host.pick_open(FileKind::Pdf) {
            Some(path) => self.open_for_review(path, None),
            None => Step::Reply(Response::Cancelled),
        }
    }

    /// Opens the signed PDF that was just saved, for the next round.
    pub(super) fn signback_next_round(&self) -> Result<Step> {
        let signed = lock(&self.studio).pdf()?.signed.clone();
        let path = signed.ok_or(
            "Save the signed PDF first. One that was saved before can be opened like an export.",
        )?;
        Ok(self.open_for_review(path, None))
    }

    /// The reviews kept on this PC.
    pub(super) fn signback_reviews(&self) -> Response {
        Response::SignbackReviews {
            reviews: lock(&self.studio).reviews.list(),
        }
    }

    /// Goes on with a kept review.
    pub(super) fn signback_open_review(&self, id: String) -> Result<Step> {
        let path = lock(&self.studio)
            .reviews
            .pdf_path(&id)
            .ok_or("That review is not there any more.")?;
        Ok(self.open_for_review(path, Some(id)))
    }

    pub(super) fn signback_drop_review(&self, id: &str) -> Result<Response> {
        {
            let st = lock(&self.studio);
            if st.pdf.as_ref().is_some_and(|p| p.sha256 == id) {
                return Err("This review is open. Remove its scans to delete it.".into());
            }
            st.reviews
                .forget(id)
                .map_err(|e| format!("The review could not be deleted: {}", e.kind()))?;
        }
        Ok(self.signback_reviews())
    }

    pub(super) fn signback_state(&self) -> Result<Response> {
        lock(&self.studio).view(0)
    }

    pub(super) fn signback_show_scan(&self, id: u32) -> Result<Response> {
        lock(&self.studio).show(id)
    }

    /// The scan refused last and page `page` (1-based), to match spots on.
    pub(super) fn signback_refused_scan(&self, page: Option<u32>) -> Result<Response> {
        let (bytes, scan, pages) = {
            let st = lock(&self.studio);
            let pdf = st.pdf()?;
            let scan = st.refused.clone().ok_or(
                "No scan was refused, so there is none to line up by hand. Add a scan first.",
            )?;
            (Arc::clone(&pdf.bytes), scan, pdf.pages.len())
        };
        let p = match page {
            Some(p) if p >= 1 && (p as usize) <= pages => p as usize - 1,
            None if pages == 1 => 0,
            None => return Err(format!("Say which page: page 1 to {pages}.")),
            Some(p) => return Err(format!("The PDF has no page {p}. Its pages: 1 to {pages}.")),
        };
        let exported = Exported::open(&bytes).map_err(|e| e.to_string())?;
        let (picture, (w, h)) =
            signback_core::scan::load_sized(&scan.bytes).map_err(|e| e.to_string())?;
        let page_png = exported
            .render(p, PAGE_PREVIEW_DPI)
            .map(|img| signback_core::scan::png(&img))
            .ok_or_else(|| format!("Page {} could not be drawn.", p + 1))?;
        let size = exported.page_box(p).map(|b| (b.width_mm(), b.height_mm()));
        let (page_width_mm, page_height_mm) = size.unwrap_or_default();
        Ok(Response::SignbackRefused {
            file_name: scan.name,
            scan_png: base64(&preview_png(&picture, SPOT_PREVIEW_WIDTH)),
            scan_width_px: w,
            scan_height_px: h,
            page: p + 1,
            page_png: base64(&page_png),
            page_width_mm,
            page_height_mm,
        })
    }

    /// Puts the PDF at `path` in the studio, with its kept review. `sha256`
    /// is what it has to be.
    fn open_for_review(&self, path: PathBuf, sha256: Option<String>) -> Step {
        let studio = Arc::clone(&self.studio);
        Step::Later(Box::new(move || {
            open_pdf(&studio, path, sha256.as_deref()).unwrap_or_else(Response::error)
        }))
    }

    pub(super) fn signback_add_scan(
        &mut self,
        page: Option<u32>,
        line_up: Option<LineUpBy>,
        again: bool,
        spots: Vec<ScanSpot>,
    ) -> Result<Step> {
        if !spots.is_empty() && line_up.is_some() {
            return Err("Give spots or line_up, not both: spots line the scan up by hand.".into());
        }
        let (reference, pages, refused) = {
            let st = lock(&self.studio);
            let pdf = st.pdf()?;
            if st.scans.len() >= MAX_SCANS {
                return Err(format!("The studio holds at most {MAX_SCANS} scans."));
            }
            let reference = Reference {
                bytes: Arc::clone(&pdf.bytes),
                ready: Arc::clone(&pdf.ready),
                sha256: pdf.sha256.clone(),
            };
            (reference, pdf.pages.len(), st.refused.clone())
        };
        let page = match page {
            None => None,
            Some(p) if p >= 1 && (p as usize) <= pages => Some(p as usize - 1),
            Some(p) => return Err(format!("The PDF has no page {p}. Its pages: 1 to {pages}.")),
        };
        let scan = if again {
            refused
                .ok_or("No scan was refused, so there is none to try again. Pick a scan instead.")?
        } else {
            let Some(path) = self.host.pick_open(FileKind::Scan) else {
                return Ok(Step::Reply(Response::Cancelled));
            };
            let bytes = read_limited(&path, MAX_SCAN_BYTES).map_err(|e| e.to_string())?;
            ScanFile {
                name: file_name(&path),
                bytes: Arc::new(bytes),
            }
        };
        let by = if spots.is_empty() {
            line_up.map_or(LineUp::Auto, Into::into)
        } else {
            if page.is_none() && pages > 1 {
                return Err(format!(
                    "Say which page the spots are on: page 1 to {pages}."
                ));
            }
            LineUp::Hand(spots.into_iter().map(Into::into).collect())
        };
        let studio = Arc::clone(&self.studio);
        Ok(Step::Later(Box::new(move || {
            match check_scan(&studio, &reference, &scan, (page, by)) {
                Ok(response) => response,
                Err((message, hint)) => {
                    let mut st = lock(&studio);
                    if st
                        .pdf
                        .as_ref()
                        .is_some_and(|p| p.sha256 == reference.sha256)
                    {
                        st.refused = hint.is_some().then_some(scan);
                    }
                    Response::Error {
                        message,
                        scan: hint,
                    }
                }
            }
        })))
    }

    pub(super) fn signback_erase(
        &mut self,
        id: u32,
        strokes: Vec<BrushStroke>,
    ) -> Result<Response> {
        if strokes.is_empty() || strokes.len() > MAX_STROKES {
            return Err("Send between 1 and 50 brush strokes.".into());
        }
        for s in &strokes {
            if s.points.is_empty() || s.points.len() > MAX_POINTS {
                return Err("A brush stroke needs between 1 and 5,000 points.".into());
            }
            if !BRUSH_MM.contains(&s.radius_mm) {
                return Err("The brush size is out of range.".into());
            }
            if s.points.iter().flatten().any(|v| !v.is_finite()) {
                return Err("A brush stroke has an invalid point.".into());
            }
        }
        let mut st = lock(&self.studio);
        let at = st.find(id)?;
        let scan = &mut st.scans[at];
        let ink = scan
            .check
            .ink
            .as_mut()
            .ok_or("This scan has no ink to clean up.")?;
        for s in &strokes {
            clear(ink, s);
        }
        scan.strokes.extend(strokes);
        Ok(st.ink_changed(at))
    }

    pub(super) fn signback_undo_erase(&mut self, id: u32) -> Result<Response> {
        let mut st = lock(&self.studio);
        let at = st.find(id)?;
        let scan = &mut st.scans[at];
        if scan.strokes.pop().is_none() {
            return Err("There is no brush stroke to take back.".into());
        }
        scan.redo_strokes();
        Ok(st.ink_changed(at))
    }

    pub(super) fn signback_remove_scan(&mut self, id: u32) -> Result<Response> {
        let mut st = lock(&self.studio);
        let at = st.find(id)?;
        st.scans.remove(at);
        st.changed();
        Ok(Response::Ok)
    }

    pub(super) fn signback_save(&mut self, accepted: Accepted) -> Result<Step> {
        let (pdf_bytes, pdf_sha, pdf_path, suggested, pages) = {
            let st = lock(&self.studio);
            let pdf = st.pdf()?;
            if st.scans.is_empty() {
                return Err("Add a scan of a signed page first.".into());
            }
            if let Some(message) = st.not_looked_at(accepted) {
                return Err(message);
            }
            let pages: Vec<SignedPage> = st
                .scans
                .iter()
                .filter_map(|s| {
                    let mut p = SignedPage::from_check(&s.check)?;
                    if p.ink.is_blank() {
                        return None;
                    }
                    p.ink_edits = s.strokes.len();
                    Some(p)
                })
                .collect();
            if pages.is_empty() {
                return Err("None of the scans has any ink left to merge.".into());
            }
            (
                Arc::clone(&pdf.bytes),
                pdf.sha256.clone(),
                pdf.path.clone(),
                signed_name(&pdf.name, pdf.ready.rounds.len() + 1),
                pages,
            )
        };
        let Some(path) = self.pick_save(FileKind::Pdf, &suggested) else {
            return Ok(Step::Reply(Response::Cancelled));
        };
        if same_file(&path, &pdf_path) {
            return Err(
                "Save the signed copy under a new name; the PDF you opened stays as it \
                        was."
                    .into(),
            );
        }
        let studio = Arc::clone(&self.studio);
        Ok(Step::Later(Box::new(move || {
            let signed = match signback_core::merge(&pdf_bytes, &pages) {
                Ok(s) => s,
                Err(e) => return Response::error(e.to_string()),
            };
            let verified = match signback_core::verify(&signed) {
                Ok(v) => v,
                Err(e) => return Response::error(format!("the signed PDF did not check out: {e}")),
            };
            if let Err(e) = write_atomic(&path, &signed) {
                return Response::error(format!("could not write the signed PDF: {e}"));
            }
            let mut st = lock(&studio);
            if let Some(pdf) = st.pdf.as_mut().filter(|p| p.sha256 == pdf_sha) {
                pdf.saved = true;
                pdf.signed = Some(path.clone());
                st.keep();
            }
            drop(st);
            Response::SignbackSaved {
                file_name: file_name(&path),
                original_bytes: pdf_bytes.len() as u64,
                signed_bytes: signed.len() as u64,
                record: record(&verified),
            }
        })))
    }

    pub(super) fn signback_verify(&mut self) -> Result<Response> {
        let Some(path) = self.host.pick_open(FileKind::Pdf) else {
            return Ok(Response::Cancelled);
        };
        let bytes = read_limited(&path, MAX_PDF_BYTES).map_err(|e| e.to_string())?;
        let verified = signback_core::verify(&bytes).map_err(|e| e.to_string())?;
        Ok(Response::SignbackVerified {
            file_name: file_name(&path),
            record: record(&verified),
        })
    }
}

fn open_pdf(studio: &SharedStudio, path: PathBuf, sha256: Option<&str>) -> Result<Response> {
    let bytes = read_limited(&path, MAX_PDF_BYTES).map_err(|e| match sha256 {
        Some(_) => MOVED.to_owned(),
        None => e.to_string(),
    })?;
    let found = signback_core::sha256_hex(&bytes);
    if sha256.is_some_and(|expected| expected != found) {
        return Err(MOVED.into());
    }
    let exported = Exported::open(&bytes).map_err(|e| e.to_string())?;
    let ready = Arc::new(signback_core::ready(&bytes).map_err(|e| e.to_string())?);
    let pages: PageSizes = (0..exported.page_count())
        .map(|p| {
            exported
                .page_box(p)
                .map_or((0.0, 0.0), |b| (b.width_mm(), b.height_mm()))
        })
        .collect();
    let mut st = lock(studio);
    let restored = st.reviews.restore(&found, pages.len());
    st.scans.clear();
    st.refused = None;
    st.pdf = Some(StudioPdf {
        name: file_name(&path),
        bytes: Arc::new(bytes),
        pages,
        sha256: found,
        ready,
        signed: None,
        saved: restored.as_ref().is_some_and(|r| r.saved),
        path,
    });
    let mut lost = 0;
    if let Some(review) = restored {
        lost = review.lost;
        for scan in review.scans {
            st.add(scan);
        }
    }
    // Notes where the PDF is now. With scans missing, the review stays as it
    // is until something changes.
    if lost == 0 {
        st.keep();
    } else {
        st.kept = true;
    }
    st.view(lost)
}

fn ink_view(ink: &Ink) -> Option<InkView> {
    if ink.is_blank() {
        return None;
    }
    Some(InkView {
        x_mm: ink.x_mm,
        y_mm: ink.y_mm,
        w_mm: ink.w_mm,
        h_mm: ink.h_mm,
        page_share: ink.page_share,
        png: base64(&ink.png()),
    })
}

/// The PDF a scan is checked against.
struct Reference {
    bytes: Arc<Vec<u8>>,
    ready: Arc<Ready>,
    sha256: String,
}

/// What may help with a scan that was refused with `e`.
fn hint(e: &SignbackError) -> Option<ScanHint> {
    // Pages that look alike need only which one it is.
    let (alike_pages, line_up, by_hand) = match e {
        SignbackError::Alike(pages) => (pages.iter().map(|p| p + 1).collect(), None, false),
        SignbackError::Marks(_) => (Vec::new(), Some(LineUpBy::Content), true),
        SignbackError::NoMatch(_) | SignbackError::Spots(_) => (Vec::new(), None, true),
        _ => return None,
    };
    Some(ScanHint {
        alike_pages,
        line_up,
        by_hand,
    })
}

fn check_scan(
    studio: &SharedStudio,
    pdf: &Reference,
    scan: &ScanFile,
    (page, by): (Option<usize>, LineUp),
) -> std::result::Result<Response, (String, Option<ScanHint>)> {
    let refused = |e: SignbackError| (e.to_string(), hint(&e));
    let exported = Exported::open(&pdf.bytes).map_err(refused)?;
    let rounds = &pdf.ready.rounds;
    let mut check =
        signback_core::check_signed(&exported, &pdf.bytes, rounds, &scan.bytes, page, by)
            .map_err(refused)?;
    let aligned_png = preview_png(&check.aligned, PREVIEW_WIDTH);
    // The straightened scan is large; only its preview is kept.
    check.aligned = Rgb::empty();
    let page_png = exported
        .render(check.page, PAGE_PREVIEW_DPI)
        .map(|img| signback_core::scan::png(&img))
        .unwrap_or_default();

    let mut st = lock(studio);
    if st.pdf.as_ref().map(|p| p.sha256.as_str()) != Some(pdf.sha256.as_str()) {
        let message = "A different PDF was opened while the scan was being checked.";
        return Err((message.into(), None));
    }
    if let Some(other) = st.scans.iter().find(|s| s.check.page == check.page) {
        let message = format!(
            "Page {} already has a scan ({}). Remove it first to use this one. If it is a copy \
             that somebody else signed, save the signed PDF and add it in the next round.",
            check.page + 1,
            other.name
        );
        return Err((message, None));
    }
    let id = st.add(ReviewScan {
        id: 0,
        name: scan.name.clone(),
        original: check.ink.clone(),
        check,
        strokes: Vec::new(),
        aligned_png,
        page_png,
    });
    st.refused = None;
    st.changed();
    st.show(id).map_err(|m| (m, None))
}

/// The pages signed in `rounds`, 1-based and in order.
fn signed_pages(rounds: &[Round]) -> Vec<usize> {
    let pages = rounds.iter().flat_map(|r| &r.pages).map(|p| p.page);
    pages.collect::<BTreeSet<_>>().into_iter().collect()
}

/// A name for the PDF `name` signed in `round`: `board-signed.pdf`, then
/// `board-signed-2.pdf`.
fn signed_name(name: &str, round: usize) -> String {
    const SIGNED: &str = "-signed";
    let stem = name.strip_suffix(".pdf").unwrap_or(name);
    if round == 1 {
        return format!("{stem}{SIGNED}.pdf");
    }
    let stem = match stem.rsplit_once('-') {
        Some((s, n)) if s.ends_with(SIGNED) && n.parse::<usize>().is_ok() => s,
        _ => stem,
    };
    let stem = stem.strip_suffix(SIGNED).unwrap_or(stem);
    format!("{stem}{SIGNED}-{round}.pdf")
}

fn record(v: &Verified) -> SignbackRecord {
    SignbackRecord {
        ok: v.ok(),
        original_intact: v.original_intact,
        original_readable: v.original_readable,
        rounds: v.rounds.len(),
        updates_after_original: v.updates_after_original,
        overlay_locked: v.overlay_locked,
        original_sha256: v.original_sha256.clone(),
        original_length: v.original_length,
        signed_sha256: v.signed_sha256.clone(),
        tool: v.tool.clone(),
        pages: v
            .pages()
            .map(|(round, p)| SignbackPageRecord {
                round,
                page: p.page,
                scan_sha256: p.scan_sha256.clone(),
                ink_sha256: p.ink_sha256.clone(),
                match_score: p.match_score,
                findings: p.findings,
                ink_edits: p.ink_edits,
                lined_up_by: p.lined_up_by.into(),
                spots_by_hand: p.spots_by_hand,
            })
            .collect(),
    }
}

/// The same file, also when written differently (case on Windows, `..`).
fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests {
    use super::signed_name;

    #[test]
    fn a_signed_copy_is_called_after_its_round() {
        assert_eq!(signed_name("board.pdf", 1), "board-signed.pdf");
        assert_eq!(signed_name("board-signed.pdf", 2), "board-signed-2.pdf");
        assert_eq!(signed_name("board-signed-2.pdf", 3), "board-signed-3.pdf");
        assert_eq!(signed_name("Q3-2026.pdf", 2), "Q3-2026-signed-2.pdf");
    }
}
