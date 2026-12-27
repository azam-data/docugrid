//! Printing on Windows (Phase MD): Windows' own print dialog for the
//! printer, pages and copies, then each page of the PDF the export makes,
//! drawn as a picture on the printer.
//!
//! The dialog runs on a thread of its own with COM, as Windows asks, owned
//! by the main window. Printing runs later, away from the window, with the
//! device context the dialog gave ([`Chosen`]).
//!
//! Each page is printed at its own size when the paper is as large, in the
//! middle of the sheet, and made smaller to fit when it is larger. The paper
//! is turned for each page that is wider than it is high. What to print and
//! where are worked out in `docugrid_core::print`, which is tested on every
//! system; only the calls to Windows are here.

/// The print dialog, owned by the window `owner` (its handle). `None` when
/// the user cancels.
#[cfg(windows)]
pub use win::choose;

#[cfg(windows)]
#[allow(unsafe_code)]
mod win {
    use std::ffi::c_void;
    use std::ptr;

    use docugrid_core::print::{
        MAX_COPIES, MAX_DIALOG_PAGES, Order, PageChoice, Picture, PrintAsk, PrintPages, Printer,
        draw_dpi, is_landscape, place,
    };
    use windows_sys::Win32::Foundation::{GlobalFree, HGLOBAL, HWND, S_OK};
    use windows_sys::Win32::Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, DEVMODEW, DIB_RGB_COLORS, DeleteDC, GET_DEVICE_CAPS_INDEX,
        GetDeviceCaps, HDC, LOGPIXELSX, LOGPIXELSY, PHYSICALHEIGHT, PHYSICALOFFSETX,
        PHYSICALOFFSETY, PHYSICALWIDTH, ResetDCW, SRCCOPY, StretchDIBits,
    };
    use windows_sys::Win32::Storage::Xps::{
        AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage,
    };
    use windows_sys::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize,
    };
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    use windows_sys::Win32::UI::Controls::Dialogs::{
        DEVNAMES, PD_COLLATE, PD_NOCURRENTPAGE, PD_NOSELECTION, PD_PAGENUMS, PD_RESULT_PRINT,
        PD_RETURNDC, PRINTDLGEXW, PRINTPAGERANGE, PrintDlgExW, START_PAGE_GENERAL,
    };

    /// Ranges the dialog may give, as "1-3, 7, 9-12".
    const MAX_RANGES: usize = 32;
    /// `DEVMODEW::dmOrientation`'s values and the bit that says it is set.
    const PORTRAIT: i16 = 1;
    const LANDSCAPE: i16 = 2;
    const DM_ORIENTATION: u32 = 0x0000_0001;
    /// `BITMAPINFOHEADER::biCompression` for plain pixels.
    const BI_RGB: u32 = 0;

    pub fn choose(owner: isize, ask: &PrintAsk) -> Result<Option<Box<dyn Printer>>, String> {
        let title = ask.title.clone();
        let shown = std::thread::Builder::new()
            .name("print dialog".into())
            .spawn(move || dialog(owner, title))
            .map_err(|_| "The print dialog could not be opened.".to_owned())?;
        shown
            .join()
            .map_err(|_| "The print dialog stopped unexpectedly.".to_owned())?
    }

    /// What COM needs on the dialog's thread, undone when it ends.
    struct Com;

    impl Com {
        fn start() -> Self {
            // SAFETY: called once on this new thread, undone by `drop` on
            // the same thread; a thread that already has COM is fine too.
            unsafe {
                CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as _);
            }
            Self
        }
    }

    impl Drop for Com {
        fn drop(&mut self) {
            // SAFETY: matches `CoInitializeEx` in `start`.
            unsafe { CoUninitialize() };
        }
    }

    fn dialog(owner: isize, title: String) -> Result<Option<Box<dyn Printer>>, String> {
        let _com = Com::start();
        let mut ranges = [PRINTPAGERANGE {
            nFromPage: 0,
            nToPage: 0,
        }; MAX_RANGES];
        // SAFETY: a plain C struct of numbers and pointers, all of which may
        // be zero or null before the fields below are set.
        let mut pd: PRINTDLGEXW = unsafe { std::mem::zeroed() };
        pd.lStructSize = u32::try_from(std::mem::size_of::<PRINTDLGEXW>()).unwrap_or(0);
        pd.hwndOwner = owner as HWND;
        pd.Flags = PD_RETURNDC | PD_NOSELECTION | PD_NOCURRENTPAGE | PD_COLLATE;
        pd.nMaxPageRanges = MAX_RANGES as u32;
        pd.lpPageRanges = ranges.as_mut_ptr();
        pd.nMinPage = 1;
        pd.nMaxPage = MAX_DIALOG_PAGES;
        pd.nCopies = 1;
        pd.nStartPage = START_PAGE_GENERAL;
        // SAFETY: `pd` is filled in as the call asks, and `ranges` outlives
        // it. What the dialog hands back is owned by `Chosen` from here on,
        // or freed below.
        let hr = unsafe { PrintDlgExW(&mut pd) };
        let mut chosen = Chosen {
            dc: pd.hDC,
            dev_mode: pd.hDevMode,
            dev_names: pd.hDevNames,
            name: String::new(),
            title,
            choice: PageChoice::default(),
        };
        if hr != S_OK {
            return Err(format!(
                "The print dialog could not be opened (Windows error {:#010x}). Check that a printer is installed.",
                hr as u32
            ));
        }
        if pd.dwResultAction != PD_RESULT_PRINT {
            return Ok(None);
        }
        if chosen.dc.is_null() {
            return Err("Windows gave no way to draw on that printer.".into());
        }
        let picked = usize::try_from(pd.nPageRanges).unwrap_or(0).min(MAX_RANGES);
        chosen.choice = PageChoice {
            ranges: if pd.Flags & PD_PAGENUMS != 0 {
                ranges[..picked]
                    .iter()
                    .map(|r| (r.nFromPage, r.nToPage))
                    .collect()
            } else {
                Vec::new()
            },
            copies: pd.nCopies.clamp(1, MAX_COPIES),
            collate: pd.Flags & PD_COLLATE != 0,
        };
        chosen.name = chosen.printer_name();
        Ok(Some(Box::new(chosen)))
    }

    /// A printer chosen in the dialog: its device context and settings.
    struct Chosen {
        dc: HDC,
        dev_mode: HGLOBAL,
        dev_names: HGLOBAL,
        name: String,
        title: String,
        choice: PageChoice,
    }

    impl std::fmt::Debug for Chosen {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "Chosen({})", self.name)
        }
    }

    // SAFETY: the device context and the two blocks of memory are used by
    // one thread at a time: the dialog's, then the one that prints.
    unsafe impl Send for Chosen {}

    impl Drop for Chosen {
        fn drop(&mut self) {
            // SAFETY: each was given by the dialog for this program to free,
            // and is freed once.
            unsafe {
                if !self.dc.is_null() {
                    DeleteDC(self.dc);
                }
                if !self.dev_mode.is_null() {
                    GlobalFree(self.dev_mode);
                }
                if !self.dev_names.is_null() {
                    GlobalFree(self.dev_names);
                }
            }
        }
    }

    /// Sizes of the paper in the printer's pixels.
    struct Paper {
        width: i32,
        height: i32,
        /// Where the printer can start to print, from the paper's edge.
        left: i32,
        top: i32,
        dpi_x: i32,
        dpi_y: i32,
    }

    impl Paper {
        fn mm(&self) -> (f64, f64) {
            (
                f64::from(self.width) / f64::from(self.dpi_x) * 25.4,
                f64::from(self.height) / f64::from(self.dpi_y) * 25.4,
            )
        }
    }

    impl Chosen {
        fn printer_name(&self) -> String {
            if self.dev_names.is_null() {
                return "the printer".into();
            }
            // SAFETY: the dialog's DEVNAMES block: the offsets count UTF-16
            // units from its start to strings ending with a 0, inside it.
            unsafe {
                let base = GlobalLock(self.dev_names).cast::<u16>();
                if base.is_null() {
                    return "the printer".into();
                }
                let names = &*base.cast::<DEVNAMES>();
                let start = base.add(usize::from(names.wDeviceOffset));
                let mut len = 0;
                while *start.add(len) != 0 && len < 512 {
                    len += 1;
                }
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(start, len));
                GlobalUnlock(self.dev_names);
                name
            }
        }

        fn paper(&self) -> Option<Paper> {
            // SAFETY: a valid printer device context.
            let caps = |what: GET_DEVICE_CAPS_INDEX| unsafe { GetDeviceCaps(self.dc, what as i32) };
            let paper = Paper {
                width: caps(PHYSICALWIDTH),
                height: caps(PHYSICALHEIGHT),
                left: caps(PHYSICALOFFSETX),
                top: caps(PHYSICALOFFSETY),
                dpi_x: caps(LOGPIXELSX),
                dpi_y: caps(LOGPIXELSY),
            };
            (paper.width > 0 && paper.height > 0 && paper.dpi_x > 0 && paper.dpi_y > 0)
                .then_some(paper)
        }

        /// Turns the paper for the next page, between pages only.
        fn turn(&self, landscape: bool) {
            if self.dev_mode.is_null() {
                return;
            }
            let wanted = if landscape { LANDSCAPE } else { PORTRAIT };
            // SAFETY: the dialog's DEVMODEW block for this printer, the
            // driver's own bytes after it included; changed in place and
            // given back to the same device context, outside a page.
            unsafe {
                let mode = GlobalLock(self.dev_mode).cast::<DEVMODEW>();
                if mode.is_null() {
                    return;
                }
                let now = (*mode).Anonymous1.Anonymous1.dmOrientation;
                if now != wanted {
                    (*mode).Anonymous1.Anonymous1.dmOrientation = wanted;
                    (*mode).dmFields |= DM_ORIENTATION;
                    ResetDCW(self.dc, mode);
                }
                GlobalUnlock(self.dev_mode);
            }
        }

        /// Draws `picture` of a page of `size_mm` on the sheet.
        fn draw(&self, picture: &Picture, size_mm: (f64, f64), paper: &Paper) -> bool {
            let at = place(size_mm, paper.mm());
            let px = |mm: f64, dpi: i32| (mm / 25.4 * f64::from(dpi)).round() as i32;
            // The device's (0, 0) is where it can start to print.
            let x = px(at.x, paper.dpi_x) - paper.left;
            let y = px(at.y, paper.dpi_y) - paper.top;
            let (w, h) = (px(at.width, paper.dpi_x), px(at.height, paper.dpi_y));
            let (Ok(pw), Ok(ph)) = (i32::try_from(picture.width), i32::try_from(picture.height))
            else {
                return false;
            };
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: u32::try_from(std::mem::size_of::<BITMAPINFOHEADER>()).unwrap_or(0),
                    biWidth: pw,
                    // From the top.
                    biHeight: -ph,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB as _,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                // SAFETY: no colour table for 32-bit pixels.
                bmiColors: unsafe { std::mem::zeroed() },
            };
            // SAFETY: `picture.bgrx` holds `pw` × `ph` pixels of 4 bytes,
            // rows from the top as the negative height says.
            let lines = unsafe {
                StretchDIBits(
                    self.dc,
                    x,
                    y,
                    w,
                    h,
                    0,
                    0,
                    pw,
                    ph,
                    picture.bgrx.as_ptr().cast::<c_void>(),
                    &info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                )
            };
            lines > 0
        }

        fn pages(&self, pages: &PrintPages, order: &Order) -> Result<(), String> {
            for run in &order.runs {
                let number = run.page + 1;
                let size = pages
                    .size_mm(run.page)
                    .ok_or_else(|| format!("Page {number} is not in the PDF."))?;
                self.turn(is_landscape(size));
                let paper = self
                    .paper()
                    .ok_or("The printer did not say how large its paper is.")?;
                let dpi = draw_dpi(paper.dpi_x.max(paper.dpi_y).unsigned_abs(), size);
                let picture = pages
                    .draw(run.page, dpi)
                    .ok_or_else(|| format!("Page {number} could not be drawn."))?;
                for _ in 0..run.times {
                    // SAFETY: a valid device context with a document started.
                    if unsafe { StartPage(self.dc) } <= 0 {
                        return Err("The printer did not take a new page.".into());
                    }
                    let drawn = self.draw(&picture, size, &paper);
                    // SAFETY: as above, with the page started.
                    let ended = unsafe { EndPage(self.dc) } > 0;
                    if !drawn {
                        return Err(format!("Page {number} could not be sent to the printer."));
                    }
                    if !ended {
                        return Err("The printer stopped taking pages.".into());
                    }
                }
            }
            Ok(())
        }
    }

    impl Printer for Chosen {
        fn name(&self) -> String {
            self.name.clone()
        }

        fn choice(&self) -> PageChoice {
            self.choice.clone()
        }

        fn print(self: Box<Self>, pages: &PrintPages, order: &Order) -> Result<(), String> {
            let name: Vec<u16> = self.title.encode_utf16().chain(Some(0)).collect();
            let info = DOCINFOW {
                cbSize: i32::try_from(std::mem::size_of::<DOCINFOW>()).unwrap_or(0),
                lpszDocName: name.as_ptr(),
                lpszOutput: ptr::null(),
                lpszDatatype: ptr::null(),
                fwType: 0,
            };
            // SAFETY: a valid device context; `name` outlives the call.
            if unsafe { StartDocW(self.dc, &info) } <= 0 {
                return Err(format!("{} did not take the document.", self.name));
            }
            match self.pages(pages, order) {
                Ok(()) => {
                    // SAFETY: the document started above.
                    if unsafe { EndDoc(self.dc) } <= 0 {
                        return Err(format!("{} did not finish the document.", self.name));
                    }
                    Ok(())
                }
                Err(e) => {
                    // SAFETY: the document started above; nothing more is
                    // printed.
                    unsafe { AbortDoc(self.dc) };
                    Err(format!("{e} Nothing more was printed."))
                }
            }
        }
    }
}
