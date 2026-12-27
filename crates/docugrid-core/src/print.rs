//! Printing from the app (Phase MD): the pages of the PDF that the export
//! would make, ready for a printer, so paper and PDF are the same.
//!
//! The printer itself belongs to the window the app runs in (a [`Printer`]
//! from [`crate::Host::choose_printer`]). What is the same on every system
//! is here, so it can be tested anywhere: which pages to print in which
//! order, where each goes on the paper, and the page drawn as a picture.

use signback_core::Exported;

/// The most pixels a page is drawn with: an A3 page at 300 dpi has about
/// 17 million, 70 MB as a picture.
pub const MAX_PIXELS: f64 = 36_000_000.0;
/// The finest a page is drawn: more makes the picture larger, not the
/// print better.
pub const MAX_DPI: f64 = 300.0;
/// The coarsest a page is drawn, whatever its size.
pub const MIN_DPI: f64 = 72.0;
/// The most pages and copies a dialog is offered.
pub const MAX_DIALOG_PAGES: u32 = 9_999;
pub const MAX_COPIES: u32 = 99;

/// What the print dialog starts with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintAsk {
    /// The document or group: the job's name in the printer's queue.
    pub title: String,
}

/// What the user chose in the print dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageChoice {
    /// Pages from and to, counted from 1, both included. Empty for all.
    pub ranges: Vec<(u32, u32)>,
    /// How many of each page.
    pub copies: u32,
    /// Whole copies one after another (1 2 3, 1 2 3), rather than each page
    /// so many times (1 1, 2 2, 3 3).
    pub collate: bool,
}

impl Default for PageChoice {
    fn default() -> Self {
        Self {
            ranges: Vec::new(),
            copies: 1,
            collate: true,
        }
    }
}

/// A page to print, and how many times in a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    /// The page, counted from 0.
    pub page: usize,
    pub times: u32,
}

/// The pages to print, in order, and what to say about pages asked for
/// that the PDF doesn't have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    pub runs: Vec<Run>,
    pub note: Option<String>,
}

impl Order {
    /// Sheets of paper, one side each.
    #[must_use]
    pub fn sheets(&self) -> u64 {
        self.runs.iter().map(|r| u64::from(r.times)).sum()
    }
}

/// The pages of `choice` in a PDF of `count` pages, in the order to print
/// them. With copies collated each copy is printed whole before the next;
/// otherwise each page comes so many times in a row, drawn once.
#[must_use]
pub fn print_order(choice: &PageChoice, count: usize) -> Order {
    let last = u32::try_from(count).unwrap_or(u32::MAX);
    let mut pages: Vec<usize> = Vec::new();
    let mut past_end = false;
    if choice.ranges.is_empty() {
        pages.extend(0..count);
    }
    for &(from, to) in &choice.ranges {
        let (from, to) = (from.max(1), to.max(from.max(1)));
        if to > last {
            past_end = true;
        }
        let to = to.min(last);
        if from > to {
            continue;
        }
        for page in from..=to {
            pages.push(page as usize - 1);
        }
    }
    let copies = choice.copies.clamp(1, MAX_COPIES);
    let runs = if choice.collate && copies > 1 {
        let one: Vec<Run> = pages.iter().map(|&page| Run { page, times: 1 }).collect();
        (0..copies).flat_map(|_| one.iter().copied()).collect()
    } else {
        pages
            .iter()
            .map(|&page| Run {
                page,
                times: copies,
            })
            .collect()
    };
    let note = past_end.then(|| {
        let pages = if count == 1 { "page" } else { "pages" };
        format!("It has {count} {pages}; those after the last weren't printed.")
    });
    Order { runs, note }
}

/// Where a page goes on the paper, in millimetres from the paper's top left
/// corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A page of `page` millimetres on paper of `paper` (both width, height):
/// at its own size when it fits, else made smaller to fit; in the middle.
/// A page the size of the paper covers it, so what the PDF has near the
/// edge is where the printer can't print, as with "actual size" in a PDF
/// reader.
#[must_use]
pub fn place(page: (f64, f64), paper: (f64, f64)) -> Place {
    let (pw, ph) = (page.0.max(1.0), page.1.max(1.0));
    // A tenth of a millimetre either way is the same size.
    let scale = (paper.0 / pw).min(paper.1 / ph).min(1.0);
    let scale = if scale > 0.999 { 1.0 } else { scale };
    let (width, height) = (pw * scale, ph * scale);
    Place {
        x: (paper.0 - width) / 2.0,
        y: (paper.1 - height) / 2.0,
        width,
        height,
    }
}

/// Whether a page is wider than it is high, to turn the paper for it.
#[must_use]
pub fn is_landscape(page: (f64, f64)) -> bool {
    page.0 > page.1 + 0.5
}

/// How fine to draw a page of `page` millimetres for a printer of
/// `device_dpi`: as fine as the printer up to [`MAX_DPI`], and coarser for a
/// page so large that the picture would pass [`MAX_PIXELS`].
#[must_use]
pub fn draw_dpi(device_dpi: u32, page: (f64, f64)) -> f64 {
    let dpi = f64::from(device_dpi).clamp(MIN_DPI, MAX_DPI);
    let inches = (page.0 / 25.4) * (page.1 / 25.4);
    if inches <= 0.0 {
        return dpi;
    }
    let most = (MAX_PIXELS / inches).sqrt();
    dpi.min(most).max(MIN_DPI)
}

/// A page drawn for a printer: rows from the top, 4 bytes a pixel in the
/// order blue, green, red, unused, as a 32-bit Windows bitmap has them.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub bgrx: Vec<u8>,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picture({}x{})", self.width, self.height)
    }
}

/// The pages of a PDF made to be printed.
pub struct PrintPages {
    pdf: Exported,
}

impl std::fmt::Debug for PrintPages {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PrintPages({})", self.count())
    }
}

impl PrintPages {
    /// Opens the PDF the export made.
    ///
    /// # Errors
    /// A message for the user when the PDF can't be read.
    pub fn open(pdf: &[u8]) -> Result<Self, String> {
        let pdf = Exported::open(pdf).map_err(|e| format!("The pages could not be drawn: {e}"))?;
        Ok(Self { pdf })
    }

    #[must_use]
    pub fn count(&self) -> usize {
        self.pdf.page_count()
    }

    /// Width and height of page `index` (from 0), in millimetres.
    #[must_use]
    pub fn size_mm(&self, index: usize) -> Option<(f64, f64)> {
        self.pdf
            .page_box(index)
            .map(|b| (b.width_mm(), b.height_mm()))
    }

    /// Page `index` (from 0) drawn at `dpi` on white.
    #[must_use]
    pub fn draw(&self, index: usize, dpi: f64) -> Option<Picture> {
        let (width, height, mut bytes) = self.pdf.render_rgba(index, dpi)?;
        for px in bytes.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        Some(Picture {
            width,
            height,
            bgrx: bytes,
        })
    }
}

/// A printer the user chose in the dialog, with their pages and copies.
/// It is used once, away from the window, while the user goes on working.
pub trait Printer: Send {
    /// The printer's name, to tell the user where the pages went.
    fn name(&self) -> String;
    /// The pages and copies chosen.
    fn choice(&self) -> PageChoice;
    /// Prints the runs of `order`, each page of `pages` drawn once a run.
    ///
    /// # Errors
    /// A message for the user when printing stopped; what was sent to the
    /// printer is taken back.
    fn print(self: Box<Self>, pages: &PrintPages, order: &Order) -> Result<(), String>;
}

/// What a window without printers answers.
pub const NO_PRINTER: &str = "There is no printer here: printing works in the DocuGrid app on Windows. Export a PDF instead.";

#[cfg(test)]
mod tests {
    use super::*;

    fn pages(order: &Order) -> Vec<(usize, u32)> {
        order.runs.iter().map(|r| (r.page, r.times)).collect()
    }

    #[test]
    fn all_pages_once() {
        let o = print_order(&PageChoice::default(), 3);
        assert_eq!(pages(&o), [(0, 1), (1, 1), (2, 1)]);
        assert_eq!(o.note, None);
        assert_eq!(o.sheets(), 3);
    }

    #[test]
    fn ranges_past_the_end_are_cut_and_said() {
        let choice = PageChoice {
            ranges: vec![(2, 3), (5, 9)],
            ..PageChoice::default()
        };
        let o = print_order(&choice, 6);
        assert_eq!(pages(&o), [(1, 1), (2, 1), (4, 1), (5, 1)]);
        assert!(o.note.is_some_and(|n| n.contains("6 pages")));
        let o = print_order(&choice, 1);
        assert!(o.runs.is_empty());
    }

    #[test]
    fn copies_collated_or_not() {
        let mut choice = PageChoice {
            ranges: vec![(1, 2)],
            copies: 2,
            collate: true,
        };
        assert_eq!(
            pages(&print_order(&choice, 5)),
            [(0, 1), (1, 1), (0, 1), (1, 1)]
        );
        choice.collate = false;
        let o = print_order(&choice, 5);
        assert_eq!(pages(&o), [(0, 2), (1, 2)]);
        assert_eq!(o.sheets(), 4);
        choice.copies = 1_000;
        assert_eq!(print_order(&choice, 5).runs[0].times, MAX_COPIES);
    }

    #[test]
    fn a_page_goes_on_the_paper() {
        let a4 = (210.0, 297.0);
        assert_eq!(
            place(a4, a4),
            Place {
                x: 0.0,
                y: 0.0,
                width: 210.0,
                height: 297.0
            }
        );
        let a5 = place((148.0, 210.0), a4);
        assert!((a5.x - 31.0).abs() < 1e-9 && (a5.y - 43.5).abs() < 1e-9 && a5.width == 148.0);
        let a3 = place((297.0, 420.0), a4);
        assert!((a3.width - 210.0).abs() < 1e-9 && a3.x.abs() < 1e-9);
        let letter_on_a4 = place((215.9, 279.4), a4);
        assert!(letter_on_a4.width <= 210.0 + 1e-9 && letter_on_a4.y > 0.0);
        assert!(is_landscape((297.0, 210.0)) && !is_landscape(a4));
    }

    #[test]
    fn large_pages_are_drawn_coarser() {
        assert_eq!(draw_dpi(600, (210.0, 297.0)), 300.0);
        assert_eq!(draw_dpi(150, (210.0, 297.0)), 150.0);
        let a0 = draw_dpi(600, (841.0, 1189.0));
        let px = (841.0 / 25.4 * a0) * (1189.0 / 25.4 * a0);
        assert!(px <= MAX_PIXELS + 1.0 && a0 < 300.0);
    }
}
