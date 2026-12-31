//! `signback`: DocuGrid Smart Sign-Back from the command line.
//!
//! ```text
//! signback check  <file.pdf> <scan.png|jpg> [--page N] [--line-up marks|content] [--spots S] [--ink ink.png] [--aligned aligned.png] [--json]
//! signback merge  <file.pdf> <scan>[:N]... -o <signed.pdf> [--line-up marks|content] [--spots S] [--allow-findings]
//!                 [--allow-weaker-check] [--allow-signature-break]
//! signback verify <signed.pdf> [--json]
//! ```

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use signback_core::{Check, Exported, LineUp, LinedUpBy, SignedPage, Spot, Verified};

const USAGE: &str = "\
DocuGrid sign-back

  signback check  <file.pdf> <scan> [--page N] [--line-up marks|content]
                  [--spots S] [--ink ink.png] [--aligned aligned.png] [--json]
      Lines a scan or photo (PNG or JPEG) of a printed page up with the PDF, and
      reports the ink and any changes to the printed content. A DocuGrid export
      is lined up by its corner marks, any other PDF by what is printed on the
      page, which is a weaker check. --line-up picks one.
      --spots lines up by hand a page that can't be lined up by itself: 3 or 4
      places found on both, each as page x,y in mm from the page's top-left
      corner, =, and scan x,y in pixels of the picture, with spaces between:
      --spots \"20,25=260,310 190,25=2470,300 20,270=250,3520\". The print
      still has to agree with them. With more than one page, give --page.

  signback merge  <file.pdf> <scan>[:N] [<scan>[:N] ...] -o <signed.pdf> [--allow-findings]
                  [--allow-weaker-check] [--allow-signature-break]
                  [--line-up marks|content] [--spots S]
      Checks each scan and merges its ink into the PDF on a locked layer named
      \"Signed Validation Overlay\". :N picks the page (1-based). Stops if a scan
      shows marks over or missing printed content, unless --allow-findings.
      A scan lined up by content needs --allow-weaker-check: compare its ink
      with the paper first (check --ink). A PDF with a digital signature needs
      --allow-signature-break, as readers will say it was changed after that.
      Give it a signed PDF in place of the export to add another round.
      --spots, as for check, needs a single scan with its page (scan:N).

  signback verify <signed.pdf> [--json]
      Checks the sign-back record: is the original export still intact inside
      the signed file, and was the file changed after signing?

Exit codes: 0 fine, 1 error, 2 check found changes to the printed content,
merge needs one of its --allow options, or verify failed.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("check") => check(&args[1..]),
        Some("merge") => merge(&args[1..]),
        Some("verify") => verify(&args[1..]),
        Some("-h" | "--help" | "help") | None => {
            print!("{USAGE}");
            Ok(ExitCode::SUCCESS)
        }
        Some("--version" | "-V") => {
            println!("signback {}", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
        }
        Some(other) => Err(format!("unknown command \"{other}\"\n\n{USAGE}")),
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("signback: {e}");
            ExitCode::from(1)
        }
    }
}

/// Positional arguments and `--name value` / `--flag` options.
struct Args {
    positional: Vec<String>,
    options: Vec<(String, Option<String>)>,
}

impl Args {
    fn parse(raw: &[String], with_value: &[&str]) -> Result<Self, String> {
        let mut positional = Vec::new();
        let mut options = Vec::new();
        let mut it = raw.iter();
        while let Some(a) = it.next() {
            if let Some(name) = a.strip_prefix('-').filter(|n| !n.is_empty()) {
                let name = name.trim_start_matches('-').to_string();
                if with_value.contains(&name.as_str()) {
                    let v = it.next().ok_or_else(|| format!("--{name} needs a value"))?;
                    options.push((name, Some(v.clone())));
                } else {
                    options.push((name, None));
                }
            } else {
                positional.push(a.clone());
            }
        }
        Ok(Self {
            positional,
            options,
        })
    }

    fn value(&self, name: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, v)| v.as_deref())
    }

    fn flag(&self, name: &str) -> bool {
        self.options.iter().any(|(n, _)| n == name)
    }

    fn only(&self, allowed: &[&str]) -> Result<(), String> {
        match self
            .options
            .iter()
            .find(|(n, _)| !allowed.contains(&n.as_str()))
        {
            Some((n, _)) => Err(format!("unknown option --{n}")),
            None => Ok(()),
        }
    }
}

fn read(path: &str) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("could not read {path}: {e}"))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| format!("could not write {}: {e}", path.display()))
}

fn page_arg(s: &str) -> Result<usize, String> {
    match s.parse::<usize>() {
        Ok(n) if n >= 1 => Ok(n - 1),
        _ => Err(format!("\"{s}\" is not a page number (1, 2, ...)")),
    }
}

fn line_up(a: &Args) -> Result<LineUp, String> {
    if let Some(spots) = a.value("spots") {
        if a.value("line-up").is_some() {
            return Err("give --spots or --line-up, not both".into());
        }
        return spots_arg(spots).map(LineUp::Hand);
    }
    a.value("line-up").map_or(Ok(LineUp::Auto), |v| {
        LineUp::named(v).ok_or(format!(
            "--line-up can't be \"{v}\". It is one of: marks, content"
        ))
    })
}

/// `"20,25=260,310 190,25=2470,300 ..."`: page mm = scan pixels.
fn spots_arg(s: &str) -> Result<Vec<Spot>, String> {
    let bad = |one: &str| {
        format!(
            "--spots: \"{one}\" is not a spot. Write each as page x,y in mm = scan x,y in pixels, \
             such as 20,25=260,310, with spaces between them"
        )
    };
    let pair = |t: &str| -> Option<(f64, f64)> {
        let (x, y) = t.split_once(',')?;
        Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
    };
    s.split([' ', ';'])
        .filter(|t| !t.is_empty())
        .map(|one| {
            let (page, scan) = one.split_once('=').ok_or_else(|| bad(one))?;
            let ((px, py), (sx, sy)) = pair(page).zip(pair(scan)).ok_or_else(|| bad(one))?;
            Ok(Spot {
                page_x_mm: px,
                page_y_mm: py,
                scan_x: sx,
                scan_y: sy,
            })
        })
        .collect()
}

fn check(raw: &[String]) -> Result<ExitCode, String> {
    let a = Args::parse(raw, &["page", "ink", "aligned", "line-up", "spots"])?;
    a.only(&["page", "ink", "aligned", "json", "line-up", "spots"])?;
    let [pdf, scan] = a.positional.as_slice() else {
        return Err(format!("check needs <exported.pdf> <scan>\n\n{USAGE}"));
    };
    let page = a.value("page").map(page_arg).transpose()?;
    let exported = Exported::open(&read(pdf)?).map_err(|e| e.to_string())?;
    let c = signback_core::check_by(&exported, &read(scan)?, page, line_up(&a)?)
        .map_err(|e| e.to_string())?;
    if let Some(p) = a.value("ink") {
        match &c.ink {
            Some(ink) => write(Path::new(p), &ink.png())?,
            None => eprintln!("signback: no ink found, so {p} was not written"),
        }
    }
    if let Some(p) = a.value("aligned") {
        write(Path::new(p), &signback_core::scan::png(&c.aligned))?;
    }
    if a.flag("json") {
        println!(
            "{}",
            serde_json::to_string_pretty(&c).map_err(|e| e.to_string())?
        );
    } else {
        print_check(scan, &c);
    }
    Ok(if c.has_tamper_findings() {
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    })
}

fn print_check(scan: &str, c: &Check) {
    println!("{scan}: page {}", c.page + 1);
    let turn = match c.quarter_turns {
        0 => "upright",
        1 => "turned a quarter clockwise",
        2 => "upside down",
        _ => "turned a quarter anticlockwise",
    };
    let by = match c.lined_up_by {
        LinedUpBy::Marks => format!("marks found {} of 4", c.marks_found),
        LinedUpBy::Content if c.spots_by_hand > 0 => {
            format!("lined up by {} spots given by hand", c.spots_by_hand)
        }
        LinedUpBy::Content => "lined up by content".to_owned(),
    };
    println!("  {by}, {turn}, match {:.0} %", c.match_score * 100.0);
    match &c.ink {
        Some(i) => println!(
            "  ink: {:.0} x {:.0} mm at {:.0} mm from the left, {:.0} mm from the top",
            i.w_mm, i.h_mm, i.x_mm, i.y_mm
        ),
        None => println!("  ink: none found"),
    }
    if c.findings.is_empty() {
        println!("  printed content: no changes found");
    }
    for f in &c.findings {
        println!(
            "  {}: {:.0} x {:.0} mm at {:.0} mm from the left, {:.0} mm from the top ({:.1} mm²)",
            f.kind.describe(),
            f.w_mm.max(1.0),
            f.h_mm.max(1.0),
            f.x_mm,
            f.y_mm,
            f.area_mm2
        );
    }
    for n in &c.notes {
        println!("  note: {n}");
    }
}

fn merge(raw: &[String]) -> Result<ExitCode, String> {
    let a = Args::parse(raw, &["o", "output", "line-up", "spots"])?;
    a.only(&[
        "o",
        "output",
        "allow-findings",
        "allow-weaker-check",
        "allow-signature-break",
        "line-up",
        "spots",
    ])?;
    let out = a
        .value("o")
        .or_else(|| a.value("output"))
        .map(PathBuf::from)
        .ok_or("merge needs -o <signed.pdf>")?;
    let Some((pdf_path, scans)) = a.positional.split_first() else {
        return Err(format!(
            "merge needs <exported.pdf> and at least one scan\n\n{USAGE}"
        ));
    };
    if scans.is_empty() {
        return Err("merge needs at least one scan".into());
    }
    if Path::new(pdf_path) == out {
        return Err("write the signed PDF to a new file, not over the export".into());
    }
    let pdf = read(pdf_path)?;
    let exported = Exported::open(&pdf).map_err(|e| e.to_string())?;
    let ready = signback_core::ready(&pdf).map_err(|e| e.to_string())?;
    if let Some(warning) = ready.warning().filter(|_| !a.flag("allow-signature-break")) {
        eprintln!(
            "signback: not merged. {warning} If that is fine, run again with \
             --allow-signature-break."
        );
        return Ok(ExitCode::from(2));
    }
    let by = line_up(&a)?;
    if matches!(by, LineUp::Hand(_)) && scans.len() > 1 {
        return Err("--spots are for one scan: merge the others in a second run".into());
    }
    let mut pages = Vec::new();
    let (mut blocked, mut weaker) = (false, false);
    for s in scans {
        // "scan.jpg:2" picks page 2, unless the whole thing is a file name.
        let (path, page) = match s.rsplit_once(':') {
            Some((p, n)) if !Path::new(s).exists() && n.chars().all(|c| c.is_ascii_digit()) => {
                (p, Some(page_arg(n)?))
            }
            _ => (s.as_str(), None),
        };
        let c = signback_core::check_signed(
            &exported,
            &pdf,
            &ready.rounds,
            &read(path)?,
            page,
            by.clone(),
        )
        .map_err(|e| format!("{path}: {e}"))?;
        print_check(path, &c);
        if c.has_tamper_findings() {
            blocked = true;
        }
        weaker |= c.lined_up_by == LinedUpBy::Content;
        match SignedPage::from_check(&c) {
            Some(p) => pages.push(p),
            None => return Err(format!("{path}: no ink found on page {}", c.page + 1)),
        }
    }
    if blocked && !a.flag("allow-findings") {
        eprintln!(
            "signback: not merged, because a scan shows marks over or missing printed content. \
             Look at those places; if they are fine, run again with --allow-findings."
        );
        return Ok(ExitCode::from(2));
    }
    if weaker && !a.flag("allow-weaker-check") {
        eprintln!(
            "signback: not merged, because a scan was lined up by the print, a weaker check than \
             corner marks. Compare its ink with the paper; if it is right, run again with \
             --allow-weaker-check."
        );
        return Ok(ExitCode::from(2));
    }
    let signed = signback_core::merge(&pdf, &pages).map_err(|e| e.to_string())?;
    write(&out, &signed)?;
    println!("signed PDF written to {}", out.display());
    let v = signback_core::verify(&signed).map_err(|e| e.to_string())?;
    println!("  SHA-256 of the signed PDF: {}", v.signed_sha256);
    Ok(ExitCode::SUCCESS)
}

fn verify(raw: &[String]) -> Result<ExitCode, String> {
    let a = Args::parse(raw, &[])?;
    a.only(&["json"])?;
    let [path] = a.positional.as_slice() else {
        return Err(format!("verify needs <signed.pdf>\n\n{USAGE}"));
    };
    let v = signback_core::verify(&read(path)?).map_err(|e| e.to_string())?;
    if a.flag("json") {
        println!(
            "{}",
            serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?
        );
    } else {
        print_verify(path, &v);
    }
    Ok(if v.ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    })
}

fn print_verify(path: &str, v: &Verified) {
    let yes = |b: bool| if b { "yes" } else { "NO" };
    println!("{path}");
    println!(
        "  original export intact inside the file: {}",
        yes(v.original_intact && v.original_readable)
    );
    println!(
        "  original SHA-256: {} ({} bytes)",
        v.original_sha256, v.original_length
    );
    println!("  sign-back rounds: {}", v.rounds.len());
    let after = match v.other_updates() {
        0 => "no (only signed)".to_string(),
        n => format!("YES, saved {n} more times after signing"),
    };
    println!("  changed after signing: {after}");
    println!("  overlay layer locked: {}", yes(v.overlay_locked));
    for (round, p) in v.pages() {
        println!(
            "  round {round}, page {}: scan {}..., ink {}..., match {:.0} %, findings {}{}",
            p.page,
            &p.scan_sha256[..p.scan_sha256.len().min(12)],
            &p.ink_sha256[..p.ink_sha256.len().min(12)],
            p.match_score * 100.0,
            p.findings,
            match (p.lined_up_by, p.spots_by_hand) {
                (LinedUpBy::Marks, _) => "",
                (LinedUpBy::Content, 0) => ", lined up by content (a weaker check)",
                (LinedUpBy::Content, _) => ", lined up by hand and content (a weaker check)",
            }
        );
    }
    println!("  signed file SHA-256: {}", v.signed_sha256);
    println!(
        "  note: this record shows the file was not changed by ordinary editing. It is not a \
         digital signature: someone who rebuilds the file can write a new record."
    );
    println!("  result: {}", if v.ok() { "OK" } else { "CHECK FAILED" });
}
