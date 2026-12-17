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

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use dgd_vault::{read_limited, write_atomic};
use signback_core::reference::MAX_PDF_BYTES;
use signback_core::scan::{MAX_SCAN_BYTES, preview_png};
use signback_core::{Check, Exported, Ink, SignedPage, Verified, raster::Rgb};

use super::{Host, Response, Result, Session, Step};
use crate::host::FileKind;
use crate::ipc::{BrushStroke, FindingView, InkView, ScanView, SignbackPageRecord, SignbackRecord};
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
/// Resolution the PDF page is drawn at for the preview.
const PAGE_PREVIEW_DPI: f64 = 80.0;

/// What the studio holds between requests.
#[derive(Default)]
pub(super) struct Studio {
    pdf: Option<StudioPdf>,
    scans: Vec<StudioScan>,
    next: u32,
}

struct StudioPdf {
    name: String,
    path: PathBuf,
    bytes: Arc<Vec<u8>>,
    pages: usize,
    sha256: String,
}

struct StudioScan {
    id: u32,
    name: String,
    check: Check,
    /// The ink as found, so strokes can be taken back.
    original: Option<Ink>,
    strokes: Vec<BrushStroke>,
}

/// The studio, shared with the jobs that run without the session.
pub(super) type SharedStudio = Arc<Mutex<Studio>>;

fn lock(studio: &SharedStudio) -> MutexGuard<'_, Studio> {
    // A job that panicked leaves the data as it was; carry on with it.
    studio
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl<H: Host> Session<H> {
    pub(super) fn signback_open_pdf(&mut self) -> Result<Response> {
        let Some(path) = self.host.pick_open(FileKind::Pdf) else {
            return Ok(Response::Cancelled);
        };
        let bytes = read_limited(&path, MAX_PDF_BYTES).map_err(|e| e.to_string())?;
        let exported = Exported::open(&bytes).map_err(|e| e.to_string())?;
        if signback_core::verify(&bytes).is_ok() {
            return Err(
                "This PDF already carries a sign-back record. Open the PDF as it was \
                        exported, before signing."
                    .into(),
            );
        }
        let pdf = StudioPdf {
            name: file_name(&path),
            pages: exported.page_count(),
            sha256: signback_core::sha256_hex(&bytes),
            bytes: Arc::new(bytes),
            path,
        };
        let r = Response::SignbackPdf {
            file_name: pdf.name.clone(),
            pages: pdf.pages,
            size_bytes: pdf.bytes.len() as u64,
            sha256: pdf.sha256.clone(),
        };
        let mut st = lock(&self.studio);
        st.scans.clear();
        st.pdf = Some(pdf);
        Ok(r)
    }

    pub(super) fn signback_add_scan(&mut self, page: Option<u32>) -> Result<Step> {
        let (pdf_bytes, pdf_sha, pages) = {
            let st = lock(&self.studio);
            let pdf = st.pdf.as_ref().ok_or("Open the exported PDF first.")?;
            if st.scans.len() >= MAX_SCANS {
                return Err(format!("The studio holds at most {MAX_SCANS} scans."));
            }
            (Arc::clone(&pdf.bytes), pdf.sha256.clone(), pdf.pages)
        };
        let page = match page {
            None => None,
            Some(p) if p >= 1 && (p as usize) <= pages => Some(p as usize - 1),
            Some(p) => return Err(format!("The PDF has no page {p}.")),
        };
        let Some(path) = self.host.pick_open(FileKind::Scan) else {
            return Ok(Step::Reply(Response::Cancelled));
        };
        let name = file_name(&path);
        let scan = read_limited(&path, MAX_SCAN_BYTES).map_err(|e| e.to_string())?;
        let studio = Arc::clone(&self.studio);
        Ok(Step::Later(Box::new(move || {
            match check_scan(&studio, &pdf_bytes, &pdf_sha, &scan, page, name) {
                Ok(r) => r,
                Err(e) => Response::error(e),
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
        let scan = find(&mut st, id)?;
        let ink = scan
            .check
            .ink
            .as_mut()
            .ok_or("This scan has no ink to clean up.")?;
        for s in &strokes {
            apply(ink, s);
        }
        scan.strokes.extend(strokes);
        Ok(ink_response(scan))
    }

    pub(super) fn signback_undo_erase(&mut self, id: u32) -> Result<Response> {
        let mut st = lock(&self.studio);
        let scan = find(&mut st, id)?;
        if scan.strokes.pop().is_none() {
            return Err("There is no brush stroke to take back.".into());
        }
        let mut ink = scan.original.clone();
        if let Some(ink) = ink.as_mut() {
            for s in &scan.strokes {
                apply(ink, s);
            }
        }
        scan.check.ink = ink;
        Ok(ink_response(scan))
    }

    pub(super) fn signback_remove_scan(&mut self, id: u32) -> Result<Response> {
        let mut st = lock(&self.studio);
        let before = st.scans.len();
        st.scans.retain(|s| s.id != id);
        if st.scans.len() == before {
            return Err("That scan is no longer in the studio.".into());
        }
        Ok(Response::Ok)
    }

    pub(super) fn signback_save(&mut self, accept_findings: bool) -> Result<Step> {
        let (pdf_bytes, pdf_path, suggested, pages) = {
            let st = lock(&self.studio);
            let pdf = st.pdf.as_ref().ok_or("Open the exported PDF first.")?;
            if st.scans.is_empty() {
                return Err("Add a scan of a signed page first.".into());
            }
            if !accept_findings && st.scans.iter().any(|s| s.check.has_tamper_findings()) {
                return Err(
                    "Some pages have warnings about the printed content. Look at \
                            them and tick that you have checked them before saving."
                        .into(),
                );
            }
            let mut pages: Vec<SignedPage> = st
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
            pages.sort_by_key(|p| p.page);
            if pages.is_empty() {
                return Err("None of the scans has any ink left to merge.".into());
            }
            let stem = pdf.name.strip_suffix(".pdf").unwrap_or(&pdf.name);
            (
                Arc::clone(&pdf.bytes),
                pdf.path.clone(),
                format!("{stem}-signed.pdf"),
                pages,
            )
        };
        let Some(path) = self.host.pick_save(FileKind::Pdf, &suggested) else {
            return Ok(Step::Reply(Response::Cancelled));
        };
        if same_file(&path, &pdf_path) {
            return Err(
                "Save the signed copy under a new name; the exported PDF stays as it \
                        was."
                    .into(),
            );
        }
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

fn find(st: &mut Studio, id: u32) -> Result<&mut StudioScan> {
    st.scans
        .iter_mut()
        .find(|s| s.id == id)
        .ok_or_else(|| "That scan is no longer in the studio.".to_owned())
}

/// Clears the ink under one stroke, filling gaps between far-apart points.
fn apply(ink: &mut Ink, s: &BrushStroke) {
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

fn ink_response(scan: &StudioScan) -> Response {
    Response::SignbackInk {
        scan: scan.id,
        ink: scan.check.ink.as_ref().and_then(ink_view),
        edits: scan.strokes.len(),
    }
}

fn check_scan(
    studio: &SharedStudio,
    pdf_bytes: &[u8],
    pdf_sha: &str,
    scan: &[u8],
    page: Option<usize>,
    name: String,
) -> Result<Response> {
    let exported = Exported::open(pdf_bytes).map_err(|e| e.to_string())?;
    let mut check = signback_core::check_with(&exported, scan, page).map_err(|e| e.to_string())?;
    let aligned_png = base64(&preview_png(&check.aligned, PREVIEW_WIDTH));
    // The straightened scan is large; only its preview is kept.
    check.aligned = Rgb::new(0, 0);
    let page_png = exported
        .render(check.page, PAGE_PREVIEW_DPI)
        .map(|img| base64(&signback_core::scan::png(&img)))
        .unwrap_or_default();
    let pb = exported
        .page_box(check.page)
        .ok_or("the page vanished from the PDF")?;

    let mut st = lock(studio);
    if st.pdf.as_ref().map(|p| p.sha256.as_str()) != Some(pdf_sha) {
        return Err("A different PDF was opened while the scan was being checked.".into());
    }
    if let Some(other) = st.scans.iter().find(|s| s.check.page == check.page) {
        return Err(format!(
            "Page {} already has a scan ({}). Remove it first to use this one.",
            check.page + 1,
            other.name
        ));
    }
    st.next += 1;
    let id = st.next;
    let view = ScanView {
        scan: id,
        file_name: name.clone(),
        page: check.page + 1,
        page_width_mm: pb.width_mm(),
        page_height_mm: pb.height_mm(),
        quarter_turns: check.quarter_turns,
        marks_found: check.marks_found,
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
        ink: check.ink.as_ref().and_then(ink_view),
        edits: 0,
        aligned_png,
        page_png,
    };
    st.scans.push(StudioScan {
        id,
        name,
        original: check.ink.clone(),
        check,
        strokes: Vec::new(),
    });
    Ok(Response::SignbackScan(view))
}

fn record(v: &Verified) -> SignbackRecord {
    SignbackRecord {
        ok: v.ok(),
        original_intact: v.original_intact,
        original_readable: v.original_readable,
        updates_after_original: v.updates_after_original,
        overlay_locked: v.overlay_locked,
        original_sha256: v.original_sha256.clone(),
        original_length: v.original_length,
        signed_sha256: v.signed_sha256.clone(),
        tool: v.tool.clone(),
        pages: v
            .pages
            .iter()
            .map(|p| SignbackPageRecord {
                page: p.page,
                scan_sha256: p.scan_sha256.clone(),
                ink_sha256: p.ink_sha256.clone(),
                match_score: p.match_score,
                findings: p.findings,
                ink_edits: p.ink_edits,
            })
            .collect(),
    }
}

/// The same file, also when written differently (case on Windows, `..`).
fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}
