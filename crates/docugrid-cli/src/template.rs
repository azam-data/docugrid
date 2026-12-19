//! `dgd template`: check a template, print its schema, or make a report
//! from it (part 6-6).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use docugrid_core::template::{self, Report};
use docugrid_core::{FileKind, Host, Session, SessionConfig};

/// Help for `dgd template`.
pub const HELP: &str = "\
dgd template: templates for letterheads, letters, memos and reports.

USAGE
  dgd template check FILE [--json]   (also: validate)
      Checks a template and explains every problem in plain words, with
      where it is. Pictures are read from FILE's folder. Exit code 0 when
      a report can be made from it, 1 when not.
  dgd template new FILE --out REPORT.dgd [--set NAME=VALUE]... [--replace]
      Makes a new report from a template, filling in its fields. A field
      left out shows its label in square brackets. Won't write over an
      existing file unless --replace is given.
  dgd template schema
      The template format as a JSON Schema.
";

/// Reads a picture next to the template.
fn image_reader(dir: PathBuf) -> impl FnMut(&str) -> Result<Vec<u8>, String> {
    move |name: &str| {
        let path = dir.join(name);
        let meta =
            std::fs::symlink_metadata(&path).map_err(|_| "there is no such file".to_owned())?;
        if !meta.is_file() {
            return Err("it isn't a plain file".into());
        }
        if meta.len() > template::MAX_IMAGE_BYTES as u64 {
            return Err(format!(
                "it is larger than {} MB",
                template::MAX_IMAGE_BYTES / (1024 * 1024)
            ));
        }
        std::fs::read(&path).map_err(|e| e.to_string())
    }
}

fn read_template(file: &str) -> Result<(Vec<u8>, PathBuf), String> {
    let path = Path::new(file);
    let meta = std::fs::metadata(path).map_err(|e| format!("can't read {file}: {e}"))?;
    if meta.len() > template::MAX_TEMPLATE_BYTES as u64 {
        return Err(format!(
            "{file} is larger than {} MB",
            template::MAX_TEMPLATE_BYTES / (1024 * 1024)
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("can't read {file}: {e}"))?;
    let dir = path
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let dir = if dir.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        dir
    };
    Ok((bytes, dir))
}

fn print_report(report: &Report, json: bool, out: &mut dyn Write) -> Result<(), String> {
    let text = if json {
        let v = serde_json::json!({
            "ok": report.ok(),
            "errors": report.errors,
            "warnings": report.warnings,
        });
        format!("{}\n", serde_json::to_string_pretty(&v).unwrap_or_default())
    } else if report.ok() && report.warnings.is_empty() {
        "The template is fine.\n".to_owned()
    } else {
        let mut t = report.to_text();
        if report.ok() {
            t.push_str("The template works; the warnings are worth a look.\n");
        } else {
            t.push_str(&format!(
                "{} error(s): fix them all, then check again.\n",
                report.errors.len()
            ));
        }
        t
    };
    out.write_all(text.as_bytes()).map_err(|e| e.to_string())
}

/// Answers the save dialog with one fixed file.
struct SaveTo(Option<PathBuf>);

impl Host for SaveTo {
    fn pick_open(&mut self, _: FileKind) -> Option<PathBuf> {
        None
    }
    fn pick_save(&mut self, kind: FileKind, _: &str) -> Option<PathBuf> {
        if kind == FileKind::Document {
            self.0.take()
        } else {
            None
        }
    }
    fn open_link(&mut self, _: &str) -> Result<(), String> {
        Err("dgd opens no links".into())
    }
}

/// Runs `dgd template ...`. `Ok(false)` when the template has errors.
///
/// # Errors
/// Bad arguments, or files that can't be read or written.
pub fn main(args: &[String], config: SessionConfig, out: &mut dyn Write) -> Result<bool, String> {
    match args.first().map(String::as_str) {
        Some("check" | "validate") => {
            let mut file = None;
            let mut json = false;
            for a in &args[1..] {
                match a.as_str() {
                    "--json" => json = true,
                    s if s.starts_with("--") => {
                        return Err(format!("unknown option {s}; see dgd template --help"));
                    }
                    s if file.is_none() => file = Some(s.to_owned()),
                    s => return Err(format!("one template at a time; {s} is one too many")),
                }
            }
            let file = file.ok_or("dgd template check needs a FILE")?;
            let (bytes, dir) = read_template(&file)?;
            let (report, _) = template::check(&bytes, &mut image_reader(dir));
            print_report(&report, json, out)?;
            Ok(report.ok())
        }
        Some("new") => {
            let mut file = None;
            let mut target = None;
            let mut replace = false;
            let mut values = BTreeMap::new();
            let mut it = args[1..].iter();
            while let Some(a) = it.next() {
                match a.as_str() {
                    "--out" => target = Some(it.next().ok_or("--out needs a file")?.clone()),
                    "--replace" => replace = true,
                    "--set" => {
                        let pair = it.next().ok_or("--set needs NAME=VALUE")?;
                        let (k, v) = pair.split_once('=').ok_or("--set needs NAME=VALUE")?;
                        values.insert(k.to_owned(), v.to_owned());
                    }
                    s if s.starts_with("--") => {
                        return Err(format!("unknown option {s}; see dgd template --help"));
                    }
                    s if file.is_none() => file = Some(s.to_owned()),
                    s => return Err(format!("one template at a time; {s} is one too many")),
                }
            }
            let file = file.ok_or("dgd template new needs a FILE")?;
            let target = PathBuf::from(target.ok_or("dgd template new needs --out REPORT.dgd")?);
            if target.extension().and_then(|e| e.to_str()) != Some("dgd") {
                return Err("--out must end in .dgd".into());
            }
            if target.exists() && !replace {
                return Err(format!(
                    "{} already exists; add --replace to write over it",
                    target.display()
                ));
            }
            let (bytes, dir) = read_template(&file)?;
            let (report, built) = template::check(&bytes, &mut image_reader(dir));
            let Some(mut built) = built else {
                print_report(&report, false, out)?;
                return Ok(false);
            };
            if let Err(problems) = template::fill(&mut built, &values) {
                let mut t = String::new();
                for p in problems {
                    t.push_str(&format!("error: {}: {}\n", p.at, p.message));
                }
                out.write_all(t.as_bytes()).map_err(|e| e.to_string())?;
                return Ok(false);
            }
            let mut session = Session::new(SaveTo(Some(target.clone())), config)?;
            session.start_from_template(built)?;
            let answer: serde_json::Value =
                serde_json::from_str(&session.call(r#"{"cmd":"save_as"}"#))
                    .map_err(|e| e.to_string())?;
            if answer.get("kind").and_then(|k| k.as_str()) == Some("error") {
                let msg = answer
                    .get("message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("saving failed");
                return Err(msg.to_owned());
            }
            writeln!(out, "Made {} from the template.", target.display())
                .map_err(|e| e.to_string())?;
            Ok(true)
        }
        Some("schema") => {
            let text = serde_json::to_string_pretty(&template::schema()).unwrap_or_default();
            writeln!(out, "{text}").map_err(|e| e.to_string())?;
            Ok(true)
        }
        Some("--help" | "-h") | None => {
            out.write_all(HELP.as_bytes()).map_err(|e| e.to_string())?;
            Ok(true)
        }
        Some(other) => Err(format!(
            "unknown template command {other}; see dgd template --help"
        )),
    }
}
