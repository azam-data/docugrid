//! The application core through its JSON contract, as the UI uses it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dgd_vault::crypto::KdfParams;
use docugrid_core::print::{Order, PageChoice, PrintAsk, PrintPages, Printer};
use docugrid_core::{FileKind, Host, Session, SessionConfig};
use serde_json::{Value, json};

/// Scripted dialogs.
#[derive(Debug, Default)]
struct FakeHost {
    open: VecDeque<PathBuf>,
    save: VecDeque<PathBuf>,
    links: Vec<String>,
    asked: Vec<FileKind>,
    /// What the print dialog answers; none for Cancel.
    printer: Option<PageChoice>,
    /// The sheets that came out, and the jobs' names.
    printed: Arc<Mutex<Printed>>,
}

/// A stand-in for a printer: it draws each page as a real one would, and
/// keeps what it drew.
#[derive(Debug, Default)]
struct Printed {
    jobs: Vec<String>,
    /// For each sheet: the page (from 0), its size in millimetres, and
    /// whether anything dark was drawn on it.
    sheets: Vec<(usize, (f64, f64), bool)>,
}

#[derive(Debug)]
struct PaperTray {
    choice: PageChoice,
    out: Arc<Mutex<Printed>>,
}

impl Printer for PaperTray {
    fn name(&self) -> String {
        "Test printer".into()
    }
    fn choice(&self) -> PageChoice {
        self.choice.clone()
    }
    fn print(self: Box<Self>, pages: &PrintPages, order: &Order) -> Result<(), String> {
        for run in &order.runs {
            let size = pages.size_mm(run.page).ok_or("no such page")?;
            let picture = pages.draw(run.page, 50.0).ok_or("not drawn")?;
            assert_eq!(picture.bgrx.len(), picture.width * picture.height * 4);
            let dark = picture.bgrx.chunks_exact(4).any(|p| p[0] < 128);
            for _ in 0..run.times {
                self.out.lock().unwrap().sheets.push((run.page, size, dark));
            }
        }
        Ok(())
    }
}

impl Host for FakeHost {
    fn pick_open(&mut self, kind: FileKind) -> Option<PathBuf> {
        self.asked.push(kind);
        self.open.pop_front()
    }
    fn pick_save(&mut self, kind: FileKind, _suggested: &str) -> Option<PathBuf> {
        self.asked.push(kind);
        self.save.pop_front()
    }
    fn open_link(&mut self, url: &str) -> Result<(), String> {
        self.links.push(url.to_owned());
        Ok(())
    }
    fn choose_printer(&mut self, ask: &PrintAsk) -> Result<Option<Box<dyn Printer>>, String> {
        self.printed.lock().unwrap().jobs.push(ask.title.clone());
        Ok(self.printer.clone().map(|choice| {
            Box::new(PaperTray {
                choice,
                out: Arc::clone(&self.printed),
            }) as Box<dyn Printer>
        }))
    }
}

fn worker_exe() -> Option<PathBuf> {
    built_exe("docugrid-dataworker")
}

fn render_worker_exe() -> Option<PathBuf> {
    built_exe("docugrid-renderworker")
}

fn built_exe(stem: &str) -> Option<PathBuf> {
    // tests run from target/<profile>/deps
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.parent()?;
    let name = format!("{stem}{}", std::env::consts::EXE_SUFFIX);
    let p = dir.join(name);
    p.exists().then_some(p)
}

/// The spellcheck dictionaries, once `scripts/fetch-dictionaries` has run
/// (CI always runs it).
fn dictionaries() -> Option<PathBuf> {
    let dir = docugrid_spell::default_dir()
        .filter(|d| d.is_dir())
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../dictionaries"));
    if !dir.is_dir() {
        assert!(
            std::env::var_os("CI").is_none(),
            "run scripts/fetch-dictionaries"
        );
        return None;
    }
    Some(dir)
}

fn session() -> Session<FakeHost> {
    session_with_key([7; 32])
}

fn session_with_key(key: [u8; 32]) -> Session<FakeHost> {
    session_with(key, Vec::new())
}

fn session_with(key: [u8; 32], font_dirs: Vec<std::path::PathBuf>) -> Session<FakeHost> {
    let config = SessionConfig {
        worker_exe: worker_exe(),
        render_worker_exe: render_worker_exe(),
        layout_in_app: Some(docugrid_core::layout_in_app()),
        preview_timeout: Duration::from_secs(120),
        export_timeout: Duration::from_secs(300),
        kdf: KdfParams {
            m_cost_kib: 64 * 1024,
            t_cost: 3,
            p_cost: 1,
        },
        app_version: "test".into(),
        crash_guard: false,
        view_key: Some(key),
        font_dirs,
        recent_list: None,
        recovery_dir: None,
        reviews_dir: None,
        dictionaries: dictionaries(),
        writing_file: None,
        templates: None,
    };
    Session::new(FakeHost::default(), config).unwrap()
}

fn call(s: &mut Session<FakeHost>, req: &Value) -> Value {
    let out = s.call(&req.to_string());
    serde_json::from_str(&out).unwrap()
}

fn kind(v: &Value) -> &str {
    v["kind"].as_str().unwrap_or("")
}

/// No answer may carry a folder path.
fn assert_no_path(v: &Value, dir: &Path) {
    let text = v.to_string();
    let d = dir.to_string_lossy();
    assert!(!text.contains(d.as_ref()), "answer leaks a path: {text}");
    let escaped = d.replace('\\', "\\\\");
    assert!(!text.contains(&escaped), "answer leaks a path: {text}");
}

fn first_section(s: &mut Session<FakeHost>) -> String {
    let d = call(s, &json!({"cmd":"document"}));
    d["document"]["sections"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn paragraph(id: &str, inlines: Value) -> Value {
    json!({"id": id, "content": {"type":"paragraph","inlines": inlines}})
}

fn insert(s: &mut Session<FakeHost>, section: &str, index: usize, block: Value) -> Value {
    call(
        s,
        &json!({"cmd":"edit","label":"Insert","commands":[
            {"op":"insert_block","section":section,"index":index,"block":block}
        ]}),
    )
}

#[test]
fn unknown_commands_and_fields_are_refused() {
    let mut s = session();
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"format_disk"}))), "error");
    assert_eq!(
        kind(&call(&mut s, &json!({"cmd":"undo","extra":true}))),
        "error"
    );
    assert_eq!(
        kind(&serde_json::from_str::<Value>(&s.call("not json")).unwrap()),
        "error"
    );
    let info = call(&mut s, &json!({"cmd":"app_info"}));
    assert_eq!(info["build_phase"], 4);
    // Only the desktop shell opens editor windows; the core refuses it.
    let r = call(&mut s, &json!({"cmd":"open_editor_window","editor":"sql"}));
    assert_eq!(kind(&r), "error");
    assert!(r["message"].as_str().unwrap().contains("desktop app"));
}

#[test]
fn edit_undo_redo_save_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session();
    let sec = first_section(&mut s);
    let r = insert(
        &mut s,
        &sec,
        0,
        paragraph(
            "b000000000000000000000001",
            json!([{"type":"text","text":"Hello"}]),
        ),
    );
    assert_eq!(kind(&r), "edited", "{r}");
    assert_eq!(r["dirty"], true);
    assert_eq!(r["can_undo"], true);

    let u = call(&mut s, &json!({"cmd":"undo"}));
    assert_eq!(
        u["document"]["sections"][0]["blocks"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let r = call(&mut s, &json!({"cmd":"redo"}));
    assert_eq!(
        r["document"]["sections"][0]["blocks"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    // A bad edit is refused and changes nothing.
    let bad = call(
        &mut s,
        &json!({"cmd":"edit","label":"x","commands":[{"op":"remove_block","block":"b00000000000000000000dead"}]}),
    );
    assert_eq!(kind(&bad), "error");

    let file = dir.path().join("Quarterly report.dgd");
    s.host_mut().save.push_back(file.clone());
    let saved = call(&mut s, &json!({"cmd":"save"}));
    assert_eq!(kind(&saved), "saved", "{saved}");
    assert_eq!(saved["file_name"], "Quarterly report.dgd");
    assert_no_path(&saved, dir.path());
    assert!(file.exists());

    let mut t = session();
    t.host_mut().open.push_back(file);
    let opened = call(&mut t, &json!({"cmd":"open_document"}));
    assert_eq!(kind(&opened), "document", "{opened}");
    assert_no_path(&opened, dir.path());
    let text = &opened["document"]["sections"][0]["blocks"][0]["content"]["inlines"][0]["text"];
    assert_eq!(text, "Hello");
    assert_eq!(opened["state"]["dirty"], false);
    assert_eq!(opened["state"]["file_name"], "Quarterly report.dgd");
}

#[test]
fn exports_layered_pdf_and_word_copy() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session();
    let sec = first_section(&mut s);
    insert(
        &mut s,
        &sec,
        0,
        paragraph(
            "b000000000000000000000001",
            json!([{"type":"text","text":"Liquidity stayed strong"}]),
        ),
    );
    let preview = call(
        &mut s,
        &json!({"cmd":"preview","max_pages":1,"hidden_layers":["text"]}),
    );
    assert_eq!(kind(&preview), "preview", "{preview}");
    let bad = call(
        &mut s,
        &json!({"cmd":"preview","max_pages":1,"hidden_layers":["secrets"]}),
    );
    assert_eq!(kind(&bad), "error", "{bad}");

    let pdf = dir.path().join("Layered.pdf");
    s.host_mut().save.push_back(pdf.clone());
    let r = call(
        &mut s,
        &json!({"cmd":"export_pdf","preset":"digital","hidden_layers":["master_chrome"]}),
    );
    assert_eq!(kind(&r), "exported", "{r}");
    assert_no_path(&r, dir.path());
    let layers = docugrid_typeset::read_layers(&std::fs::read(&pdf).unwrap()).unwrap();
    // Only layers with something on them are listed: here text and the
    // footer's page number.
    assert_eq!(layers.names.len(), 2, "{layers:?}");
    assert_eq!(layers.off.len(), 1, "{layers:?}");
    assert!(layers.off[0].starts_with("Master Pages"), "{layers:?}");

    let docx = dir.path().join("Copy.docx");
    s.host_mut().save.push_back(docx.clone());
    let r = call(&mut s, &json!({"cmd":"export_docx"}));
    assert_eq!(kind(&r), "exported_docx", "{r}");
    assert_eq!(r["file_name"], "Copy.docx");
    assert_no_path(&r, dir.path());
    let bytes = std::fs::read(&docx).unwrap();
    assert!(bytes.starts_with(b"PK"));
    assert!(s.host_mut().asked.contains(&FileKind::Docx));
}

#[test]
fn prints_the_pages_of_the_pdf_on_the_chosen_printer() {
    let mut s = session();
    let sec = first_section(&mut s);
    insert(
        &mut s,
        &sec,
        0,
        paragraph(
            "b000000000000000000000001",
            json!([{"type":"text","text":"Liquidity stayed strong"}]),
        ),
    );
    // Cancel in the dialog prints nothing.
    let r = call(&mut s, &json!({"cmd":"print"}));
    assert_eq!(kind(&r), "cancelled", "{r}");
    assert!(s.host_mut().printed.lock().unwrap().sheets.is_empty());

    // Page 1 twice, uncollated, and pages 3 to 5 that the report hasn't.
    s.host_mut().printer = Some(PageChoice {
        ranges: vec![(1, 1), (3, 5)],
        copies: 2,
        collate: false,
    });
    let r = call(&mut s, &json!({"cmd":"print","signback_marks":false}));
    assert_eq!(kind(&r), "printed", "{r}");
    assert_eq!(r["printer"], "Test printer");
    assert_eq!(r["sheets"], 2);
    let warned = r["warnings"].as_array().unwrap();
    assert!(
        warned
            .iter()
            .any(|w| w.as_str().unwrap().contains("weren't printed")),
        "{r}"
    );
    let printed = s.host_mut().printed.lock().unwrap();
    assert_eq!(printed.sheets.len(), 2);
    let (page, (w, h), dark) = printed.sheets[0];
    assert_eq!(page, 0);
    assert!(
        (w - 210.0).abs() < 0.5 && (h - 297.0).abs() < 0.5,
        "{w} x {h}"
    );
    assert!(dark, "the text is on the page");
    assert_eq!(printed.jobs.len(), 2);
}

#[test]
fn a_group_prints_as_its_one_pdf() {
    let mut s = session();
    let sec = first_section(&mut s);
    insert(
        &mut s,
        &sec,
        0,
        paragraph(
            "b000000000000000000000001",
            json!([{"type":"text","text":"Dhaka"}]),
        ),
    );
    let r = call(&mut s, &json!({"cmd":"add_document","title":"Khulna"}));
    assert_ne!(kind(&r), "error", "{r}");
    s.host_mut().printer = Some(PageChoice::default());
    let r = call(
        &mut s,
        &json!({"cmd":"print","group":{"title":"Branch pack","cover":true}}),
    );
    assert_eq!(kind(&r), "printed", "{r}");
    let printed = s.host_mut().printed.lock().unwrap();
    // The cover, then a page for each document.
    assert_eq!(printed.sheets.len(), 3, "{printed:?}");
    assert_eq!(printed.jobs, ["Branch pack"]);
    let pages: Vec<usize> = printed.sheets.iter().map(|s| s.0).collect();
    assert_eq!(pages, [0, 1, 2]);
}

#[test]
fn without_a_printer_the_answer_says_so() {
    let mut s = Session::new(OnlyFiles, SessionConfig::default()).unwrap();
    let r: Value = serde_json::from_str(&s.call(r#"{"cmd":"print"}"#)).unwrap();
    assert_eq!(kind(&r), "error", "{r}");
    assert!(
        r["message"].as_str().unwrap().contains("Export a PDF"),
        "{r}"
    );
}

/// A host with no printer, as the harness and the command line are.
#[derive(Debug)]
struct OnlyFiles;

impl Host for OnlyFiles {
    fn pick_open(&mut self, _: FileKind) -> Option<PathBuf> {
        None
    }
    fn pick_save(&mut self, _: FileKind, _: &str) -> Option<PathBuf> {
        None
    }
    fn open_link(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn cancelled_dialogs_change_nothing() {
    let mut s = session();
    assert_eq!(
        kind(&call(&mut s, &json!({"cmd":"open_document"}))),
        "cancelled"
    );
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "cancelled");
    assert_eq!(
        kind(&call(&mut s, &json!({"cmd":"insert_image"}))),
        "cancelled"
    );
}

/// A session that keeps its settings and recovery copies in `dir`.
fn session_in(dir: &Path) -> Session<FakeHost> {
    let config = SessionConfig {
        layout_in_app: Some(docugrid_core::layout_in_app()),
        kdf: KdfParams {
            m_cost_kib: 64 * 1024,
            t_cost: 3,
            p_cost: 1,
        },
        crash_guard: false,
        recovery_dir: Some(dir.join("recovery")),
        writing_file: Some(dir.join("writing.json")),
        ..SessionConfig::default()
    };
    Session::new(FakeHost::default(), config).unwrap()
}

#[test]
fn the_editor_picked_is_kept_between_runs() {
    let dir = tempfile::tempdir().unwrap();
    let read = json!({"cmd":"writing_settings"});
    let mut s = session_in(dir.path());
    assert_eq!(call(&mut s, &read)["classic_editor"], false);
    call(
        &mut s,
        &json!({"cmd":"set_writing_settings","classic_editor":true}),
    );
    drop(s);
    let mut s = session_in(dir.path());
    assert_eq!(call(&mut s, &read)["classic_editor"], true);
}

/// Ends a session as a crash does, with its recovery copy left in `dir`.
fn crash(s: Session<FakeHost>, dir: &Path) {
    let files = |from: &Path| -> Vec<std::path::PathBuf> {
        let list = std::fs::read_dir(from).unwrap();
        list.map(|e| e.unwrap().path()).collect()
    };
    let (kept, live) = (tempfile::tempdir().unwrap(), dir.join("recovery"));
    for f in files(&live) {
        std::fs::copy(&f, kept.path().join(f.file_name().unwrap())).unwrap();
    }
    drop(s);
    assert!(files(&live).is_empty(), "a closed report leaves no copy");
    for f in files(kept.path()) {
        std::fs::copy(&f, live.join(f.file_name().unwrap())).unwrap();
    }
}

fn type_text(s: &mut Session<FakeHost>, id: &str, text: &str) {
    let section = first_section(s);
    let r = insert(
        s,
        &section,
        0,
        paragraph(id, json!([{"type":"text","text":text}])),
    );
    assert_eq!(kind(&r), "edited", "{r}");
}

fn copies(s: &mut Session<FakeHost>) -> Vec<Value> {
    let r = call(s, &json!({"cmd":"recovery_copies"}));
    r["copies"].as_array().unwrap().clone()
}

#[test]
fn unsaved_changes_come_back_after_a_crash() {
    let dir = tempfile::tempdir().unwrap();
    let keep = json!({"cmd":"keep_safe"});
    let mut s = session_in(dir.path());
    assert_eq!(call(&mut s, &keep)["how"], "nothing");
    let file = dir.path().join("Plan.dgd");
    s.host_mut().save.push_back(file.clone());
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    type_text(&mut s, "b1", "Not saved yet");
    let kept = call(&mut s, &keep);
    assert_eq!(kept["how"], "copied", "{kept}");
    assert_eq!(kept["state"]["dirty"], true);
    assert_no_path(&kept, dir.path());
    // Nothing new: nothing written.
    assert_eq!(call(&mut s, &keep)["how"], "nothing");
    // Another window doesn't offer the copy of a report that is open.
    let mut other = session_in(dir.path());
    assert!(copies(&mut other).is_empty());

    crash(s, dir.path());
    let list = copies(&mut other);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["name"], "Plan.dgd");
    assert_eq!(list[0]["protected"], false);
    let back = call(&mut other, &json!({"cmd":"recover","id":list[0]["id"]}));
    assert_eq!(kind(&back), "document", "{back}");
    assert!(back["document"].to_string().contains("Not saved yet"));
    assert_eq!(back["state"]["dirty"], true);
    assert_eq!(back["state"]["file_name"], "Plan.dgd");
    assert_eq!(back["state"]["recovered"], true);
    // Until it is saved the copy stays; then it goes.
    let on = json!({"cmd":"set_writing_settings","autosave":true});
    assert_eq!(call(&mut other, &on)["autosave"], true);
    type_text(&mut other, "b2", "More");
    assert_eq!(call(&mut other, &keep)["how"], "copied");
    assert_eq!(kind(&call(&mut other, &json!({"cmd":"save"}))), "saved");
    let left = std::fs::read_dir(dir.path().join("recovery")).unwrap();
    assert_eq!(left.count(), 0);
}

#[test]
fn a_changed_file_is_not_replaced_after_a_crash() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session_in(dir.path());
    let file = dir.path().join("Plan.dgd");
    s.host_mut().save.push_back(file.clone());
    call(&mut s, &json!({"cmd":"save"}));
    type_text(&mut s, "b1", "Mine");
    call(&mut s, &json!({"cmd":"keep_safe"}));
    crash(s, dir.path());
    std::fs::write(&file, "theirs").unwrap();

    let mut s = session_in(dir.path());
    let id = copies(&mut s)[0]["id"].clone();
    let back = call(&mut s, &json!({"cmd":"recover","id":id}));
    assert_eq!(back["state"]["file_name"], Value::Null, "{back}");
    // No place chosen: not saved, and their file is as it was.
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "cancelled");
    assert_eq!(std::fs::read(&file).unwrap(), b"theirs");
    crash(s, dir.path());

    // A copy nobody wants.
    let mut s = session_in(dir.path());
    let r = call(&mut s, &json!({"cmd":"drop_recovery","id":id}));
    assert_eq!(r["copies"], json!([]));
    let r = call(&mut s, &json!({"cmd":"recover","id":id}));
    assert_eq!(kind(&r), "error");
    let r = call(&mut s, &json!({"cmd":"recover","id":"../writing"}));
    assert_eq!(kind(&r), "error");
}

#[test]
fn the_copy_of_a_protected_report_needs_its_passphrase() {
    let dir = tempfile::tempdir().unwrap();
    let pass = "quarry lantern mosaic thirteen velvet orbit";
    let mut s = session_in(dir.path());
    let rename =
        json!({"cmd":"edit","label":"Rename","commands":[{"op":"set_title","title":"Merger"}]});
    call(&mut s, &rename);
    type_text(&mut s, "b1", "Secret words");
    call(&mut s, &json!({"cmd":"keep_safe"}));
    // Made before the report was protected: gone at once.
    let r = call(
        &mut s,
        &json!({"cmd":"protect","passphrase":pass,"keyfile":false}),
    );
    assert_eq!(kind(&r), "state", "{r}");
    let recovery = dir.path().join("recovery");
    assert_eq!(std::fs::read_dir(&recovery).unwrap().count(), 0);
    let file = dir.path().join("Deal.dgd");
    s.host_mut().save.push_back(file);
    call(&mut s, &json!({"cmd":"save"}));
    // Turned off but not saved so: the copy is still protected.
    call(&mut s, &json!({"cmd":"unprotect"}));
    assert_eq!(call(&mut s, &json!({"cmd":"keep_safe"}))["how"], "copied");
    for f in std::fs::read_dir(&recovery).unwrap() {
        let f = f.unwrap();
        if f.path().extension().is_some_and(|e| e == "lock") {
            // Windows lets nobody read a file that is held.
            assert_eq!(f.metadata().unwrap().len(), 0);
            continue;
        }
        let bytes = std::fs::read(f.path()).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("Merger") && !text.starts_with("DGRD"));
    }
    crash(s, dir.path());

    let mut s = session_in(dir.path());
    let copy = copies(&mut s)[0].clone();
    assert_eq!(copy["protected"], true);
    let recover = json!({"cmd":"recover","id":copy["id"]});
    assert_eq!(kind(&call(&mut s, &recover)), "needs_unlock");
    let unlock = |p: &str| json!({"cmd":"unlock","passphrase":p,"keyfile":false});
    assert_eq!(kind(&call(&mut s, &unlock("wrong words here"))), "error");
    assert_eq!(copies(&mut s).len(), 1);
    let back = call(&mut s, &unlock(pass));
    assert_eq!(kind(&back), "document", "{back}");
    assert_eq!(back["state"]["protected"], true);
    assert_eq!(back["state"]["file_name"], "Deal.dgd");
    assert!(back["document"].to_string().contains("Secret words"));
    assert!(copies(&mut s).is_empty(), "it is this report's own now");
}

#[test]
fn autosave_saves_but_never_over_a_changed_file() {
    let dir = tempfile::tempdir().unwrap();
    let keep = json!({"cmd":"keep_safe"});
    let mut s = session_in(dir.path());
    call(
        &mut s,
        &json!({"cmd":"set_writing_settings","autosave":true}),
    );
    // No file yet: a copy.
    type_text(&mut s, "b1", "One");
    assert_eq!(call(&mut s, &keep)["how"], "copied");
    let file = dir.path().join("Plan.dgd");
    s.host_mut().save.push_back(file.clone());
    call(&mut s, &json!({"cmd":"save"}));
    let before = std::fs::read(&file).unwrap();
    type_text(&mut s, "b2", "Two");
    let r = call(&mut s, &keep);
    assert_eq!(
        (&r["how"], &r["state"]["dirty"]),
        (&json!("saved"), &json!(false))
    );
    assert_ne!(std::fs::read(&file).unwrap(), before);

    std::fs::write(&file, "theirs").unwrap();
    type_text(&mut s, "b3", "Three");
    let r = call(&mut s, &keep);
    assert_eq!(r["how"], "copied");
    assert!(r["problem"].as_str().unwrap().contains("changed"), "{r}");
    assert_eq!(std::fs::read(&file).unwrap(), b"theirs");
    s.closing();
    let left = std::fs::read_dir(dir.path().join("recovery")).unwrap();
    assert_eq!(left.count(), 0);
}

#[test]
fn recent_reports_are_listed_opened_and_taken_off() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session();
    let recent = |s: &mut Session<FakeHost>| call(s, &json!({"cmd":"recent_files"}));
    assert_eq!(recent(&mut s)["files"], json!([]));
    for name in ["Board.dgd", "Monthly.dgd"] {
        s.host_mut().save.push_back(dir.path().join(name));
        assert_eq!(kind(&call(&mut s, &json!({"cmd":"save_as"}))), "saved");
    }
    let list = recent(&mut s);
    assert_no_path(&list, dir.path());
    assert_eq!(list["files"][0]["file_name"], "Monthly.dgd");
    assert_eq!(list["files"][1]["file_name"], "Board.dgd");

    // Opening one asks for no dialog and brings it to the top.
    let asked = s.host_mut().asked.len();
    let board = list["files"][1]["id"].clone();
    let opened = call(&mut s, &json!({"cmd":"open_recent","id":board}));
    assert_eq!(kind(&opened), "document", "{opened}");
    assert_eq!(opened["state"]["file_name"], "Board.dgd");
    assert_no_path(&opened, dir.path());
    assert_eq!(s.host_mut().asked.len(), asked);
    assert_eq!(recent(&mut s)["files"][0]["file_name"], "Board.dgd");

    // One that is gone says so by name, keeps the open report, and stays
    // on the list (its drive may only be away).
    std::fs::remove_file(dir.path().join("Monthly.dgd")).unwrap();
    let monthly = list["files"][0]["id"].clone();
    let gone = call(&mut s, &json!({"cmd":"open_recent","id":monthly}));
    assert_eq!(kind(&gone), "error");
    assert!(gone["message"].as_str().unwrap().contains("Monthly.dgd"));
    assert_no_path(&gone, dir.path());
    assert_eq!(
        call(&mut s, &json!({"cmd":"state"}))["file_name"],
        "Board.dgd"
    );
    let left = call(&mut s, &json!({"cmd":"forget_recent","id":monthly}));
    assert_eq!(left["files"].as_array().unwrap().len(), 1);
    let r = call(&mut s, &json!({"cmd":"open_recent","id":monthly}));
    assert_eq!(kind(&r), "error");
    let none = call(&mut s, &json!({"cmd":"forget_recent"}));
    assert_eq!(none["files"], json!([]));
    assert!(dir.path().join("Board.dgd").exists());
}

#[test]
fn protected_documents_need_their_passphrase() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session();
    let weak = call(&mut s, &json!({"cmd":"protect","passphrase":"password1"}));
    assert_eq!(kind(&weak), "error");
    let strength = call(
        &mut s,
        &json!({"cmd":"passphrase_strength","passphrase":"password1"}),
    );
    assert_eq!(strength["acceptable"], false);
    let generated = call(&mut s, &json!({"cmd":"generate_passphrase"}));
    let pass = generated["passphrase"].as_str().unwrap().to_owned();
    assert_eq!(pass.split('-').count(), 8);

    let p = call(&mut s, &json!({"cmd":"protect","passphrase":pass}));
    assert_eq!(p["protected"], true, "{p}");
    let file = dir.path().join("secret.dgd");
    s.host_mut().save.push_back(file.clone());
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    let bytes = std::fs::read(&file).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("Untitled report"));

    let mut t = session();
    t.host_mut().open.push_back(file);
    let r = call(&mut t, &json!({"cmd":"open_document"}));
    assert_eq!(kind(&r), "needs_unlock");
    assert_eq!(r["file_name"], "secret.dgd");
    let wrong = call(
        &mut t,
        &json!({"cmd":"unlock","passphrase":"wrong words here"}),
    );
    assert_eq!(kind(&wrong), "error");
    let recent = call(&mut t, &json!({"cmd":"recent_files"}));
    assert_eq!(recent["files"], json!([]), "not opened yet");
    let ok = call(&mut t, &json!({"cmd":"unlock","passphrase":pass}));
    assert_eq!(kind(&ok), "document", "{ok}");
    assert_eq!(ok["state"]["protected"], true);
    // From the recent list it asks for the passphrase again.
    let recent = call(&mut t, &json!({"cmd":"recent_files"}));
    let id = recent["files"][0]["id"].clone();
    let r = call(&mut t, &json!({"cmd":"open_recent","id":id}));
    assert_eq!(kind(&r), "needs_unlock");
    assert_no_path(&ok, dir.path());
}

#[test]
fn only_safe_links_open() {
    let mut s = session();
    for bad in [
        "javascript:alert(1)",
        "file:///C:/Windows/System32/calc.exe",
        "http://example.com",
        "https://user:pw@example.com",
        "\\\\server\\share",
    ] {
        let r = call(&mut s, &json!({"cmd":"open_link","url":bad}));
        assert_eq!(kind(&r), "error", "{bad}");
    }
    let r = call(
        &mut s,
        &json!({"cmd":"open_link","url":"https://example.com/a"}),
    );
    assert_eq!(kind(&r), "ok");
    assert_eq!(s.host_mut().links, vec!["https://example.com/a".to_owned()]);
}

#[test]
fn calc_cells_pills_and_live_charts() {
    let mut s = session();
    call(&mut s, &json!({"cmd":"calc_add_sheet","name":"Data"}));
    for (r, a, b) in [(1, "Quarter", "Profit"), (2, "Q1", "10"), (3, "Q2", "20")] {
        call(
            &mut s,
            &json!({"cmd":"calc_set_cell","sheet":"Data","row":r,"col":1,"input":a}),
        );
        call(
            &mut s,
            &json!({"cmd":"calc_set_cell","sheet":"Data","row":r,"col":2,"input":b}),
        );
    }
    call(
        &mut s,
        &json!({"cmd":"calc_set_cell","sheet":"Data","row":4,"col":2,"input":"=SUM(B2:B3)"}),
    );
    let cells = call(
        &mut s,
        &json!({"cmd":"calc_cells","sheet":"Data","top":4,"left":2,"rows":1,"cols":1}),
    );
    assert_eq!(cells["cells"][0][0]["text"], "30");
    assert_eq!(cells["cells"][0][0]["formula"], "=SUM(B2:B3)");

    // Text that starts with ' stays text.
    call(
        &mut s,
        &json!({"cmd":"calc_set_cell","sheet":"Data","row":5,"col":1,"input":"'=1+1"}),
    );
    let c = call(
        &mut s,
        &json!({"cmd":"calc_cells","sheet":"Data","top":5,"left":1,"rows":1,"cols":1}),
    );
    assert_eq!(c["cells"][0][0]["kind"], "text");

    let pills = call(
        &mut s,
        &json!({"cmd":"resolve_pills","references":["Data!B4","Data!B2:B3","Nope!A1"]}),
    );
    assert_eq!(pills["values"], json!(["30", null, null]));

    // Broken pill blocks export but not preview. A pill to a sheet that
    // isn't there is refused (rule 3), so its sheet goes after it.
    let sec = first_section(&mut s);
    call(&mut s, &json!({"cmd":"calc_add_sheet","name":"Missing"}));
    insert(
        &mut s,
        &sec,
        0,
        paragraph(
            "b000000000000000000000002",
            json!([{"type":"text","text":"Profit was "},{"type":"data_pill","reference":"Missing!Z9"}]),
        ),
    );
    call(
        &mut s,
        &json!({"cmd":"calc_delete_sheet","sheet":"Missing"}),
    );
    let state = call(&mut s, &json!({"cmd":"state"}));
    assert!(state["broken"].to_string().contains("Missing!Z9"));
    let blocked = call(&mut s, &json!({"cmd":"export_pdf","preset":"digital"}));
    assert_eq!(kind(&blocked), "export_blocked", "{blocked}");
    let preview = call(&mut s, &json!({"cmd":"preview","max_pages":1}));
    assert_eq!(kind(&preview), "preview", "{preview}");
    assert!(preview["pages"][0].as_str().unwrap().starts_with("<svg"));
    // Page view part 2: the page map is laid out like the PDF, even while
    // the export is blocked.
    let map = call(&mut s, &json!({"cmd":"page_map"}));
    assert_eq!(kind(&map), "page_map", "{map}");
    assert!(!map["numbers"].as_array().unwrap().is_empty());
    assert!(!map["blocks"].as_array().unwrap().is_empty());
}

#[test]
fn data_paste_send_to_calc_and_chart() {
    if worker_exe().is_none() {
        eprintln!("data worker not built; skipping");
        return;
    }
    let mut s = session();
    let text = "Branch,Deposits\nDhaka,120\nChattogram,80\nSylhet,=cmd|' /c calc'!A0\n";
    let r = call(
        &mut s,
        &json!({"cmd":"data_paste","name":"Branches","text":text}),
    );
    assert_eq!(kind(&r), "data", "{r}");
    let pipeline = r["pipelines"][0]["id"].as_str().unwrap().to_owned();
    let rows = call(&mut s, &json!({"cmd":"data_preview","pipeline":pipeline}));
    assert_eq!(kind(&rows), "rows", "{rows}");
    assert_eq!(rows["total"], 3);

    // Applied Steps: keep two rows.
    let steps = json!([{"op":"limit","count":2}]);
    let r = call(
        &mut s,
        &json!({"cmd":"data_set_steps","pipeline":pipeline,"steps":steps}),
    );
    assert_eq!(kind(&r), "data", "{r}");
    let sent = call(
        &mut s,
        &json!({"cmd":"data_send_to_calc","pipeline":pipeline,"table":"Branches"}),
    );
    assert_eq!(kind(&sent), "sent_to_calc", "{sent}");
    assert_eq!(sent["rows"], 2);

    let overview = call(&mut s, &json!({"cmd":"calc_overview"}));
    let t = &overview["tables"][0];
    assert_eq!(t["name"], "Branches");
    assert_eq!(t["source"], pipeline.as_str());

    let spec = call(
        &mut s,
        &json!({"cmd":"chart_from_table","table":"Branches","kind":"bar","category_column":"Branch",
                "series_columns":[{"column":"Deposits"}]}),
    );
    assert_eq!(kind(&spec), "chart_spec", "{spec}");
    assert_eq!(spec["spec"]["categories"], json!(["Dhaka", "Chattogram"]));
    let saved = call(
        &mut s,
        &json!({"cmd":"chart_save","spec":spec["spec"],
                "binding":{"table":"Branches","category_column":"Branch","series_columns":["Deposits"]}}),
    );
    let id = saved["id"].as_str().unwrap().to_owned();
    let svg = call(&mut s, &json!({"cmd":"chart_svg","id":id}));
    assert!(svg["svg"].as_str().unwrap().starts_with("<svg"));
    let uses = call(
        &mut s,
        &json!({"cmd":"calc_referenced_by","table":"Branches"}),
    );
    assert!(uses["uses"].to_string().contains(&id));

    // Edit the table in Calc: the bound chart follows.
    let sheet = t["sheet"].as_str().unwrap().to_owned();
    call(
        &mut s,
        &json!({"cmd":"calc_set_cell","sheet":sheet,"row":2,"col":2,"input":"500"}),
    );
    let svg2 = call(&mut s, &json!({"cmd":"chart_svg","id":id}));
    assert_ne!(svg["svg"], svg2["svg"]);

    // A Group step with a grand total: charts leave the Total row out
    // when asked, and say how many there are.
    let steps = json!([{"op":"limit","count":2},
        {"op":"group","by":["Branch"],"aggregates":[{"name":"N","function":"count"}],"totals":"grand"}]);
    let r = call(
        &mut s,
        &json!({"cmd":"data_set_steps","pipeline":pipeline,"steps":steps}),
    );
    assert_eq!(kind(&r), "data", "{r}");
    let sent = call(
        &mut s,
        &json!({"cmd":"data_send_to_calc","pipeline":pipeline,"table":"ByBranch"}),
    );
    assert_eq!(kind(&sent), "sent_to_calc", "{sent}");
    let ask = |skip: bool| {
        json!({"cmd":"chart_from_table","table":"ByBranch","kind":"bar","category_column":"Branch",
               "series_columns":[{"column":"N"}],"skip_totals":skip})
    };
    let with = call(&mut s, &ask(false));
    assert_eq!(kind(&with), "chart_spec", "{with}");
    assert_eq!(with["total_rows"], 1);
    assert!(with["spec"]["categories"].to_string().contains("Total"));
    let without = call(&mut s, &ask(true));
    assert_eq!(without["total_rows"], 1);
    assert_eq!(without["spec"]["categories"].as_array().unwrap().len(), 2);
    assert!(!without["spec"]["categories"].to_string().contains("Total"));
    assert_eq!(
        without["spec"]["series"][0]["values"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let saved = call(
        &mut s,
        &json!({"cmd":"chart_save","spec":without["spec"],
                "binding":{"table":"ByBranch","category_column":"Branch","series_columns":["N"],"skip_totals":true}}),
    );
    assert_eq!(kind(&saved), "chart_saved", "{saved}");
}

#[test]
fn linked_files_wait_for_the_trust_banner() {
    if worker_exe().is_none() {
        eprintln!("data worker not built; skipping");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let csv = dir.path().join("deposits.csv");
    std::fs::write(&csv, "Branch,Deposits\nDhaka,120\n").unwrap();
    let mut s = session();
    s.host_mut().open.push_back(csv);
    let r = call(&mut s, &json!({"cmd":"data_add_file","format":"csv"}));
    assert_eq!(kind(&r), "data", "{r}");
    assert_no_path(&r, dir.path());
    assert_eq!(r["sources"][0]["file_name"], "deposits.csv");
    assert_eq!(r["sources"][0]["readable"], true);
    let pipeline = r["pipelines"][0]["id"].as_str().unwrap().to_owned();
    let sent = call(
        &mut s,
        &json!({"cmd":"data_send_to_calc","pipeline":pipeline,"table":"Deposits"}),
    );
    assert_eq!(kind(&sent), "sent_to_calc", "{sent}");

    let file = dir.path().join("linked.dgd");
    s.host_mut().save.push_back(file.clone());
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");

    // Reopened: the link is pending until approved.
    let mut t = session();
    t.host_mut().open.push_back(file);
    let opened = call(&mut t, &json!({"cmd":"open_document"}));
    assert_no_path(&opened, dir.path());
    let pending = &opened["state"]["trust_pending"];
    assert_eq!(pending[0]["file_name"], "deposits.csv");
    let refresh = call(&mut t, &json!({"cmd":"refresh_all"}));
    assert_eq!(kind(&refresh), "error");
    assert!(
        refresh["message"]
            .as_str()
            .unwrap()
            .contains("Trust Banner")
    );
    let preview = call(&mut t, &json!({"cmd":"data_preview","pipeline":pipeline}));
    assert_eq!(kind(&preview), "error");
    assert_no_path(&preview, dir.path());

    let source = pending[0]["source"].as_str().unwrap().to_owned();
    let ok = call(&mut t, &json!({"cmd":"trust_approve","source":source}));
    assert_eq!(ok["trust_pending"], json!([]));
    let refresh = call(&mut t, &json!({"cmd":"refresh_all"}));
    assert_eq!(kind(&refresh), "state", "{refresh}");
}

#[test]
fn errors_never_show_folders() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session();
    let missing = dir.path().join("nope").join("missing.dgd");
    s.host_mut().open.push_back(missing);
    let r = call(&mut s, &json!({"cmd":"open_document"}));
    assert_eq!(kind(&r), "error");
    assert_no_path(&r, dir.path());
}

#[test]
fn session_can_be_shared_across_threads() {
    fn assert_send<T: Send>() {}
    assert_send::<Session<FakeHost>>();
}

#[test]
fn calc_tables_names_renames_and_undo() {
    let mut s = session();
    call(&mut s, &json!({"cmd":"calc_add_sheet","name":"Data"}));
    // Typing a block of cells at once, as a paste does.
    let r = call(
        &mut s,
        &json!({"cmd":"calc_set_cells","sheet":"Data","top":1,"left":1,
                "rows":[["Item","Amount"],["Cash","10"],["Loans","20"]]}),
    );
    assert_eq!(kind(&r), "calc_changed", "{r}");
    let r = call(
        &mut s,
        &json!({"cmd":"calc_create_table","sheet":"Data","name":"Sales",
                "range":{"top":1,"left":1,"bottom":3,"right":2},"header":true}),
    );
    assert_eq!(kind(&r), "calc_changed", "{r}");
    assert_eq!(r["state"]["calc_undo_label"], "New table Sales");
    let r = call(
        &mut s,
        &json!({"cmd":"calc_define_name","name":"Total","refers_to":"Data!B3"}),
    );
    assert_eq!(kind(&r), "calc_changed", "{r}");
    let ov = call(&mut s, &json!({"cmd":"calc_overview"}));
    assert_eq!(ov["names"][0]["name"], "Total", "{ov}");
    // A named cell works as a Data Pill.
    let pills = call(
        &mut s,
        &json!({"cmd":"resolve_pills","references":["Total"]}),
    );
    assert_eq!(pills["values"], json!(["20"]), "{pills}");

    let sec = first_section(&mut s);
    insert(
        &mut s,
        &sec,
        0,
        paragraph(
            "b000000000000000000000003",
            json!([{"type":"data_pill","reference":"Sales[Amount]"},
                   {"type":"text","text":" and "},
                   {"type":"data_pill","reference":"Total"}]),
        ),
    );
    let imp = call(
        &mut s,
        &json!({"cmd":"calc_impact","target":{"type":"table","name":"Sales"}}),
    );
    assert_eq!(imp["sentences"], 1, "{imp}");

    // Renaming the table rewrites the sentence in the same step.
    let r = call(
        &mut s,
        &json!({"cmd":"calc_rename_table","table":"Sales","name":"Revenue"}),
    );
    assert_eq!(kind(&r), "calc_changed", "{r}");
    let text = r["document"].to_string();
    assert!(text.contains("Revenue[Amount]"), "{text}");
    let r = call(
        &mut s,
        &json!({"cmd":"calc_update_name","name":"Total","new_name":"GrandTotal","refers_to":"Data!B3"}),
    );
    assert!(r["document"].to_string().contains("GrandTotal"), "{r}");

    // A document edit after a rename blocks undoing the rename from Calc.
    insert(
        &mut s,
        &sec,
        1,
        paragraph(
            "b000000000000000000000004",
            json!([{"type":"text","text":"Later"}]),
        ),
    );
    let r = call(&mut s, &json!({"cmd":"calc_undo"}));
    assert_eq!(kind(&r), "error", "{r}");
    // The document's own undo steps back through both.
    call(&mut s, &json!({"cmd":"undo"}));
    let r = call(&mut s, &json!({"cmd":"undo"}));
    let text = r["document"].to_string();
    assert!(text.contains("\"Total\""), "{text}");
    let r = call(&mut s, &json!({"cmd":"calc_undo"}));
    assert!(r["document"].to_string().contains("Sales[Amount]"), "{r}");
    let ov = call(&mut s, &json!({"cmd":"calc_overview"}));
    assert_eq!(ov["tables"][0]["name"], "Sales");
    let r = call(&mut s, &json!({"cmd":"calc_redo"}));
    assert!(r["document"].to_string().contains("Revenue[Amount]"), "{r}");

    // Formats and frozen panes show in the grid.
    call(
        &mut s,
        &json!({"cmd":"calc_format","sheet":"Data","range":{"top":2,"left":1,"bottom":2,"right":2},
                "change":{"type":"bold","value":true}}),
    );
    call(
        &mut s,
        &json!({"cmd":"calc_freeze","sheet":"Data","rows":1,"columns":0}),
    );
    let g = call(
        &mut s,
        &json!({"cmd":"calc_cells","sheet":"Data","top":3,"left":1,"rows":2,"cols":2}),
    );
    assert_eq!(g["frozen_rows"], 1, "{g}");
    assert_eq!(g["row_numbers"], json!([1, 3]), "{g}");

    // Bad names and the last sheet are refused, and nothing changes.
    let r = call(
        &mut s,
        &json!({"cmd":"calc_define_name","name":"A1","refers_to":"Data!B3"}),
    );
    assert_eq!(kind(&r), "error", "{r}");
    // Deleting a sheet says which tables went with it, and undo brings
    // them back.
    let before = call(&mut s, &json!({"cmd":"state"}))["broken"].clone();
    let r = call(&mut s, &json!({"cmd":"calc_delete_sheet","sheet":"Data"}));
    assert_eq!(r["message"], "Deleted with the sheet: Revenue.", "{r}");
    assert_ne!(r["state"]["broken"], before);
    call(&mut s, &json!({"cmd":"calc_undo"}));
    let st = call(&mut s, &json!({"cmd":"state"}));
    assert_eq!(st["broken"], before, "{st}");
    call(&mut s, &json!({"cmd":"calc_delete_sheet","sheet":"Sheet1"}));
    let r = call(&mut s, &json!({"cmd":"calc_delete_sheet","sheet":"Data"}));
    assert_eq!(kind(&r), "error", "{r}");
}

#[test]
fn calc_copy_and_cut_keep_formulas() {
    let mut s = session();
    call(
        &mut s,
        &json!({"cmd":"calc_set_cells","sheet":"Sheet1","top":1,"left":1,
                "rows":[["2","=A1*10"]]}),
    );
    let range = json!({"top":1,"left":1,"bottom":1,"right":2});
    let r = call(
        &mut s,
        &json!({"cmd":"calc_copy","sheet":"Sheet1","range":range}),
    );
    assert_eq!(kind(&r), "calc_clip", "{r}");
    assert_eq!(r["text"], "2\t20", "{r}");
    let r = call(
        &mut s,
        &json!({"cmd":"calc_paste","sheet":"Sheet1","top":3,"left":1}),
    );
    assert_eq!(kind(&r), "calc_changed", "{r}");
    assert_eq!(r["state"]["calc_undo_label"], "Paste in Calc");
    let cells = call(
        &mut s,
        &json!({"cmd":"calc_cells","sheet":"Sheet1","top":1,"left":1,"rows":3,"cols":2}),
    );
    assert_eq!(cells["cells"][2][1]["formula"], "=A3*10", "{cells}");
    let r = call(
        &mut s,
        &json!({"cmd":"calc_paste","sheet":"Sheet1","top":5,"left":1,"mode":"values","transpose":true}),
    );
    assert_eq!(kind(&r), "calc_changed", "{r}");

    // A cut moves the formula unchanged and can be pasted once.
    call(
        &mut s,
        &json!({"cmd":"calc_copy","sheet":"Sheet1","range":range,"cut":true}),
    );
    let r = call(
        &mut s,
        &json!({"cmd":"calc_paste","sheet":"Sheet1","top":1,"left":4}),
    );
    assert_eq!(r["state"]["calc_undo_label"], "Move cells in Calc", "{r}");
    let cells = call(
        &mut s,
        &json!({"cmd":"calc_cells","sheet":"Sheet1","top":1,"left":1,"rows":6,"cols":5}),
    );
    assert_eq!(cells["cells"][0][4]["formula"], "=A1*10", "{cells}");
    assert_eq!(cells["cells"][0][1]["kind"], "empty", "{cells}");
    assert_eq!(cells["cells"][5][0]["text"], "20", "{cells}");
    let r = call(
        &mut s,
        &json!({"cmd":"calc_paste","sheet":"Sheet1","top":9,"left":1}),
    );
    assert_eq!(kind(&r), "error", "{r}");
}

#[test]
fn calc_tables_feed_the_data_panel_without_loops() {
    if worker_exe().is_none() {
        eprintln!("data worker not built; skipping");
        return;
    }
    let mut s = session();
    call(&mut s, &json!({"cmd":"calc_add_sheet","name":"Data"}));
    call(
        &mut s,
        &json!({"cmd":"calc_set_cells","sheet":"Data","top":1,"left":1,
                "rows":[["Branch","Month","Amount"],["Dhaka","Jan","10"],["Dhaka","Feb","20"],
                        ["Sylhet","Jan","5"]]}),
    );
    call(
        &mut s,
        &json!({"cmd":"calc_create_table","sheet":"Data","name":"Sales",
                "range":{"top":1,"left":1,"bottom":4,"right":3},"header":true}),
    );
    let r = call(
        &mut s,
        &json!({"cmd":"data_add_calc_source","table":"Sales"}),
    );
    assert_eq!(kind(&r), "data", "{r}");
    assert_eq!(r["sources"][0]["kind"], "calc");
    let pipeline = r["pipelines"][0]["id"].as_str().unwrap().to_owned();

    // Summarise columns.
    let sm = call(&mut s, &json!({"cmd":"data_summary","pipeline":pipeline}));
    assert_eq!(kind(&sm), "summary", "{sm}");
    assert_eq!(sm["rows"], 3, "{sm}");
    assert_eq!(sm["columns"][0]["name"], "Branch");
    assert_eq!(sm["columns"][0]["distinct"], 2);
    assert_eq!(sm["columns"][0]["lowest"], "Dhaka");
    assert_eq!(sm["columns"][2]["empty"], 0);

    // Find values for a pivot, and a pivot that uses them.
    let v = call(
        &mut s,
        &json!({"cmd":"data_distinct","pipeline":pipeline,"column":"Month"}),
    );
    assert_eq!(v["values"], json!(["Feb", "Jan"]), "{v}");
    let steps = json!([
        {"op":"pivot","rows":["Branch"],"pivot_column":"Month","function":"sum","column":"Amount",
         "values":[{"value":"Jan","as":"Jan"},{"value":"Feb","as":"Feb"}]},
        {"op":"sort","by":[{"column":"Branch"}]}
    ]);
    let r = call(
        &mut s,
        &json!({"cmd":"data_set_steps","pipeline":pipeline,"steps":steps,"off":[1]}),
    );
    assert_eq!(r["pipelines"][0]["off"], json!([1]), "{r}");
    let rows = call(&mut s, &json!({"cmd":"data_preview","pipeline":pipeline}));
    assert_eq!(rows["total"], 2, "{rows}");
    let before = call(
        &mut s,
        &json!({"cmd":"data_preview","pipeline":pipeline,"upto":0}),
    );
    assert_eq!(before["total"], 3, "{before}");

    let sent = call(
        &mut s,
        &json!({"cmd":"data_send_to_calc","pipeline":pipeline,"table":"SalesPivot"}),
    );
    assert_eq!(kind(&sent), "sent_to_calc", "{sent}");

    // A table cannot be filled from steps that read it.
    let loop_ = call(
        &mut s,
        &json!({"cmd":"data_send_to_calc","pipeline":pipeline,"table":"Sales"}),
    );
    assert_eq!(kind(&loop_), "error", "{loop_}");
    assert!(
        loop_["message"].as_str().unwrap().contains("itself"),
        "{loop_}"
    );

    // Editing the Calc table reaches the data engine, and Refresh All
    // refills the pivot.
    call(
        &mut s,
        &json!({"cmd":"calc_set_cell","sheet":"Data","row":4,"col":3,"input":"7"}),
    );
    let r = call(&mut s, &json!({"cmd":"refresh_all"}));
    assert_ne!(kind(&r), "error", "{r}");
    let ov = call(&mut s, &json!({"cmd":"calc_overview"}));
    let pivot = ov["tables"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "SalesPivot")
        .unwrap()
        .clone();
    let cells = call(
        &mut s,
        &json!({"cmd":"calc_cells","sheet":pivot["sheet"],"top":1,"left":1,"rows":3,"cols":3}),
    );
    assert!(cells.to_string().contains("\"7\""), "{cells}");

    // A join's match count.
    call(
        &mut s,
        &json!({"cmd":"data_paste","name":"Heads","text":"Branch\tHead\nDhaka\tRahim\n"}),
    );
    let view = call(&mut s, &json!({"cmd":"data_state"}));
    let heads = view["pipelines"].as_array().unwrap().last().unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let steps = json!([{"op":"join","right":{"pipeline":heads},"how":"left",
        "on":[{"left":"Branch","right":"Branch"}],"columns":[{"column":"Head","as":"Head"}]}]);
    call(
        &mut s,
        &json!({"cmd":"data_set_steps","pipeline":pipeline,"steps":steps}),
    );
    let j = call(
        &mut s,
        &json!({"cmd":"data_join_summary","pipeline":pipeline,"step":0}),
    );
    assert_eq!(j["left_rows"], 3, "{j}");
    assert_eq!(j["matched_rows"], 2, "{j}");
}

/// With the real data engine; `settings_ops_tests.rs` has the rest.
#[test]
fn views_read_the_settings_of_the_open_document() {
    let mut s = session();
    let mut ok = |request: Value| {
        let r = call(&mut s, &request);
        assert_ne!(kind(&r), "error", "{request}: {r}");
        r
    };
    let r = ok(json!({"cmd":"data_paste","name":"Sales",
        "text":"Period,Year,Closed,Amount\nQ3,2026,2026-09-30,10\nQ4,2026,2026-12-31,20\nQ4,2025,2025-12-31,5\n"}));
    let base = r["pipelines"][0]["id"].clone();
    let compare = |column: &str, op: &str, setting: &str| {
        json!({"op":"filter","condition":{"kind":"compare","op":op,
            "left":{"kind":"column","name":column},"right":{"kind":"setting","name":setting}}})
    };
    let steps = json!([
        compare("Period", "eq", "Period"),
        compare("Year", "eq", "Year"),
        compare("Closed", "le", "As at"),
    ]);
    ok(json!({"cmd":"data_add_view","input":base,"name":"Now","steps":steps}));
    let set = |name: &str, kind: &str, value: Value| json!({"cmd":"set_document_setting","name":name,"value":{"type":kind,"value":value}});
    ok(set("Period", "text", json!("Q4")));
    ok(set("Year", "number", json!(2026)));
    ok(set("As at", "date", json!("2026-12-31")));
    let r = ok(json!({"cmd":"data_state"}));
    let view = r["pipelines"][1]["id"].clone();
    let r = ok(json!({"cmd":"data_preview","pipeline":view}));
    assert_eq!(r["total"], 1, "{r}");
    let distinct = json!({"cmd":"data_distinct","pipeline":base,"column":"Amount",
        "steps":[compare("Period", "eq", "Period")]});
    assert_eq!(ok(distinct)["values"], json!([5, 20]));
    ok(json!({"cmd":"data_send_to_calc","pipeline":view,"table":"Now"}));
    let amount = json!({"cmd":"resolve_pills","references":["Now[Amount]"]});
    assert_eq!(ok(amount.clone())["values"], json!(["20"]));

    // Another document of the file, for the year before.
    let first = ok(json!({"cmd":"state"}))["document"].clone();
    ok(json!({"cmd":"add_document","title":"Last year"}));
    ok(set("Year", "number", json!(2025)));
    assert_eq!(ok(amount.clone())["values"], json!(["5"]));
    let r = ok(json!({"cmd":"switch_document","id":first}));
    assert_eq!(r["state"]["broken"], json!([]));
    assert_eq!(ok(amount)["values"], json!(["20"]));
}

#[test]
fn pivot_views_have_names_and_go_with_their_source() {
    let mut s = session();
    let r = call(
        &mut s,
        &json!({"cmd":"data_paste","name":"Sales",
                "text":"Branch,Month,Kind,Amount\nDhaka,Jan,A,10\nDhaka,Feb,B,20\nSylhet,Jan,A,5\n"}),
    );
    assert_eq!(kind(&r), "data", "{r}");
    let source = r["sources"][0]["id"].as_str().unwrap().to_owned();
    let base = r["pipelines"][0]["id"].as_str().unwrap().to_owned();

    // Find values for a key joined from two fields, after a filter.
    let key = json!([
        {"op":"filter","condition":{"kind":"in","expr":{"kind":"column","name":"Branch"},"values":["Dhaka"]}},
        {"op":"calculated_column","name":"Key","expr":{"kind":"call","function":"concat","args":[
            {"kind":"column","name":"Month"},{"kind":"literal","value":" · "},{"kind":"column","name":"Kind"}]}}
    ]);
    let v = call(
        &mut s,
        &json!({"cmd":"data_distinct","pipeline":base,"column":"Key","steps":key}),
    );
    assert_eq!(v["values"], json!(["Feb · B", "Jan · A"]), "{v}");

    // A named view on the source, with a pivot of two summaries.
    let mut steps = key.as_array().unwrap().clone();
    steps.push(json!({"op":"pivot","rows":["Branch"],"pivot_column":"Key","function":"sum","column":"Amount",
        "values":[{"value":"Feb · B","as":"Feb · B"},{"value":"Jan · A","as":"Jan · A"}],
        "measures":[{"function":"count","names":["Feb · B · Count","Jan · A · Count"]}]}));
    let r = call(
        &mut s,
        &json!({"cmd":"data_add_view","input":base,"name":"Pivot of Sales","steps":steps}),
    );
    assert_eq!(kind(&r), "data", "{r}");
    let view = r["pipelines"][1].clone();
    assert_eq!(view["name"], "Pivot of Sales", "{r}");
    assert_eq!(view["input"], base.as_str());
    let rows = call(&mut s, &json!({"cmd":"data_preview","pipeline":view["id"]}));
    assert_eq!(
        rows["columns"],
        json!([
            "Branch",
            "Feb · B",
            "Jan · A",
            "Feb · B · Count",
            "Jan · A · Count"
        ]),
        "{rows}"
    );
    assert_eq!(rows["total"], 1, "{rows}");

    // An empty name is refused; removing the source removes the view too.
    let bad = call(
        &mut s,
        &json!({"cmd":"data_add_view","input":base,"name":"  ","steps":[]}),
    );
    assert_eq!(kind(&bad), "error", "{bad}");
    let r = call(&mut s, &json!({"cmd":"data_remove_source","source":source}));
    assert_eq!(r["pipelines"], json!([]), "{r}");
}

#[test]
fn pivot_charts_read_their_view_and_follow_edit_pivot() {
    let mut s = session();
    let r = call(
        &mut s,
        &json!({"cmd":"data_paste","name":"Sales",
                "text":"Branch,Kind,Amount\nDhaka,A,10\nDhaka,B,20\nSylhet,A,5\n"}),
    );
    let base = r["pipelines"][0]["id"].as_str().unwrap().to_owned();
    let layout = json!({"filters":[],"rows":["Branch"],"columns":[],
        "values":[{"column":"Amount","function":"sum"}],"totals":"grand"});
    let steps = json!([{"op":"group","by":["Branch"],"totals":"grand",
        "aggregates":[{"name":"Sum of Amount","function":"sum","column":"Amount"}]}]);
    let r = call(
        &mut s,
        &json!({"cmd":"data_add_view","input":base,"name":"By branch","steps":steps,"pivot":layout}),
    );
    assert_eq!(kind(&r), "data", "{r}");
    let view = r["pipelines"][1]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        r["pipelines"][1]["pivot"], layout,
        "the layout comes back for Edit pivot"
    );

    // A chart straight from the view, with the grand total left out.
    let spec = call(
        &mut s,
        &json!({"cmd":"chart_from_view","view":view,"kind":"bar","category_column":"Branch",
                "series_columns":[{"column":"Sum of Amount"}],"skip_totals":true}),
    );
    assert_eq!(kind(&spec), "chart_spec", "{spec}");
    assert_eq!(spec["total_rows"], 1, "{spec}");
    assert_eq!(
        spec["spec"]["categories"],
        json!(["Dhaka", "Sylhet"]),
        "{spec}"
    );
    assert_eq!(
        spec["spec"]["series"][0]["values"],
        json!([30.0, 5.0]),
        "{spec}"
    );

    // Saved with a name and a view binding.
    let mut chart = spec["spec"].clone();
    chart["name"] = json!("  Sales by branch ");
    let binding = json!({"view":view,"category_column":"Branch","series_columns":["Sum of Amount"],"skip_totals":true});
    let saved = call(
        &mut s,
        &json!({"cmd":"chart_save","spec":chart,"binding":binding}),
    );
    assert_eq!(kind(&saved), "chart_saved", "{saved}");
    let id = saved["id"].as_str().unwrap().to_owned();
    let info = call(&mut s, &json!({"cmd":"chart_get","id":id}));
    assert_eq!(info["spec"]["name"], "Sales by branch", "{info}");
    assert_eq!(info["binding"]["view"], view.as_str(), "{info}");
    assert!(info["binding"].get("table").is_none(), "{info}");

    // A binding must name exactly one source.
    let both = json!({"table":"T","view":view,"series_columns":["Sum of Amount"]});
    let bad = call(
        &mut s,
        &json!({"cmd":"chart_save","spec":spec["spec"],"binding":both}),
    );
    assert_eq!(kind(&bad), "error", "{bad}");

    // Edit pivot: only Dhaka is kept; the chart follows.
    let layout = json!({"filters":[{"column":"Branch","keep":["Dhaka"]}],"rows":["Branch"],"columns":[],
        "values":[{"column":"Amount","function":"sum"}],"totals":"grand"});
    let steps = json!([
        {"op":"filter","condition":{"kind":"in","expr":{"kind":"column","name":"Branch"},"values":["Dhaka"]}},
        {"op":"group","by":["Branch"],"totals":"grand",
         "aggregates":[{"name":"Sum of Amount","function":"sum","column":"Amount"}]}]);
    let r = call(
        &mut s,
        &json!({"cmd":"data_update_view","view":view,"name":"Dhaka only","steps":steps,"pivot":layout}),
    );
    assert_eq!(kind(&r), "data", "{r}");
    assert_eq!(r["pipelines"][1]["name"], "Dhaka only", "{r}");
    assert_eq!(r["pipelines"][1]["pivot"], layout, "{r}");
    let info = call(&mut s, &json!({"cmd":"chart_get","id":id}));
    assert_eq!(info["spec"]["categories"], json!(["Dhaka"]), "{info}");
    assert_eq!(info["spec"]["series"][0]["values"], json!([30.0]), "{info}");

    // A bad layout is refused; a source pipeline cannot be edited as a view.
    let bad = call(
        &mut s,
        &json!({"cmd":"data_update_view","view":view,"name":"x","steps":[],
                "pivot":{"values":[{"function":"sum"}]}}),
    );
    assert_eq!(kind(&bad), "error", "{bad}");
    let bad = call(
        &mut s,
        &json!({"cmd":"data_update_view","view":base,"name":"x","steps":[]}),
    );
    assert_eq!(kind(&bad), "error", "{bad}");

    // Removing the view leaves the chart with its last values, unbound.
    call(&mut s, &json!({"cmd":"data_remove_source","source":view}));
    let info = call(&mut s, &json!({"cmd":"chart_get","id":id}));
    assert!(info.get("binding").is_none(), "{info}");
    assert_eq!(info["spec"]["categories"], json!(["Dhaka"]), "{info}");
}

#[test]
fn calc_header_and_cell_formats_reach_the_report_data() {
    let mut s = session();
    call(&mut s, &json!({"cmd":"calc_add_sheet","name":"Data"}));
    call(
        &mut s,
        &json!({"cmd":"calc_set_cells","sheet":"Data","top":1,"left":1,
                "rows":[["Item","Amount"],["Cash","10"]]}),
    );
    call(
        &mut s,
        &json!({"cmd":"calc_create_table","sheet":"Data","name":"Sales",
                "range":{"top":1,"left":1,"bottom":2,"right":2},"header":true}),
    );
    for change in [
        json!({"type":"fill","value":"#FDE68A"}),
        json!({"type":"bold","value":true}),
    ] {
        let r = call(
            &mut s,
            &json!({"cmd":"calc_format","sheet":"Data",
                    "range":{"top":1,"left":1,"bottom":2,"right":2},"change":change}),
        );
        assert_eq!(kind(&r), "calc_changed", "{r}");
    }
    // The document's table view reads the looks with the cells.
    let cells = call(
        &mut s,
        &json!({"cmd":"calc_cells","sheet":"Data","top":1,"left":1,"rows":2,"cols":2}),
    );
    assert_eq!(cells["cells"][0][0]["look"]["fill"], "#FDE68A", "{cells}");
    assert_eq!(cells["cells"][1][1]["look"]["bold"], true, "{cells}");
    // The live preview (and so the PDF) compiles with them.
    let sec = first_section(&mut s);
    insert(
        &mut s,
        &sec,
        0,
        json!({"id":"b000000000000000000000009","content":{"type":"table","table":"Sales"}}),
    );
    let preview = call(&mut s, &json!({"cmd":"preview","max_pages":1}));
    assert_eq!(kind(&preview), "preview", "{preview}");
}

#[test]
fn charts_panel_lists_renames_duplicates_and_deletes_with_undo() {
    let mut s = session();
    // A table made from the document, then a live chart on it.
    let t = call(
        &mut s,
        &json!({"cmd":"doc_new_table","name":"Sales",
                "cells":[["Branch","Amount"],["Dhaka","10"],["Sylhet","4"]],"header":true}),
    );
    assert_eq!(kind(&t), "doc_table", "{t}");
    assert_eq!(t["table"], "Sales");
    let spec = call(
        &mut s,
        &json!({"cmd":"chart_from_table","table":"Sales","kind":"bar","category_column":"Branch",
                "series_columns":[{"column":"Amount"}]}),
    );
    assert_eq!(kind(&spec), "chart_spec", "{spec}");
    let saved = call(
        &mut s,
        &json!({"cmd":"chart_save","spec":spec["spec"],
                "binding":{"table":"Sales","category_column":"Branch","series_columns":["Amount"]}}),
    );
    let id = saved["id"].as_str().unwrap().to_owned();
    let section = first_section(&mut s);
    let block = "b000000000000000000000c01";
    let r = insert(
        &mut s,
        &section,
        1,
        json!({"id": block, "content": {"type":"chart","chart": id}}),
    );
    assert_eq!(kind(&r), "edited", "{r}");

    let list = call(&mut s, &json!({"cmd":"chart_list"}));
    assert_eq!(kind(&list), "chart_list", "{list}");
    let c = &list["charts"][0];
    assert_eq!(c["id"], id.as_str());
    assert_eq!(c["source"], "Calc table Sales");
    assert_eq!(c["live"], true);
    assert_eq!(c["blocks"], json!([block]));

    // Rename, then undo it through Calc's history.
    let r = call(
        &mut s,
        &json!({"cmd":"chart_rename","id":id,"name":"  Sales by branch "}),
    );
    assert_eq!(kind(&r), "calc_changed", "{r}");
    let list = call(&mut s, &json!({"cmd":"chart_list"}));
    assert_eq!(list["charts"][0]["name"], "Sales by branch");
    call(&mut s, &json!({"cmd":"calc_undo"}));
    let list = call(&mut s, &json!({"cmd":"chart_list"}));
    assert!(list["charts"][0]["name"].is_null(), "{list}");
    call(&mut s, &json!({"cmd":"calc_redo"}));

    // Duplicate: a new, unplaced chart with the same live link.
    let dup = call(&mut s, &json!({"cmd":"chart_duplicate","id":id}));
    assert_eq!(kind(&dup), "chart_saved", "{dup}");
    let copy = dup["id"].as_str().unwrap().to_owned();
    assert_ne!(copy, id);
    let list = call(&mut s, &json!({"cmd":"chart_list"}));
    let c = list["charts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == copy.as_str())
        .unwrap()
        .clone();
    assert_eq!(c["name"], "Sales by branch (copy)");
    assert_eq!(c["live"], true);
    assert_eq!(c["blocks"], json!([]));
    let got = call(&mut s, &json!({"cmd":"chart_get","id":copy}));
    assert_eq!(got["binding"]["table"], "Sales");

    // An unplaced chart goes at once.
    let r = call(&mut s, &json!({"cmd":"chart_delete","id":copy}));
    assert_eq!(kind(&r), "calc_changed", "{r}");
    assert!(r["document"].is_null());

    // A placed chart needs remove_from_document; then its block goes in
    // the same step, and one undo brings both back.
    let r = call(&mut s, &json!({"cmd":"chart_delete","id":id}));
    assert_eq!(kind(&r), "error", "{r}");
    assert!(
        r["message"]
            .as_str()
            .unwrap()
            .contains("shown in the document")
    );
    let r = call(
        &mut s,
        &json!({"cmd":"chart_delete","id":id,"remove_from_document":true}),
    );
    assert_eq!(kind(&r), "calc_changed", "{r}");
    assert!(!r["document"].to_string().contains(block));
    assert_eq!(
        call(&mut s, &json!({"cmd":"chart_list"}))["charts"],
        json!([])
    );
    assert_eq!(
        r["state"]["undo_label"],
        format!("Delete chart Sales by branch")
    );
    // Undo from the document side follows the joint step.
    let r = call(&mut s, &json!({"cmd":"undo"}));
    assert!(r.to_string().contains(block), "{r}");
    let list = call(&mut s, &json!({"cmd":"chart_list"}));
    assert_eq!(list["charts"][0]["blocks"], json!([block]));
    let svg = call(&mut s, &json!({"cmd":"chart_svg","id":id}));
    assert_eq!(kind(&svg), "chart", "{svg}");

    assert_eq!(
        kind(&call(
            &mut s,
            &json!({"cmd":"chart_rename","id":"chart99","name":"x"})
        )),
        "error"
    );
}

/// Phase WP session 10: merged cells from Calc to the pages, and pasted.
#[test]
fn merged_cells_in_calc_and_on_the_pages() {
    let mut s = session();
    let sec = first_section(&mut s);
    let r = call(
        &mut s,
        &json!({"cmd":"edit","label":"Paste","commands":[{"op":"insert_block","section":sec,"index":0,
                "block":{"id":"tb","content":{"type":"table","table":"P"}}}],
            "tables":[{"name":"P","header":true,
                "cells":[[{"text":"Item"},{"text":"Old"},{"text":"New"}],
                         [{"text":"Assets"},{},{}],
                         [{"text":"Cash"},{"text":"1"},{"text":"2"}]],
                "merges":[{"top":2,"left":1,"bottom":2,"right":3},
                          {"top":1,"left":2,"bottom":2,"right":2}]}]}),
    );
    assert_ne!(kind(&r), "error", "{r}");
    let cell = |s: &mut Session<FakeHost>, row: usize, col: usize| {
        call(
            s,
            &json!({"cmd":"live_cell","block":"tb","row":row,"col":col}),
        )
    };
    let under = cell(&mut s, 1, 2);
    // The merge of a name with data can't be; the other one came along.
    assert_eq!(
        under["merges"],
        json!([{"row":1,"col":0,"rows":1,"cols":3}]),
        "{under}"
    );
    assert_eq!(
        (&under["input"], &under["col"]),
        (&json!("Assets"), &json!(1))
    );
    let merge = |s: &mut Session<FakeHost>, area: [i32; 4], change: &str| {
        let [top, left, bottom, right] = area;
        call(
            s,
            &json!({"cmd":"calc_merge","sheet":"Document tables","change":change,
                    "range":{"top":top,"left":left,"bottom":bottom,"right":right}}),
        )
    };
    let r = merge(&mut s, [3, 2, 3, 3], "center");
    assert!(
        r["message"].as_str().unwrap().contains("1 other cell was"),
        "{r}"
    );
    assert_eq!(r["state"]["calc_undo_label"], "Merge cells");
    let grid = |s: &mut Session<FakeHost>, left: i32| {
        call(
            s,
            &json!({"cmd":"calc_cells","sheet":"Document tables","top":2,"left":left,"rows":2,"cols":2}),
        )
    };
    let g = grid(&mut s, 1);
    assert_eq!(g["merges"].as_array().unwrap().len(), 2, "{g}");
    assert_eq!(g["cells"][1][1]["look"]["align"], "center");
    // Scrolled past its first column, a merged cell still shows its text.
    let g = grid(&mut s, 2);
    assert_eq!(g["cells"][0][0]["text"], "Assets", "{g}");
    assert_eq!(kind(&merge(&mut s, [1, 1, 2, 1], "merge")), "error");
    call(&mut s, &json!({"cmd":"calc_undo"}));
    assert_eq!(grid(&mut s, 2)["cells"][1][1]["text"], "2");
    merge(&mut s, [2, 2, 2, 2], "unmerge");
    assert!(cell(&mut s, 1, 2).get("merges").is_none());
}

#[test]
fn new_tables_from_the_document_stack_on_their_own_sheet() {
    let mut s = session();
    let r = call(
        &mut s,
        &json!({"cmd":"doc_new_table","name":"Table1","columns":3,"rows":4}),
    );
    assert_eq!(kind(&r), "doc_table", "{r}");
    let r = call(
        &mut s,
        &json!({"cmd":"doc_new_table","name":"Rates","cells":[["1.5","2"],["3"]]}),
    );
    assert_eq!(kind(&r), "doc_table", "{r}");
    let ov = call(&mut s, &json!({"cmd":"calc_overview"}));
    let tables = ov["tables"].as_array().unwrap();
    let t1 = tables.iter().find(|t| t["name"] == "Table1").unwrap();
    let t2 = tables.iter().find(|t| t["name"] == "Rates").unwrap();
    assert_eq!(t1["sheet"], "Document tables");
    assert_eq!(t2["sheet"], "Document tables");
    assert_eq!(t1["header_row"], 1);
    // Table1: header row 1 and 4 data rows (2-5); one empty row; Rates
    // gets a Column1… header row above its pasted cells.
    assert_eq!(t2["header_row"], 7);
    assert_eq!(t2["rows"], 2);
    assert_eq!(t2["columns"], json!(["Column1", "Column2"]));

    // A taken or bad name changes nothing.
    let before = call(&mut s, &json!({"cmd":"calc_overview"}));
    for name in ["Rates", "1bad", ""] {
        let r = call(
            &mut s,
            &json!({"cmd":"doc_new_table","name":name,"cells":[["9"]]}),
        );
        assert_eq!(kind(&r), "error", "{name}: {r}");
    }
    let r = call(
        &mut s,
        &json!({"cmd":"doc_new_table","name":"Big","columns":0,"rows":2}),
    );
    assert_eq!(kind(&r), "error", "{r}");
    let after = call(&mut s, &json!({"cmd":"calc_overview"}));
    assert_eq!(before["tables"], after["tables"]);
    let cells = call(
        &mut s,
        &json!({"cmd":"calc_cells","sheet":"Document tables","top":9,"left":1,"rows":3,"cols":2}),
    );
    assert!(!cells.to_string().contains("\"9\""), "{cells}");

    // One Calc undo takes a new table away again.
    call(&mut s, &json!({"cmd":"calc_undo"}));
    let ov = call(&mut s, &json!({"cmd":"calc_overview"}));
    assert!(!ov["tables"].to_string().contains("Rates"));
}

#[test]
fn advanced_editor_writes_and_reads_applied_steps() {
    if worker_exe().is_none() {
        eprintln!("data worker not built; skipping");
        return;
    }
    let mut s = session();
    let r = call(
        &mut s,
        &json!({"cmd":"data_paste","name":"Branch loans","text":"Branch\tLoans\nDhaka\t120\nSylhet\t80\nKhulna\t40\n"}),
    );
    let pipeline = r["pipelines"][0]["id"].as_str().unwrap().to_owned();
    let r = call(
        &mut s,
        &json!({"cmd":"data_paste","name":"More loans","text":"Branch\tLoans\nBarishal\t500\n"}),
    );
    assert_eq!(kind(&r), "data", "{r}");

    let text = "FILTER Loans > 50;\n\nADD COLUMN Twice =\n    Loans * 2;\n-- SORT BY Loans;\nAPPEND more_loans\n";
    let r = call(
        &mut s,
        &json!({"cmd":"data_set_steps_text","pipeline":pipeline,"text":text}),
    );
    assert_eq!(kind(&r), "data", "{r}");
    assert_eq!(r["pipelines"][0]["off"], json!([2]), "{r}");
    assert_eq!(
        r["pipelines"][0]["steps"][1]["op"], "calculated_column",
        "{r}"
    );
    let rows = call(&mut s, &json!({"cmd":"data_preview","pipeline":pipeline}));
    assert_eq!(rows["total"], 3, "{rows}");

    let back = call(
        &mut s,
        &json!({"cmd":"data_steps_text","pipeline":pipeline}),
    );
    assert_eq!(kind(&back), "steps_text", "{back}");
    assert_eq!(
        back["text"],
        "FILTER Loans > 50;\nADD COLUMN Twice = Loans * 2;\n-- SORT BY Loans;\nAPPEND more_loans;\n"
    );
    assert_eq!(back["views"], json!(["more_loans"]), "{back}");

    // A bad line says where it is, and nothing changes.
    for bad in [
        "FILTER Loans > 50;\nADD COLUMN x = read_csv('C:/secret.csv')",
        "FILTER Loans > 50;\nFILTER Loans IN (SELECT 1)",
        "SELECT Loans;\nJOIN LEFT nowhere ON Branch = Branch",
        "FILTER Loans > 50\nSORT BY Loans",
    ] {
        let r = call(
            &mut s,
            &json!({"cmd":"data_set_steps_text","pipeline":pipeline,"text":bad}),
        );
        assert_eq!(kind(&r), "error", "{r}");
        assert!(r["message"].as_str().unwrap().starts_with("Line 2:"), "{r}");
    }
    // Tidy lays the text out without saving it.
    let r = call(
        &mut s,
        &json!({"cmd":"data_tidy_steps_text","pipeline":pipeline,"text":"filter  Loans>50 ; limit 2"}),
    );
    assert_eq!(kind(&r), "steps_text", "{r}");
    assert_eq!(r["text"], "FILTER Loans > 50;\nLIMIT 2;\n");
    let r = call(
        &mut s,
        &json!({"cmd":"data_tidy_steps_text","pipeline":pipeline,"text":"LIMIT 2;\nFILTER x LIKE 'a'"}),
    );
    assert!(r["message"].as_str().unwrap().starts_with("Line 2:"), "{r}");
    // A view that does not exist as a source is refused by the file check.
    let r = call(
        &mut s,
        &json!({"cmd":"data_set_steps_text","pipeline":pipeline,"text":"APPEND SOURCE nothing_here"}),
    );
    assert_eq!(kind(&r), "error", "{r}");
    let again = call(
        &mut s,
        &json!({"cmd":"data_steps_text","pipeline":pipeline}),
    );
    assert_eq!(again["text"], back["text"]);

    // An empty text removes every step.
    let r = call(
        &mut s,
        &json!({"cmd":"data_set_steps_text","pipeline":pipeline,"text":"  \n"}),
    );
    assert_eq!(r["pipelines"][0]["steps"], json!([]), "{r}");
}

#[test]
fn data_panel_sql_reads_views_and_respects_the_trust_banner() {
    if worker_exe().is_none() {
        eprintln!("data worker not built; skipping");
        return;
    }
    let mut s = session();
    let r = call(
        &mut s,
        &json!({"cmd":"data_paste","name":"Branch loans","text":"Branch\tLoans\nDhaka\t120\nSylhet\t80\n"}),
    );
    assert_eq!(kind(&r), "data", "{r}");
    let tables = call(&mut s, &json!({"cmd":"data_sql_tables"}));
    assert_eq!(kind(&tables), "sql_tables", "{tables}");
    assert_eq!(tables["tables"][0]["name"], "branch_loans");
    assert_eq!(tables["tables"][0]["shown"], "Branch loans");
    assert_eq!(tables["timeout_secs"], 30);
    let funcs = call(&mut s, &json!({"cmd":"data_sql_functions"}));
    assert_eq!(kind(&funcs), "sql_functions", "{funcs}");
    let names = funcs["names"].as_array().expect("names");
    assert!(names.iter().any(|n| n == "sum"), "{funcs}");
    assert!(!names.iter().any(|n| n == "read_csv"), "{funcs}");

    let out = call(
        &mut s,
        &json!({"cmd":"data_sql_run","sql":"select Branch, Loans * 2 as twice from branch_loans order by Loans"}),
    );
    assert_eq!(kind(&out), "sql_result", "{out}");
    assert_eq!(out["columns"], json!(["Branch", "twice"]));
    assert_eq!(out["rows"][0], json!(["Sylhet", "160"]));
    assert_eq!(out["total"], 2);

    for bad in [
        "copy branch_loans to 'x.csv'",
        "select * from read_csv('x.csv')",
        "drop table branch_loans",
        "select * from nothing_here",
    ] {
        let r = call(&mut s, &json!({"cmd":"data_sql_run","sql":bad}));
        assert_eq!(kind(&r), "error", "{bad}: {r}");
    }

    // A linked file that is not approved yet can't be read through SQL.
    let dir = tempfile::tempdir().unwrap();
    let csv = dir.path().join("deposits.csv");
    std::fs::write(&csv, "Branch,Deposits\nDhaka,120\n").unwrap();
    s.host_mut().open.push_back(csv);
    call(&mut s, &json!({"cmd":"data_add_file","format":"csv"}));
    let file = dir.path().join("sql.dgd");
    s.host_mut().save.push_back(file.clone());
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    let mut t = session();
    t.host_mut().open.push_back(file);
    call(&mut t, &json!({"cmd":"open_document"}));
    let r = call(
        &mut t,
        &json!({"cmd":"data_sql_run","sql":"select * from deposits"}),
    );
    assert_eq!(kind(&r), "error", "{r}");
    assert!(
        r["message"].as_str().unwrap().contains("Trust Banner"),
        "{r}"
    );
    assert_no_path(&r, dir.path());
}

/// Needs no data engine: what is kept is what was asked, also when it can't
/// run.
#[test]
fn the_sql_history_is_saved_in_the_file_without_results() {
    let mut s = session();
    let run = |s: &mut _, sql: &str, keep: bool| {
        call(s, &json!({"cmd":"data_sql_run","sql":sql,"keep":keep}));
    };
    let history = |s: &mut _| {
        let r = call(s, &json!({"cmd":"data_sql_history"}));
        assert_eq!(kind(&r), "sql_history", "{r}");
        let entries = r["entries"].as_array().unwrap().clone();
        let listed = call(s, &json!({"cmd":"data_sql_tables"}));
        assert_eq!(listed["history_entries"], entries.len());
        entries
            .iter()
            .map(|e| e["sql"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    run(&mut s, "select 1 from nothing", true);
    run(&mut s, "describe nothing", false);
    run(&mut s, "select 2 from nothing", true);
    run(&mut s, "select 1 from nothing", true);
    let kept = ["select 1 from nothing", "select 2 from nothing"];
    assert_eq!(history(&mut s), kept);
    // A look at the data isn't a change to save.
    assert_eq!(call(&mut s, &json!({"cmd":"state"}))["dirty"], false);

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("history.dgd");
    s.host_mut().save.push_back(file.clone());
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    let open = || {
        let mut s = session();
        s.host_mut().open.push_back(file.clone());
        call(&mut s, &json!({"cmd":"open_document"}));
        s
    };
    let mut t = open();
    assert_eq!(history(&mut t), kept);

    let before = t.data_revision();
    let r = call(&mut t, &json!({"cmd":"data_sql_clear_history"}));
    assert_eq!(r["entries"], json!([]), "{r}");
    assert_ne!(t.data_revision(), before);
    assert_eq!(call(&mut t, &json!({"cmd":"state"}))["dirty"], true);
    t.host_mut().save.push_back(file.clone());
    assert_eq!(kind(&call(&mut t, &json!({"cmd":"save"}))), "saved");
    assert!(history(&mut open()).is_empty());
}

#[test]
fn the_editors_search_their_text_as_the_report_is_searched() {
    let mut s = session();
    let mut find = |text: &str, find: &str, words: bool| {
        call(
            &mut s,
            &json!({"cmd":"find_in_text","text":text,"find":find,"whole_words":words}),
        )
    };
    // Counted in UTF-16 units, as the editor counts.
    let r = find("select '😀', Amount, \"শাখা\", net_amount", "amount", false);
    assert_eq!(
        r["matches"],
        json!([{"start":13,"end":19}, {"start":33,"end":39}]),
        "{r}"
    );
    let r = find("Amount, net_amount", "amount", true);
    assert_eq!(r["matches"], json!([{"start":0,"end":6}]), "{r}");
    assert_eq!(kind(&find("x", "", false)), "error");
}

#[test]
fn sql_tables_are_changed_logged_undone_and_saved_in_the_file() {
    if worker_exe().is_none() {
        eprintln!("data worker not built; skipping");
        return;
    }
    let mut s = session();
    call(
        &mut s,
        &json!({"cmd":"data_paste","name":"Branch loans","text":"Branch\tLoans\nDhaka\t120\nSylhet\t80\nKhulna\t40\n"}),
    );
    let sql = |s: &mut _, text: &str| call(s, &json!({"cmd":"data_sql_run","sql":text}));
    let r = sql(
        &mut s,
        "create table Targets as select Branch, Loans * 2 as goal from branch_loans",
    );
    assert_eq!(kind(&r), "sql_changed", "{r}");
    assert_eq!(r["message"], "Made the SQL table Targets with 3 rows.");
    let src = r["data"]["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["kind"] == "snapshot")
        .unwrap()
        .clone();
    assert_eq!(src["display_name"], "Targets");
    assert_eq!(src["readable"], true);

    let r = sql(
        &mut s,
        "update targets set goal = goal + 1 where Branch = 'Dhaka'",
    );
    assert_eq!(r["message"], "Changed 1 row in targets.", "{r}");
    let r = sql(&mut s, "delete from targets where goal < 100");
    assert_eq!(r["message"], "Deleted 1 row from targets.", "{r}");
    let r = sql(&mut s, "insert into targets values ('Rajshahi', 70)");
    assert_eq!(r["message"], "Added 1 row to targets.", "{r}");
    // Pasted data stays read-only.
    let r = sql(&mut s, "delete from branch_loans");
    assert_eq!(kind(&r), "error");
    assert!(
        r["message"].as_str().unwrap().contains("isn't a SQL table"),
        "{r}"
    );

    let tables = call(&mut s, &json!({"cmd":"data_sql_tables"}));
    let t = tables["tables"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "targets")
        .unwrap();
    assert_eq!(t["owned"], true);
    assert_eq!(tables["can_undo"], true);
    assert_eq!(tables["log_entries"], 4);

    // Undo the insert.
    let r = call(&mut s, &json!({"cmd":"data_sql_undo"}));
    assert_eq!(r["message"], "Undone: Added 1 row to targets.", "{r}");
    let read = sql(&mut s, "select Branch, goal from targets order by Branch");
    assert_eq!(
        read["rows"],
        json!([["Dhaka", "241"], ["Sylhet", "160"]]),
        "{read}"
    );

    let log = call(&mut s, &json!({"cmd":"data_sql_log"}));
    assert_eq!(log["entries"][0]["statement"], "UNDO");
    assert_eq!(log["entries"].as_array().unwrap().len(), 5);
    assert_eq!(
        log["entries"][4]["statement"],
        "create table Targets as select Branch, Loans * 2 as goal from branch_loans"
    );
    assert_eq!(log["entries"][4]["before"], Value::Null);
    assert_eq!(log["entries"][4]["after"].as_str().unwrap().len(), 12);

    // Made again and undone by the file's own redo and undo, which are in
    // the log too. A later data step isn't taken along.
    let r = call(&mut s, &json!({"cmd":"redo"}));
    assert_eq!(r["undone"]["label"], "Added 1 row to targets", "{r}");
    let read = sql(&mut s, "select count(*) from targets");
    assert_eq!(read["rows"], json!([["3"]]), "{read}");
    let rename = json!({"cmd":"data_rename_source","source":src["id"],"name":"Goals"});
    assert_eq!(kind(&call(&mut s, &rename)), "data");
    let r = call(&mut s, &json!({"cmd":"data_sql_undo"}));
    assert!(
        r["message"].as_str().unwrap().contains("undo that first"),
        "{r}"
    );
    for _ in 0..2 {
        call(&mut s, &json!({"cmd":"undo"}));
    }
    let log = call(&mut s, &json!({"cmd":"data_sql_log"}));
    let said: Vec<&str> = log["entries"].as_array().unwrap()[..3]
        .iter()
        .map(|e| e["statement"].as_str().unwrap())
        .collect();
    assert_eq!(said, ["UNDO", "REDO", "UNDO"], "{log}");

    // Saved in the file: the table comes back without the pasted data.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("tables.dgd");
    s.host_mut().save.push_back(file.clone());
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    let mut t = session();
    t.host_mut().open.push_back(file.clone());
    call(&mut t, &json!({"cmd":"open_document"}));
    let read = sql(&mut t, "select Branch, goal from targets order by Branch");
    assert_eq!(
        read["rows"],
        json!([["Dhaka", "241"], ["Sylhet", "160"]]),
        "{read}"
    );
    assert_eq!(
        call(&mut t, &json!({"cmd":"data_sql_log"}))["entries"]
            .as_array()
            .unwrap()
            .len(),
        7
    );
    // Nothing to undo in a newly opened file.
    assert_eq!(
        kind(&call(&mut t, &json!({"cmd":"data_sql_undo"}))),
        "error"
    );

    // Rename, change a column, then drop; the file then holds no table.
    let r = sql(&mut t, "alter table targets rename to Goals_2026");
    assert_eq!(r["message"], "Renamed targets to Goals_2026.", "{r}");
    let r = sql(&mut t, "alter table goals_2026 add column note varchar");
    assert_eq!(kind(&r), "sql_changed", "{r}");
    let r = sql(&mut t, "drop table goals_2026");
    assert_eq!(r["message"], "Dropped the SQL table goals_2026.", "{r}");
    let r = call(&mut t, &json!({"cmd":"data_sql_undo"}));
    assert_eq!(kind(&r), "sql_changed", "{r}");
    let read = sql(&mut t, "select count(*) from goals_2026");
    assert_eq!(read["rows"], json!([["2"]]), "{read}");
    let r = sql(&mut t, "drop table goals_2026");
    assert_eq!(kind(&r), "sql_changed", "{r}");
    t.host_mut().save.push_back(file.clone());
    assert_eq!(kind(&call(&mut t, &json!({"cmd":"save"}))), "saved");
    let mut u = session();
    u.host_mut().open.push_back(file);
    call(&mut u, &json!({"cmd":"open_document"}));
    let r = call(&mut u, &json!({"cmd":"data_sql_clear_log"}));
    assert_eq!(r["entries"], json!([]), "{r}");
    let tables = call(&mut u, &json!({"cmd":"data_sql_tables"}));
    assert!(
        !tables["tables"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["owned"] == true),
        "{tables}"
    );
}

#[test]
fn saved_sql_views_run_live_and_other_files_ask_first() {
    if worker_exe().is_none() {
        eprintln!("data worker not built; skipping");
        return;
    }
    let mut s = session();
    call(
        &mut s,
        &json!({"cmd":"data_paste","name":"Branch loans","text":"Branch\tLoans\nDhaka\t120\nSylhet\t80\nKhulna\t40\n"}),
    );
    let sql = |s: &mut _, text: &str| call(s, &json!({"cmd":"data_sql_run","sql":text}));
    let r = sql(
        &mut s,
        "create view Big as select Branch, Loans from branch_loans where Loans > 50",
    );
    assert_eq!(r["message"], "Saved the SQL view Big.", "{r}");
    let src = r["data"]["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["kind"] == "sql_view")
        .unwrap()
        .clone();
    assert_eq!(
        (src["display_name"].clone(), src["readable"].clone()),
        (json!("Big"), json!(true))
    );
    let r = sql(&mut s, "create view busy as select count(*) as n from big");
    assert_eq!(kind(&r), "sql_changed", "{r}");
    assert_eq!(sql(&mut s, "select * from busy")["rows"], json!([["2"]]));

    // Live: a new row shows in the view at once.
    let r = sql(&mut s, "create table more as select * from branch_loans");
    assert_eq!(kind(&r), "sql_changed", "{r}");
    let r = sql(
        &mut s,
        "create or replace view big as select Branch, Loans from more where Loans > 50",
    );
    assert_eq!(r["message"], "Changed the SQL view big.", "{r}");
    sql(&mut s, "insert into more values ('Rajshahi', 90)");
    assert_eq!(sql(&mut s, "select * from busy")["rows"], json!([["3"]]));

    // A view others read can't go, nor can the table it reads.
    for text in ["drop view big", "drop table more"] {
        let r = sql(&mut s, text);
        assert!(
            r["message"]
                .as_str()
                .unwrap()
                .contains("read by the saved SQL view"),
            "{text}: {r}"
        );
    }
    let tables = call(&mut s, &json!({"cmd":"data_sql_tables"}));
    let big = tables["tables"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "big")
        .unwrap()
        .clone();
    assert_eq!(
        (big["view"].clone(), big["owned"].clone()),
        (json!(true), json!(false))
    );

    // Undo puts the old query back.
    let r = sql(&mut s, "create or replace view busy as select 0 as n");
    assert_eq!(kind(&r), "sql_changed", "{r}");
    call(&mut s, &json!({"cmd":"data_sql_undo"}));
    assert_eq!(sql(&mut s, "select * from busy")["rows"], json!([["3"]]));

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("views.dgd");
    s.host_mut().save.push_back(file.clone());
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");

    // Saved here: the views run at once.
    let mut t = session();
    t.host_mut().open.push_back(file.clone());
    let opened = call(&mut t, &json!({"cmd":"open_document"}));
    assert_eq!(opened["state"]["trust_pending"], json!([]), "{opened}");
    assert_eq!(sql(&mut t, "select * from busy")["rows"], json!([["3"]]));

    // Another account's key: every view waits, with its SQL shown.
    let mut u = session_with_key([9; 32]);
    u.host_mut().open.push_back(file);
    let opened = call(&mut u, &json!({"cmd":"open_document"}));
    let pending = opened["state"]["trust_pending"].as_array().unwrap().clone();
    assert_eq!(pending.len(), 2, "{opened}");
    assert!(pending.iter().all(|p| p["file_name"].is_null()));
    assert!(
        pending
            .iter()
            .any(|p| p["sql"] == "SELECT count(*) AS n FROM big"),
        "{opened}"
    );
    let r = sql(&mut u, "select * from busy");
    assert!(
        r["message"].as_str().unwrap().contains("not trusted"),
        "{r}"
    );
    let refresh = call(&mut u, &json!({"cmd":"refresh_all"}));
    assert_eq!(kind(&refresh), "error");
    let ok = call(&mut u, &json!({"cmd":"trust_approve_all"}));
    assert_eq!(ok["trust_pending"], json!([]), "{ok}");
    assert_eq!(sql(&mut u, "select * from busy")["rows"], json!([["3"]]));
}

/// Part 4b-7d: link two tables once, then read the other table's columns
/// without a Merge step; links go with their tables.
#[test]
fn relationships_link_tables_and_feed_views() {
    let mut s = session();
    let r = call(
        &mut s,
        &json!({"cmd":"data_paste","name":"Sales","text":"Cust\tAmount\nc1\t10\nc2\t20\nc1\t5\nc9\t1\n"}),
    );
    let sales = r["pipelines"][0]["id"].as_str().unwrap().to_owned();
    let r = call(
        &mut s,
        &json!({"cmd":"data_paste","name":"Customers","text":"Id\tRegion\nc1\tNorth\nc2\tSouth\nc2\tSouth\n"}),
    );
    let custs_source = r["sources"][1]["id"].as_str().unwrap().to_owned();
    let custs = r["pipelines"][1]["id"].as_str().unwrap().to_owned();
    assert_eq!(r["relationships"], json!([]), "{r}");

    // The check before linking: 3 of 4 sales match, and one key repeats.
    let c = call(
        &mut s,
        &json!({"cmd":"data_check_relationship","many":sales,"many_column":"Cust","one":custs,"one_column":"Id"}),
    );
    assert_eq!(kind(&c), "relationship_check", "{c}");
    assert_eq!(c["many_rows"], 4, "{c}");
    assert_eq!(c["matched_rows"], 3, "{c}");
    assert_eq!(c["one_keys"], 2, "{c}");
    assert_eq!(c["repeated_keys"], 1, "{c}");

    // Link them; the same columns cannot be linked twice, either way round.
    let link = json!({"cmd":"data_add_relationship","many":sales,"many_column":"Cust","one":custs,"one_column":"Id"});
    let r = call(&mut s, &link);
    assert_eq!(kind(&r), "data", "{r}");
    assert_eq!(r["relationships"][0]["id"], "link1", "{r}");
    assert_eq!(r["relationships"][0]["kind"], "one_to_many", "{r}");
    let again = call(&mut s, &link);
    assert_eq!(kind(&again), "error", "{again}");
    let back = call(
        &mut s,
        &json!({"cmd":"data_add_relationship","many":custs,"many_column":"id","one":sales,"one_column":"cust"}),
    );
    assert_eq!(kind(&back), "error", "{back}");
    let selfish = call(
        &mut s,
        &json!({"cmd":"data_add_relationship","many":sales,"many_column":"Cust","one":sales,"one_column":"Amount"}),
    );
    assert_eq!(kind(&selfish), "error", "{selfish}");

    // A view on Sales reads Region through the link: no row repeats.
    let r = call(
        &mut s,
        &json!({"cmd":"data_add_view","input":sales,"name":"By region","steps":[
            {"op":"related","relationship":"link1","columns":[{"column":"Region","as":"Region"}]},
            {"op":"group","by":["Region"],"aggregates":[{"name":"Total","function":"sum","column":"Amount"}]},
            {"op":"sort","by":[{"column":"Region"}]}
        ]}),
    );
    assert_eq!(kind(&r), "data", "{r}");
    let view = r["pipelines"][2]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        r["relationships"][0]["used_by"],
        json!(["By region"]),
        "{r}"
    );
    let p = call(
        &mut s,
        &json!({"cmd":"data_preview","pipeline":view,"offset":0,"limit":10}),
    );
    assert_eq!(p["columns"], json!(["Region", "Total"]), "{p}");
    assert_eq!(p["rows"][0], json!(["North", "15"]), "{p}");
    assert_eq!(p["rows"][1], json!(["South", "20"]), "{p}");

    // The Steps Editor shows the step as text.
    let t = call(&mut s, &json!({"cmd":"data_steps_text","pipeline":view}));
    assert!(
        t["text"]
            .as_str()
            .unwrap()
            .contains("RELATED link1 TAKE Region"),
        "{t}"
    );

    // While the view reads through it, the link and its table stay.
    let r = call(
        &mut s,
        &json!({"cmd":"data_remove_relationship","relationship":"link1"}),
    );
    assert_eq!(kind(&r), "error", "{r}");
    assert!(r["message"].as_str().unwrap().contains("By region"), "{r}");
    let r = call(
        &mut s,
        &json!({"cmd":"data_remove_source","source":custs_source}),
    );
    assert_eq!(kind(&r), "error", "{r}");

    // Without the view, removing Customers takes the link with it.
    call(&mut s, &json!({"cmd":"data_remove_source","source":view}));
    let r = call(
        &mut s,
        &json!({"cmd":"data_remove_source","source":custs_source}),
    );
    assert_eq!(kind(&r), "data", "{r}");
    assert_eq!(r["relationships"], json!([]), "{r}");
}

/// A typst-assets font file whose regular face belongs to `family`, with
/// its embedding permission (`fsType`) set.
fn test_font(family: &str, fs_type: u16) -> Vec<u8> {
    let mut data = typst_assets::fonts()
        .find(|d| docugrid_typeset::pcfonts::families_in(d) == [family.to_owned()] && d.len() > 4)
        .unwrap_or_else(|| panic!("no test font {family}"))
        .to_vec();
    let n = usize::from(u16::from_be_bytes([data[4], data[5]]));
    let rec = (0..n)
        .map(|i| 12 + 16 * i)
        .find(|r| &data[*r..*r + 4] == b"OS/2")
        .unwrap();
    let at = u32::from_be_bytes(data[rec + 8..rec + 12].try_into().unwrap()) as usize;
    data[at + 8..at + 10].copy_from_slice(&fs_type.to_be_bytes());
    data
}

/// Page view part 3: fonts installed on the PC are listed by name only,
/// one whose licence allows it is kept in the file, and one that may not go
/// in a PDF falls back to Noto with a warning.
#[test]
fn pc_fonts_are_listed_used_kept_or_refused() {
    let dir = tempfile::tempdir().unwrap();
    let fonts = dir.path().join("Fonts");
    std::fs::create_dir(&fonts).unwrap();
    std::fs::write(
        fonts.join("libertinus.otf"),
        test_font("Libertinus Serif", 0),
    )
    .unwrap();
    std::fs::write(fonts.join("mono.ttf"), test_font("DejaVu Sans Mono", 2)).unwrap();
    let mut s = session_with([7; 32], vec![fonts.clone()]);

    let list = call(&mut s, &json!({"cmd":"fonts"}));
    assert_eq!(kind(&list), "fonts", "{list}");
    assert_eq!(list["families"][0], "Noto Sans");
    assert_eq!(
        list["installed"],
        json!([
            {"family": "DejaVu Sans Mono", "embedding": "never", "bangla": false},
            {"family": "Libertinus Serif", "embedding": "free", "bangla": false},
        ])
    );
    assert_no_path(&list, dir.path());

    let bad = call(&mut s, &json!({"cmd":"set_document_font","font":"x\"; }"}));
    assert_eq!(kind(&bad), "error", "{bad}");
    let set = call(
        &mut s,
        &json!({"cmd":"set_document_font","font":"Libertinus Serif"}),
    );
    assert_eq!(kind(&set), "document", "{set}");
    assert_eq!(set["state"]["type_look"]["font"], "Libertinus Serif");
    assert_eq!(set["state"]["dirty"], true);
    let preview = call(&mut s, &json!({"cmd":"preview","max_pages":1}));
    assert_eq!(preview["warnings"], json!([]), "{preview}");

    // Saved with the font inside: a PC without it still uses it.
    let file = dir.path().join("Fonts kept.dgd");
    s.host_mut().save.push_back(file.clone());
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    let mut t = session();
    t.host_mut().open.push_back(file);
    let opened = call(&mut t, &json!({"cmd":"open_document"}));
    assert_eq!(opened["state"]["type_look"]["font"], "Libertinus Serif");
    let preview = call(&mut t, &json!({"cmd":"preview","max_pages":1}));
    assert_eq!(preview["warnings"], json!([]), "{preview}");

    // Not allowed in a PDF: Noto with a warning, and never kept in the file.
    call(
        &mut s,
        &json!({"cmd":"set_document_font","font":"DejaVu Sans Mono"}),
    );
    let preview = call(&mut s, &json!({"cmd":"preview","max_pages":1}));
    assert_eq!(
        preview["warnings"],
        json!(["font \"DejaVu Sans Mono\" does not allow putting it in a PDF; using Noto Sans"])
    );
    let file = dir.path().join("Restricted.dgd");
    s.host_mut().save.push_back(file.clone());
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save_as"}))), "saved");
    let mut t = session();
    t.host_mut().open.push_back(file);
    call(&mut t, &json!({"cmd":"open_document"}));
    let preview = call(&mut t, &json!({"cmd":"preview","max_pages":1}));
    assert_eq!(
        preview["warnings"],
        json!(["font \"DejaVu Sans Mono\" is not installed on this PC; using Noto Sans"])
    );
}

/// The test copies of one family's faces, by file name.
fn libertinus_faces() -> Vec<(String, Vec<u8>)> {
    typst_assets::fonts()
        .filter(|d| docugrid_typeset::pcfonts::families_in(d) == ["Libertinus Serif".to_owned()])
        .enumerate()
        .map(|(i, d)| (format!("libertinus-{i}.otf"), d.to_vec()))
        .collect()
}

/// The fonts kept inside a saved (unencrypted) file: each one's part name
/// and its face.
fn kept_in(file: &std::path::Path) -> Vec<(String, docugrid_typeset::pcfonts::Font)> {
    let bytes = std::fs::read(file).unwrap();
    let opened = dgd_vault::open(
        &bytes,
        dgd_vault::Expect::Document,
        dgd_vault::Credentials::None,
        &dgd_vault::VaultLimits::default(),
    )
    .unwrap();
    let names = opened.package.part_names();
    names
        .filter(|n| n.starts_with("fonts/"))
        .map(|n| {
            assert!(n.ends_with(".woff2"), "{n}");
            let mut faces = docugrid_typeset::pcfonts::kept_faces(opened.package.part(n).unwrap());
            assert_eq!(faces.len(), 1);
            (n.to_owned(), faces.remove(0))
        })
        .collect()
}

/// The styles of the fonts kept: weight, and whether italic.
fn styles_in(file: &std::path::Path) -> std::collections::BTreeSet<(u16, bool)> {
    let kept = kept_in(file);
    kept.iter().map(|(_, f)| os2_style(f.data())).collect()
}

/// A face's weight and whether it is italic, from its `OS/2` table
/// (`usWeightClass` at byte 4, `fsSelection` bit 0 at byte 62).
fn os2_style(data: &[u8]) -> (u16, bool) {
    let n = usize::from(u16::from_be_bytes([data[4], data[5]]));
    let rec = (0..n)
        .map(|i| 12 + 16 * i)
        .find(|r| &data[*r..*r + 4] == b"OS/2")
        .unwrap();
    let at = u32::from_be_bytes(data[rec + 8..rec + 12].try_into().unwrap()) as usize;
    let weight = u16::from_be_bytes([data[at + 4], data[at + 5]]);
    (weight, data[at + 63] & 1 == 1)
}

/// Page view part 3: only the styles a document uses are kept in the file,
/// and a style used later is added from the PC.
#[test]
fn only_the_font_styles_used_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    let fonts = dir.path().join("Fonts");
    std::fs::create_dir(&fonts).unwrap();
    let faces = libertinus_faces();
    assert!(faces.len() >= 4, "test needs a family with several styles");
    for (name, data) in &faces {
        std::fs::write(fonts.join(name), data).unwrap();
    }
    let mut s = session_with([7; 32], vec![fonts.clone()]);
    let sec = first_section(&mut s);
    let r = insert(
        &mut s,
        &sec,
        0,
        paragraph(
            "b000000000000000000000001",
            json!([
                {"type":"text","text":"Plain and "},
                {"type":"text","text":"bold","marks":{"bold":true}},
            ]),
        ),
    );
    assert_eq!(kind(&r), "edited", "{r}");
    call(
        &mut s,
        &json!({"cmd":"set_document_font","font":"Libertinus Serif"}),
    );
    let file = dir.path().join("Two styles.dgd");
    s.host_mut().save.push_back(file.clone());
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    assert!(styles_in(&file).iter().eq(&[(400, false), (700, false)]));

    // An italic word later: the PC's Italic face is added, Bold stays.
    let r = insert(
        &mut s,
        &sec,
        1,
        paragraph(
            "b000000000000000000000002",
            json!([
                {"type":"text","text":"bold","marks":{"bold":true}},
                {"type":"text","text":" and slanted","marks":{"italic":true}},
            ]),
        ),
    );
    assert_eq!(kind(&r), "edited", "{r}");
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    let all = [(400, false), (400, true), (700, false)];
    assert!(styles_in(&file).iter().eq(&all));

    // The bold is taken out: its face leaves the file.
    let r = call(
        &mut s,
        &json!({"cmd":"edit","label":"x","commands":[
            {"op":"remove_block","block":"b000000000000000000000001"},
            {"op":"remove_block","block":"b000000000000000000000002"},
        ]}),
    );
    assert_eq!(kind(&r), "edited", "{r}");
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    let kept = styles_in(&file);
    assert!(kept.contains(&(400, false)), "{kept:?}");
    assert!(!kept.contains(&(400, true)), "{kept:?}");
}

/// A paragraph put at the start of the report, and the report saved.
fn write_and_save(s: &mut Session<FakeHost>, id: &str, text: &str) {
    let sec = first_section(s);
    let words = paragraph(id, json!([{"type":"text","text":text}]));
    let r = insert(s, &sec, 0, words);
    assert_eq!(kind(&r), "edited", "{r}");
    assert_eq!(kind(&call(s, &json!({"cmd":"save"}))), "saved");
}

fn notes_of(s: &mut Session<FakeHost>) -> Vec<String> {
    let preview = call(s, &json!({"cmd":"preview","max_pages":1}));
    serde_json::from_value(preview["warnings"].clone()).unwrap()
}

/// Phase 17: a font is kept with the letters used only. On a PC without it a
/// new letter is in Noto Sans, with a note, and saving there takes nothing
/// away; back on a PC that has it, the letter is put in the copy.
#[test]
fn a_kept_font_has_the_letters_used_and_loses_none_elsewhere() {
    use docugrid_typeset::cutfont::{CutInfo, face_id};
    let dir = tempfile::tempdir().unwrap();
    let fonts = dir.path().join("Fonts");
    std::fs::create_dir(&fonts).unwrap();
    let font = test_font("Libertinus Serif", 0);
    std::fs::write(fonts.join("libertinus.otf"), &font).unwrap();
    let letters = |file: &std::path::Path| {
        let kept = kept_in(file);
        assert_eq!(kept.len(), 1, "one style, one copy");
        let cut = CutInfo::of(&kept[0].1).expect("a cut copy");
        (kept[0].0.clone(), cut)
    };

    let mut s = session_with([7; 32], vec![fonts.clone()]);
    call(
        &mut s,
        &json!({"cmd":"set_document_font","font":"Libertinus Serif"}),
    );
    let file = dir.path().join("Letters.dgd");
    s.host_mut().save.push_back(file.clone());
    write_and_save(&mut s, "b000000000000000000000001", "Café");
    let (part, first) = letters(&file);
    assert!(
        first.letters.contains(&'é') && first.lacks('ő'),
        "{first:?}"
    );
    let size = std::fs::metadata(&file).unwrap().len();
    assert!(size < font.len() as u64 / 2, "{size} of {}", font.len());
    // More of the same letters: the very same copy.
    write_and_save(&mut s, "b000000000000000000000002", "More café");
    assert_eq!(letters(&file).0, part);
    assert_eq!(notes_of(&mut s), Vec::<String>::new());

    // A PC without the font.
    let mut t = session();
    t.host_mut().open.push_back(file.clone());
    call(&mut t, &json!({"cmd":"open_document"}));
    assert_eq!(notes_of(&mut t), Vec::<String>::new());
    write_and_save(&mut t, "b000000000000000000000003", "Erdős");
    let notes = notes_of(&mut t);
    assert!(
        notes.len() == 1 && notes[0].contains("for: ő."),
        "{notes:?}"
    );
    assert_eq!(letters(&file).0, part, "kept as it came");

    // Back on a PC with it: no note, and the letter goes in.
    let mut s = session_with([7; 32], vec![fonts.clone()]);
    s.host_mut().open.push_back(file.clone());
    call(&mut s, &json!({"cmd":"open_document"}));
    assert_eq!(notes_of(&mut s), Vec::<String>::new());
    write_and_save(&mut s, "b000000000000000000000004", "Again");
    let (_, now) = letters(&file);
    assert!(now.letters.contains(&'ő') && now.letters.contains(&'é'));
    assert_eq!(now.source, first.source);

    // A PC with another version of the font: the copy is used and kept, and
    // the font there is used once the copy lacks a letter.
    let other = dir.path().join("Other");
    std::fs::create_dir(&other).unwrap();
    let newer = test_font("Libertinus Serif", 8); // differs in one byte
    std::fs::write(other.join("libertinus.otf"), &newer).unwrap();
    let mut s = session_with([7; 32], vec![other]);
    s.host_mut().open.push_back(file.clone());
    call(&mut s, &json!({"cmd":"open_document"}));
    write_and_save(&mut s, "b000000000000000000000005", "Same letters");
    assert_eq!(letters(&file).1.source, first.source);
    write_and_save(&mut s, "b000000000000000000000006", "Straße ő ß Ł");
    assert_eq!(notes_of(&mut s), Vec::<String>::new());
    let (_, now) = letters(&file);
    let newer = docugrid_typeset::pcfonts::kept_faces(&newer).remove(0);
    assert_eq!(Some(now.source), face_id(&newer));
    assert!("éőßŁ".chars().all(|c| now.letters.contains(&c)));
}

/// Phase 17: a file from before keeps whole fonts. It opens as it did; saving
/// cuts them where the font is installed, and only packs them where not.
#[test]
fn a_font_kept_whole_by_an_older_version() {
    use docugrid_typeset::cutfont::CutInfo;
    let dir = tempfile::tempdir().unwrap();
    let fonts = dir.path().join("Fonts");
    std::fs::create_dir(&fonts).unwrap();
    let font = test_font("Libertinus Serif", 0);
    std::fs::write(fonts.join("libertinus.otf"), &font).unwrap();
    let mut s = session_with([7; 32], vec![fonts.clone()]);
    call(
        &mut s,
        &json!({"cmd":"set_document_font","font":"Libertinus Serif"}),
    );
    let new = dir.path().join("New.dgd");
    s.host_mut().save.push_back(new.clone());
    write_and_save(&mut s, "b000000000000000000000001", "Café");

    // The same file as an older version wrote it.
    let bytes = std::fs::read(&new).unwrap();
    let limits = dgd_vault::VaultLimits::default();
    let none = dgd_vault::Credentials::None;
    let mut package = dgd_vault::open(&bytes, dgd_vault::Expect::Document, none, &limits)
        .unwrap()
        .package;
    let packed = kept_in(&new).remove(0).0;
    package.remove_part(&packed);
    let name = format!("fonts/{}.otf", blake3::hash(&font).to_hex());
    package.set_part(&name, font.clone()).unwrap();
    let old = dir.path().join("Old.dgd");
    dgd_vault::save(&old, &package, dgd_vault::Protection::None).unwrap();

    for (dirs, is_cut) in [(vec![], false), (vec![fonts], true)] {
        let file = dir.path().join(format!("Old {is_cut}.dgd"));
        std::fs::copy(&old, &file).unwrap();
        let mut s = session_with([7; 32], dirs);
        s.host_mut().open.push_back(file.clone());
        call(&mut s, &json!({"cmd":"open_document"}));
        assert_eq!(notes_of(&mut s), Vec::<String>::new());
        write_and_save(&mut s, "b000000000000000000000002", "Erdős");
        assert_eq!(notes_of(&mut s), Vec::<String>::new());
        let kept = kept_in(&file);
        assert_eq!(kept.len(), 1);
        assert_eq!(CutInfo::of(&kept[0].1).is_some(), is_cut);
    }
}

/// What `fonts` says of the one font that the report uses, and whether all
/// of it in the file is whole.
fn font_in_file(s: &mut Session<FakeHost>) -> (bool, String) {
    let r = call(s, &json!({"cmd":"fonts"}));
    assert_eq!(r["in_file"].as_array().unwrap().len(), 1, "{r}");
    let font = &r["in_file"][0];
    assert_eq!(font["family"], "Libertinus Serif");
    let note = font["note"].as_str().unwrap();
    (font["whole"].as_bool().unwrap(), note.to_owned())
}

fn open_with(file: &std::path::Path, dirs: Vec<std::path::PathBuf>) -> Session<FakeHost> {
    let mut s = session_with([7; 32], dirs);
    s.host_mut().open.push_back(file.to_owned());
    let r = call(&mut s, &json!({"cmd":"open_document"}));
    assert_eq!(kind(&r), "document", "{r}");
    s
}

/// Whether each copy in the file is a cut one.
fn cut_in(file: &std::path::Path) -> Vec<bool> {
    let kept = kept_in(file);
    let cut = |f| docugrid_typeset::cutfont::CutInfo::of(f).is_some();
    kept.iter().map(|(_, f)| cut(f)).collect()
}

/// Phase 17: whole fonts are kept where the report says so, in the usual
/// styles too, and one PC's choice holds on the next.
#[test]
fn whole_fonts_are_kept_for_others_to_write_with() {
    let dir = tempfile::tempdir().unwrap();
    let fonts = dir.path().join("Fonts");
    std::fs::create_dir(&fonts).unwrap();
    for (name, data) in &libertinus_faces() {
        std::fs::write(fonts.join(name), data).unwrap();
    }
    let mut s = session_with([7; 32], vec![fonts.clone()]);
    let whole = |on: bool| json!({"cmd":"set_whole_fonts","on":on});
    let r = call(&mut s, &whole(true));
    assert!(
        r["notes"][0]
            .as_str()
            .unwrap()
            .contains("come with DocuGrid"),
        "{r}"
    );
    let r = call(&mut s, &json!({"cmd":"undo"}));
    assert_eq!(r["undone"]["label"], "Keep whole fonts", "{r}");
    assert_eq!(call(&mut s, &json!({"cmd":"fonts"}))["keep_whole"], false);

    call(
        &mut s,
        &json!({"cmd":"set_document_font","font":"Libertinus Serif"}),
    );
    let file = dir.path().join("Whole.dgd");
    s.host_mut().save.push_back(file.clone());
    write_and_save(&mut s, "b000000000000000000000001", "Café");
    assert!(cut_in(&file).iter().all(|cut| *cut));
    let small = std::fs::metadata(&file).unwrap().len();
    assert!(!font_in_file(&mut s).0);

    // Said before it is done, and done at the save.
    let (would, _) = s.dry_run(serde_json::from_value(whole(true)).unwrap());
    let would = serde_json::to_value(would).unwrap();
    assert_eq!(
        would["would"],
        json!([
            "Keep this PC's fonts whole in the file, which makes it larger.",
            "Libertinus Serif: it is kept whole from the next save on."
        ])
    );
    let r = call(&mut s, &whole(true));
    assert_eq!(kind(&r), "document", "{r}");
    assert_eq!(r["state"]["dirty"], true);
    assert!(!font_in_file(&mut s).0, "not before the save");
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    let usual = [(400, false), (400, true), (700, false), (700, true)];
    let has = styles_in(&file);
    assert!(usual.iter().all(|style| has.contains(style)), "{has:?}");
    assert!(cut_in(&file).iter().all(|cut| !cut));
    assert_eq!(font_in_file(&mut s), (true, "it is kept whole.".to_owned()));
    let parts = kept_in(&file).into_iter().map(|k| k.0).collect::<Vec<_>>();
    write_and_save(&mut s, "b000000000000000000000002", "More");
    let again = kept_in(&file).into_iter().map(|k| k.0).collect::<Vec<_>>();
    assert_eq!(parts, again, "the same copies");

    // A PC without the font: any letter of it, and all styles stay.
    let mut t = open_with(&file, vec![]);
    assert_eq!(font_in_file(&mut t), (true, "it is kept whole.".to_owned()));
    write_and_save(&mut t, "b000000000000000000000003", "Erdős");
    assert_eq!(notes_of(&mut t), Vec::<String>::new());
    assert_eq!(styles_in(&file), has);
    // Switched off there, a whole copy can't be cut, and that is said.
    let r = call(&mut t, &whole(false));
    let note = r["notes"][0].as_str().unwrap();
    assert!(
        note.contains("once the report is saved on a PC that has"),
        "{note}"
    );
    assert_eq!(kind(&call(&mut t, &json!({"cmd":"save"}))), "saved");
    assert!(cut_in(&file).iter().all(|cut| !cut));

    // Back where it is installed, the next save shrinks the file.
    let mut s = open_with(&file, vec![fonts]);
    let note = font_in_file(&mut s).1;
    assert!(note.ends_with("from the next save on."), "{note}");
    write_and_save(&mut s, "b000000000000000000000004", "Again");
    assert!(cut_in(&file).iter().all(|cut| *cut));
    let size = std::fs::metadata(&file).unwrap().len();
    assert!(size < small * 3 / 2, "{size}, was {small}");
}

/// Phase 17: a copy that is cut already is never called whole. It becomes so
/// on a PC that has the font, be it another version of it.
#[test]
fn a_cut_copy_is_not_called_whole() {
    let dir = tempfile::tempdir().unwrap();
    let (fonts, other) = (dir.path().join("Fonts"), dir.path().join("Other"));
    for (place, fs_type) in [(&fonts, 0), (&other, 8)] {
        std::fs::create_dir(place).unwrap();
        let font = test_font("Libertinus Serif", fs_type);
        std::fs::write(place.join("libertinus.otf"), font).unwrap();
    }
    let mut s = session_with([7; 32], vec![fonts]);
    call(
        &mut s,
        &json!({"cmd":"set_document_font","font":"Libertinus Serif"}),
    );
    let file = dir.path().join("Cut.dgd");
    s.host_mut().save.push_back(file.clone());
    write_and_save(&mut s, "b000000000000000000000001", "Café");
    let part = kept_in(&file).remove(0).0;

    let mut t = open_with(&file, vec![]);
    let r = call(&mut t, &json!({"cmd":"set_whole_fonts","on":true}));
    let note = r["notes"][0].as_str().unwrap();
    assert!(note.contains("only some of its letters"), "{note}");
    assert_eq!(kind(&call(&mut t, &json!({"cmd":"save"}))), "saved");
    assert_eq!(kept_in(&file).remove(0).0, part, "kept as it came");
    let (whole, note) = font_in_file(&mut t);
    assert!(
        !whole && note.contains("this PC doesn't have the font"),
        "{note}"
    );

    let mut s = open_with(&file, vec![other]);
    write_and_save(&mut s, "b000000000000000000000002", "Same letters");
    assert_eq!(cut_in(&file), [false]);
    assert_eq!(font_in_file(&mut s), (true, "it is kept whole.".to_owned()));
    assert_eq!(notes_of(&mut s), Vec::<String>::new());
}

/// Phase 17: an older version in the file has its own copy, with fewer
/// letters. A PC without the font uses the one that has the most.
#[test]
fn the_fullest_copy_is_used_beside_an_older_version() {
    let dir = tempfile::tempdir().unwrap();
    let fonts = dir.path().join("Fonts");
    std::fs::create_dir(&fonts).unwrap();
    let font = test_font("Libertinus Serif", 0);
    std::fs::write(fonts.join("libertinus.otf"), font).unwrap();
    let mut s = session_with([7; 32], vec![fonts]);
    call(
        &mut s,
        &json!({"cmd":"set_document_font","font":"Libertinus Serif"}),
    );
    let file = dir.path().join("Versions.dgd");
    s.host_mut().save.push_back(file.clone());
    write_and_save(&mut s, "b000000000000000000000001", "Café");
    // Each word has a letter that the copies before it lack.
    for (i, word) in ["Erdős", "Łódź", "Škoda"].into_iter().enumerate() {
        let r = call(&mut s, &json!({"cmd":"keep_version","name":word}));
        assert_ne!(kind(&r), "error", "{r}");
        write_and_save(&mut s, &format!("b00000000000000000000001{i}"), word);
        assert_eq!(kept_in(&file).len(), i + 2, "a copy for each version");
        let mut t = open_with(&file, vec![]);
        assert_eq!(notes_of(&mut t), Vec::<String>::new());
    }
}

/// Part 6-1: the shield reports where layout runs.
#[test]
fn security_reports_the_render_worker() {
    let mut s = session();
    let r = call(&mut s, &json!({"cmd":"security"}));
    assert_eq!(kind(&r), "security");
    let isolation = r["render_worker_isolation"].as_str().unwrap();
    if render_worker_exe().is_some() {
        let want = if cfg!(windows) {
            "app_container"
        } else {
            "none"
        };
        assert_eq!(isolation, want, "{r}");
    } else {
        assert_eq!(isolation, "in_app");
    }
    assert!(r["render_worker_relaxed"].is_array());
    assert!(r["data_worker_relaxed"].is_array());
}

/// Part 6-5c: headings out of order are named in plain words before the
/// export is tried, instead of Typst's PDF/UA-1 message.
#[test]
fn headings_out_of_order_are_explained_before_export() {
    let mut s = session();
    let sec = first_section(&mut s);
    let heading = |id: &str, level: u8, text: &str| json!({"id": id, "content": {"type": "heading", "level": level, "inlines": [{"type": "text", "text": text}]}});
    insert(
        &mut s,
        &sec,
        0,
        heading("b000000000000000000000011", 2, "Deposits"),
    );
    let state = call(&mut s, &json!({"cmd":"state"}));
    let broken = state["broken"].to_string();
    assert!(
        broken.contains("The first heading, \\\"Deposits\\\", is Heading 2. Make it Heading 1"),
        "{broken}"
    );
    let blocked = call(&mut s, &json!({"cmd":"export_pdf","preset":"digital"}));
    assert_eq!(kind(&blocked), "export_blocked", "{blocked}");
    assert!(
        blocked["problems"][0]
            .as_str()
            .unwrap()
            .contains("Make it Heading 1"),
        "{blocked}"
    );

    // Heading 1, then a Heading 3: the skip is named, with the level to use.
    insert(
        &mut s,
        &sec,
        0,
        heading("b000000000000000000000012", 1, "Review"),
    );
    let r = call(
        &mut s,
        &json!({"cmd":"edit","label":"Level","commands":[
            {"op":"replace_block","block": heading("b000000000000000000000011", 3, "Deposits")}
        ]}),
    );
    assert_ne!(kind(&r), "error", "{r}");
    let broken = call(&mut s, &json!({"cmd":"state"}))["broken"].to_string();
    assert!(
        broken.contains("is Heading 3 straight after a Heading 1. Make it Heading 2"),
        "{broken}"
    );
    assert!(!broken.contains("first heading"), "{broken}");
}

/// Phase 10 part 1: the Calc cell behind a table cell on the pages.
#[test]
fn live_cell_finds_the_calc_cell_of_a_table_cell() {
    let mut s = session();
    call(&mut s, &json!({"cmd":"calc_add_sheet","name":"Data"}));
    for (r, a, b) in [
        (1, "Quarter", "Profit"),
        (2, "Q1", "10"),
        (3, "Q2", "=B2*2"),
    ] {
        call(
            &mut s,
            &json!({"cmd":"calc_set_cell","sheet":"Data","row":r,"col":1,"input":a}),
        );
        call(
            &mut s,
            &json!({"cmd":"calc_set_cell","sheet":"Data","row":r,"col":2,"input":b}),
        );
    }
    call(
        &mut s,
        &json!({"cmd":"calc_create_table","sheet":"Data","name":"Sales",
                "range":{"top":1,"left":1,"bottom":3,"right":2},"header":true}),
    );
    let sec = first_section(&mut s);
    let id = "b000000000000000000000031";
    insert(
        &mut s,
        &sec,
        0,
        json!({"id":id,"content":{"type":"table","table":"Sales"}}),
    );
    let cell = |s: &mut Session<FakeHost>, row: usize, col: usize| {
        call(
            s,
            &json!({"cmd":"live_cell","block":id,"row":row,"col":col}),
        )
    };
    let head = cell(&mut s, 0, 1);
    assert_eq!(kind(&head), "live_cell", "{head}");
    assert_eq!(head["sheet"], "Data");
    assert_eq!(
        (head["row"].as_i64(), head["col"].as_i64()),
        (Some(1), Some(2))
    );
    assert_eq!(head["input"], "Profit");
    assert_eq!(head["header"], true);
    assert_eq!(
        (head["rows"].as_u64(), head["columns"].as_u64()),
        (Some(2), Some(2))
    );
    let plain = cell(&mut s, 1, 0);
    assert_eq!(
        (plain["row"].as_i64(), plain["input"].as_str()),
        (Some(2), Some("Q1"))
    );
    assert_eq!(plain["header"], false);
    let formula = cell(&mut s, 2, 1);
    assert_eq!(formula["input"], "=B2*2", "a formula is edited as written");
    assert_eq!(kind(&cell(&mut s, 3, 0)), "error", "past the last row");
    assert_eq!(kind(&cell(&mut s, 1, 2)), "error", "past the last column");
    let para = "b000000000000000000000032";
    insert(
        &mut s,
        &sec,
        1,
        paragraph(para, json!([{"type":"text","text":"x"}])),
    );
    let r = call(
        &mut s,
        &json!({"cmd":"live_cell","block":para,"row":0,"col":0}),
    );
    assert_eq!(kind(&r), "error", "not a table");
}

/// Phase 10 part 2: rows and columns added and deleted from the pages, each
/// one Calc undo step.
#[test]
fn calc_table_edit_adds_and_deletes_rows_and_columns() {
    let mut s = session();
    call(&mut s, &json!({"cmd":"calc_add_sheet","name":"Data"}));
    for (r, a, b) in [(1, "Quarter", "Profit"), (2, "Q1", "10"), (3, "Q2", "20")] {
        call(
            &mut s,
            &json!({"cmd":"calc_set_cell","sheet":"Data","row":r,"col":1,"input":a}),
        );
        call(
            &mut s,
            &json!({"cmd":"calc_set_cell","sheet":"Data","row":r,"col":2,"input":b}),
        );
    }
    call(
        &mut s,
        &json!({"cmd":"calc_create_table","sheet":"Data","name":"Sales",
                "range":{"top":1,"left":1,"bottom":3,"right":2},"header":true}),
    );
    let sec = first_section(&mut s);
    let id = "b000000000000000000000041";
    insert(
        &mut s,
        &sec,
        0,
        json!({"id":id,"content":{"type":"table","table":"Sales"}}),
    );
    let edit = |s: &mut Session<FakeHost>, edit: &str, row: i32, col: usize| {
        call(
            s,
            &json!({"cmd":"calc_table_edit","table":"Sales","edit":edit,"row":row,"col":col}),
        )
    };
    let size = |s: &mut Session<FakeHost>| {
        let r = call(s, &json!({"cmd":"live_cell","block":id,"row":0,"col":0}));
        (r["rows"].as_u64(), r["columns"].as_u64())
    };
    // Below the last row (Tab in the last cell), then above the first.
    let r = edit(&mut s, "row_below", 2, 1);
    assert_eq!(kind(&r), "calc_changed", "{r}");
    assert_eq!(size(&mut s), (Some(3), Some(2)));
    edit(&mut s, "row_above", 1, 0);
    let first = call(
        &mut s,
        &json!({"cmd":"live_cell","block":id,"row":2,"col":0}),
    );
    assert_eq!(first["input"], "Q1", "Q1 moved down a row");
    edit(&mut s, "column_right", 1, 0);
    assert_eq!(size(&mut s), (Some(4), Some(3)));
    let name = call(
        &mut s,
        &json!({"cmd":"live_cell","block":id,"row":0,"col":1}),
    );
    assert_eq!(name["input"], "Column3", "the new column's name");
    edit(&mut s, "delete_column", 0, 1);
    edit(&mut s, "delete_row", 1, 0);
    assert_eq!(size(&mut s), (Some(3), Some(2)));
    // Each edit is one Calc step: undo walks them back.
    call(&mut s, &json!({"cmd":"calc_undo"}));
    assert_eq!(size(&mut s), (Some(4), Some(2)));
    call(&mut s, &json!({"cmd":"calc_undo"}));
    assert_eq!(size(&mut s), (Some(4), Some(3)));
    let r = edit(&mut s, "delete_row", 9, 0);
    assert_eq!(kind(&r), "error", "{r}");
    edit(&mut s, "delete_column", 0, 2);
    let r = edit(&mut s, "delete_column", 0, 1);
    assert_eq!(kind(&r), "calc_changed", "{r}");
    let r = edit(&mut s, "delete_column", 0, 0);
    assert_eq!(kind(&r), "error", "the last column stays: {r}");
}

#[test]
fn set_running_changes_a_master_pages_header_and_footer() {
    // Phase 10 part 3: a header or footer edited on the pages.
    let mut s = session();
    let set = call(
        &mut s,
        &json!({"cmd":"set_running","master_page":"report-body","part":"header","running":{
            "start":[{"type":"text","text":"Board memo "},{"type":"document_title"}],
            "center":[],
            "end":[{"type":"text","text":"Page "},{"type":"page_number"},{"type":"text","text":" of "},{"type":"page_count"}]
        }}),
    );
    assert_eq!(kind(&set), "document", "{set}");
    assert_eq!(set["state"]["dirty"], true);
    let look = &set["state"]["page_looks"]["report-body"];
    assert_eq!(look["header"]["start"][0]["text"], "Board memo ");
    assert_eq!(look["header"]["end"][1]["type"], "page_number");
    // The footer is left as it was.
    assert_eq!(look["footer"]["center"][0]["type"], "page_number");

    let footer = call(
        &mut s,
        &json!({"cmd":"set_running","master_page":"report-body","part":"footer","running":{}}),
    );
    assert_eq!(kind(&footer), "document", "{footer}");
    assert_eq!(
        footer["state"]["page_looks"]["report-body"]["footer"],
        json!({"start": [], "center": [], "end": []})
    );

    let missing = call(
        &mut s,
        &json!({"cmd":"set_running","master_page":"nope","part":"header","running":{}}),
    );
    assert_eq!(kind(&missing), "error", "{missing}");
    let bad = call(
        &mut s,
        &json!({"cmd":"set_running","master_page":"report-body","part":"header","running":{
            "start":[{"type":"text","text":"a\u{7}b"}]}}),
    );
    assert_eq!(kind(&bad), "error", "{bad}");
}

#[test]
fn first_and_even_pages_take_headers_of_their_own() {
    // Phase WP session 2.
    let mut s = session();
    let set = |s: &mut _, pages: &str, part: Value| {
        call(
            s,
            &json!({"cmd":"set_running","master_page":"report-body","part":"header",
                "pages":pages,"running":{"start":[part]}}),
        )
    };
    let word = |t: &str| json!({"type":"text","text":t});
    // Only once page setup gives those pages their own.
    let early = set(&mut s, "even", word("Even"));
    assert_eq!(kind(&early), "error", "{early}");
    let setup = call(
        &mut s,
        &json!({"cmd":"set_page_setup","master_page":"report-body","setup":{
            "different_first":true,"different_even":true,"mirror_margins":true}}),
    );
    let look = &setup["state"]["page_looks"]["report-body"];
    assert_eq!(look["mirror_margins"], true);
    assert_eq!(look["setup"]["different_even"], true);
    assert_eq!(look["first_page"]["header"]["start"], json!([]));
    // Even pages start as the mirror image of the others.
    assert_eq!(look["even_pages"]["header"]["start"], look["header"]["end"]);
    assert_eq!(look["even_pages"]["header"]["end"], look["header"]["start"]);

    let even = set(&mut s, "even", word("Even"));
    let look = &even["state"]["page_looks"]["report-body"];
    assert_eq!(look["even_pages"]["header"]["start"][0]["text"], "Even");
    assert_eq!(look["header"]["start"][0]["type"], "document_title");
    let dated = set(&mut s, "other", json!({"type":"date","style":"iso"}));
    assert_eq!(kind(&dated), "document", "{dated}");

    // A logo must be in the report.
    let asset = format!("{}.png", "a".repeat(64));
    let unknown = set(&mut s, "first", json!({"type":"picture","asset":asset}));
    assert_eq!(kind(&unknown), "error", "{unknown}");
    let svg = "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAxMCA1Ij48cmVjdCB3aWR0aD0iMTAiIGhlaWdodD0iNSIvPjwvc3ZnPg==";
    let added = call(&mut s, &json!({"cmd":"add_image","data_base64":svg}));
    let logo = json!({"type":"picture","asset":added["asset"],"height_mm":12});
    let first = set(&mut s, "first", logo.clone());
    let look = &first["state"]["page_looks"]["report-body"];
    assert_eq!(look["first_page"]["header"]["start"][0], logo);

    // Turned off, they are gone; undo brings them back.
    let off = call(
        &mut s,
        &json!({"cmd":"set_page_setup","master_page":"report-body","setup":{"different_first":false}}),
    );
    let look = &off["state"]["page_looks"]["report-body"];
    assert_eq!(look["first_page"], Value::Null);
    let back = call(&mut s, &json!({"cmd":"undo"}));
    let look = &back["state"]["page_looks"]["report-body"];
    assert_eq!(look["first_page"]["header"]["start"][0], logo);

    // The file keeps the logo, though no block shows it.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("logo.dgd");
    s.host_mut().save.push_back(file.clone());
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    let mut t = session();
    t.host_mut().open.push_back(file);
    let opened = call(&mut t, &json!({"cmd":"open_document"}));
    assert_eq!(
        opened["state"]["page_looks"]["report-body"]["first_page"]["header"]["start"][0],
        logo
    );
    let kept = call(&mut t, &json!({"cmd":"asset","name":logo["asset"]}));
    assert_eq!(kind(&kept), "image", "{kept}");
}

#[test]
fn page_setup_changes_a_master_page_or_makes_a_new_one() {
    // Phase WP: Layout > Page setup.
    let mut s = session();
    let doc = call(&mut s, &json!({"cmd":"document"}));
    let section = doc["document"]["sections"][0]["id"].clone();
    let old_page = doc["document"]["sections"][0]["master_page"].clone();

    let set = call(
        &mut s,
        &json!({"cmd":"set_page_setup","master_page":"report-body","setup":{
            "orientation":"landscape","binding":{"width_mm":10.0,"side":"top"},
            "numbering":"bangla","generated":["table_of_contents"]}}),
    );
    assert_eq!(kind(&set), "document", "{set}");
    assert_eq!(set["state"]["dirty"], true);
    let look = &set["state"]["page_looks"]["report-body"];
    assert_eq!(
        (&look["width_mm"], &look["height_mm"]),
        (&json!(297.0), &json!(210.0))
    );
    assert_eq!(look["margins"]["top"], 35.0, "with the binding margin");
    assert_eq!(look["setup"]["margins"]["top"], 25.0, "without it");
    assert_eq!(look["setup"]["generated"], json!(["table_of_contents"]));
    // What was not given stays: paper, name, header.
    assert_eq!(look["setup"]["paper"], "a4");
    assert_eq!(look["label"], "Report Body");
    assert_eq!(look["header"]["start"][0]["type"], "document_title");

    // A new page made from it, for one section: one undo step.
    let made = call(
        &mut s,
        &json!({"cmd":"set_page_setup","master_page":"report-body","new_name":"Annex A3","section":section,
            "setup":{"paper":{"custom":{"width_mm":200.0,"height_mm":300.0}}}}),
    );
    assert_eq!(kind(&made), "document", "{made}");
    assert_eq!(made["document"]["sections"][0]["master_page"], "annex-a3");
    let annex = &made["state"]["page_looks"]["annex-a3"];
    assert_eq!(
        (&annex["label"], &annex["width_mm"]),
        (&json!("Annex A3"), &json!(300.0))
    );
    assert_eq!(
        made["state"]["page_looks"]["report-body"]["width_mm"],
        297.0
    );
    assert_eq!(made["state"]["broken"], json!([]));

    let undone = call(&mut s, &json!({"cmd":"undo"}));
    assert_eq!(undone["document"]["sections"][0]["master_page"], old_page);
    assert!(undone["state"]["page_looks"]["annex-a3"].is_null());
    assert_eq!(undone["state"]["redo_label"], "Page setup");
    let again = call(&mut s, &json!({"cmd":"redo"}));
    assert_eq!(again["document"]["sections"][0]["master_page"], "annex-a3");
    assert_eq!(again["state"]["page_looks"]["annex-a3"]["width_mm"], 300.0);

    for refused in [
        json!({"cmd":"set_page_setup","master_page":"nope"}),
        json!({"cmd":"set_page_setup","master_page":"cover","new_name":"annex a3"}),
        json!({"cmd":"set_page_setup","master_page":"cover","new_name":" "}),
        json!({"cmd":"set_page_setup","master_page":"cover","setup":{"margins":{"top":2.0,"bottom":20.0,"left":20.0,"right":20.0}}}),
        json!({"cmd":"set_page_setup","master_page":"cover","new_name":"X","section":"no-such-section"}),
    ] {
        let r = call(&mut s, &refused);
        assert_eq!(kind(&r), "error", "{refused}: {r}");
    }
    let state = call(&mut s, &json!({"cmd":"document"}));
    assert_eq!(
        state["state"]["master_pages"].as_array().unwrap().len(),
        5,
        "nothing half done"
    );
}

#[test]
fn theme_changes_undo_in_order_with_the_text() {
    let mut s = session();
    let title = |s: &mut Session<FakeHost>, t: &str| {
        call(
            s,
            &json!({"cmd":"edit","label":"Rename","coalesce":"title","commands":[{"op":"set_title","title":t}]}),
        )
    };
    let landscape = json!({"cmd":"set_page_setup","master_page":"report-body","setup":{"orientation":"landscape"}});
    let seen = |r: &Value| {
        (
            r["document"]["title"].as_str().unwrap().to_owned(),
            r["state"]["page_looks"]["report-body"]["width_mm"]
                .as_f64()
                .unwrap()
                > 250.0,
        )
    };
    title(&mut s, "One");
    call(&mut s, &landscape);
    // Not merged into the typing before the page change.
    let two = title(&mut s, "Two");
    assert_eq!(two["undo_label"], "Rename", "{two}");

    let undo = |s: &mut Session<FakeHost>| call(s, &json!({"cmd":"undo"}));
    let redo = |s: &mut Session<FakeHost>| call(s, &json!({"cmd":"redo"}));
    let r = undo(&mut s);
    assert_eq!(seen(&r), ("One".into(), true));
    assert_eq!(r["state"]["undo_label"], "Page setup");
    assert_eq!(seen(&undo(&mut s)), ("One".into(), false));
    let r = undo(&mut s);
    assert!(!seen(&r).1);
    assert_eq!(r["state"]["can_undo"], false);
    assert_eq!(seen(&redo(&mut s)), ("One".into(), false));
    assert_eq!(seen(&redo(&mut s)), ("One".into(), true));
    assert_eq!(seen(&redo(&mut s)), ("Two".into(), true));

    // New typing after an undone page change: it can't be redone.
    undo(&mut s);
    undo(&mut s);
    title(&mut s, "Three");
    let r = redo(&mut s);
    assert_eq!(seen(&r), ("Three".into(), false));
    assert_eq!(r["state"]["can_redo"], false);
}

#[test]
fn font_changes_are_undone_in_the_file_and_in_one_document() {
    let mut s = session();
    let font = |r: &Value| r["state"]["type_look"]["font"].clone();
    let set = |s: &mut Session<FakeHost>, font: &str, scope: &str| {
        let r = call(
            s,
            &json!({"cmd":"set_document_font","font":font,"scope":scope}),
        );
        assert_eq!(r["state"]["undo_label"], "Document font", "{r}");
    };
    set(&mut s, "Noto Sans Bengali", "file");
    set(&mut s, "Noto Naskh Arabic", "document");
    set(&mut s, "Noto Sans Math", "file");
    // The document's own font goes over the file's.
    let mut seen = Vec::new();
    for cmd in ["undo", "undo", "undo", "redo", "redo", "redo"] {
        let r = call(&mut s, &json!({"cmd":cmd}));
        let own = r["state"]["own_look"]["type"]["font"].clone();
        seen.push((font(&r), own));
    }
    let (none, lora, inter) = (
        json!(null),
        json!("Noto Sans Bengali"),
        json!("Noto Naskh Arabic"),
    );
    let steps = [
        (inter.clone(), inter.clone()),
        (lora.clone(), none.clone()),
        (none.clone(), none.clone()),
        (lora, none),
        (inter.clone(), inter.clone()),
        (inter.clone(), inter),
    ];
    assert_eq!(seen, steps);
}

#[test]
fn a_pasted_table_and_its_block_are_one_undo_step() {
    // Phase 11: a table pasted into the report becomes a Calc table.
    let mut s = session();
    let doc = call(&mut s, &json!({"cmd":"document"}));
    let section = doc["document"]["sections"][0]["id"].clone();
    let paste = |s: &mut Session<FakeHost>, name: &str, target: &Value, cells: Value| {
        call(
            s,
            &json!({"cmd":"edit","label":"Paste","commands":[
                {"op":"insert_block","section":target,"index":0,"block":
                    {"id":format!("b{name}"),"content":{"type":"table","table":name}}}],
                "tables":[{"name":name,"header":true,"cells":cells}]}),
        )
    };
    let cells = json!([
        [{"text":"Item","look":{"bold":true}}, {"text":"2025"}],
        [{"text":"Deposits"}, {"text":"1,250.50","look":{"align":"right","fill":"#fff2cc"}}],
        [{"text":"=1+1"}, {"text":"(300)"}],
        [{"text":"007"}]
    ]);
    let r = paste(&mut s, "Table1", &section, cells.clone());
    assert_eq!(kind(&r), "edited", "{r}");

    let get = |s: &mut Session<FakeHost>| {
        call(
            s,
            &json!({"cmd":"calc_cells","sheet":"Document tables","top":1,"left":1,"rows":5,"cols":2}),
        )
    };
    let shown = get(&mut s);
    let cell = |row: usize, col: usize| shown["cells"][row - 1][col - 1].clone();
    assert_eq!(cell(1, 2)["text"], "2025", "{shown}");
    assert_eq!(cell(2, 2)["text"], "1,250.50");
    assert_eq!(cell(2, 2)["look"]["align"], "right");
    assert_eq!(cell(2, 2)["look"]["fill"], "#FFF2CC");
    assert_eq!(cell(3, 1)["text"], "=1+1", "pasted text is never a formula");
    assert_eq!(cell(3, 2)["text"], "(300)");
    assert_eq!(cell(4, 1)["text"], "007");

    // One undo takes both away, one redo brings both back.
    let tables = |s: &mut Session<FakeHost>| {
        let ov = call(s, &json!({"cmd":"calc_overview"}));
        ov["tables"].as_array().unwrap().len()
    };
    let blocks = |v: &Value| {
        v["document"]["sections"][0]["blocks"]
            .as_array()
            .unwrap()
            .len()
    };
    let first = blocks(&doc);
    let undone = call(&mut s, &json!({"cmd":"undo"}));
    assert_eq!((blocks(&undone), tables(&mut s)), (first, 0));
    let redone = call(&mut s, &json!({"cmd":"redo"}));
    assert_eq!((blocks(&redone), tables(&mut s)), (first + 1, 1));

    // A refused edit leaves no table behind, and a bad table no block.
    let r = paste(&mut s, "Other", &json!("nowhere"), cells.clone());
    assert_eq!(kind(&r), "error", "{r}");
    let r = paste(&mut s, "Table1", &section, cells);
    assert_eq!(kind(&r), "error", "{r}");
    let doc = call(&mut s, &json!({"cmd":"document"}));
    assert_eq!((blocks(&doc), tables(&mut s)), (first + 1, 1));
}

#[test]
fn add_image_takes_picture_bytes_only() {
    let mut s = session();
    let svg = "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAxMCA1Ij48c2NyaXB0PmFsZXJ0KDEpPC9zY3JpcHQ+PHJlY3Qgd2lkdGg9IjEwIiBoZWlnaHQ9IjUiLz48L3N2Zz4=";
    let r = call(&mut s, &json!({"cmd":"add_image","data_base64":svg}));
    assert_eq!(kind(&r), "image", "{r}");
    let name = r["asset"].as_str().unwrap().to_owned();
    assert!(name.ends_with(".svg"));
    let kept = call(&mut s, &json!({"cmd":"asset","name":name}));
    assert_eq!(kind(&kept), "image", "{kept}");
    // Not a picture (HTML), and not base64.
    for bad in ["PGh0bWw+PC9odG1sPg==", "???"] {
        let r = call(&mut s, &json!({"cmd":"add_image","data_base64":bad}));
        assert_eq!(kind(&r), "error", "{r}");
    }
}

#[test]
fn a_full_size_pasted_table_is_quick() {
    let mut s = session();
    let doc = call(&mut s, &json!({"cmd":"document"}));
    let section = doc["document"]["sections"][0]["id"].clone();
    let table = |rows: usize| {
        let row = |r: usize| {
            (0..20)
                .map(|c| json!({"text":format!("{},{:03}.50", r + 1, c),"look":{"bold":c == 0}}))
                .collect::<Vec<_>>()
        };
        json!({"cmd":"edit","label":"Paste","commands":[
            {"op":"insert_block","section":section,"index":0,"block":
                {"id":"b1","content":{"type":"table","table":"Big"}}}],
            "tables":[{"name":"Big","cells":(0..rows).map(row).collect::<Vec<_>>()}]})
    };
    let r = call(&mut s, &table(501));
    assert!(
        r["message"].as_str().unwrap().contains("10020 cells"),
        "{r}"
    );
    let start = std::time::Instant::now();
    let r = call(&mut s, &table(500));
    assert_eq!(kind(&r), "edited", "{r}");
    println!("10,000 cells: {:?}", start.elapsed());
    assert!(start.elapsed().as_secs() < 30);
}

// ----- find and replace, word count (Phase 11) --------------------------------

/// A report whose text, live value, equation, table, header and title all
/// hold "deposits".
fn report_about_deposits() -> Session<FakeHost> {
    let mut s = session();
    call(
        &mut s,
        &json!({"cmd":"calc_set_cells","sheet":"Sheet1","top":1,"left":1,
                "rows":[["Item","Tk"],["Deposits","10"]]}),
    );
    let range = json!({"top": 1, "left": 1, "bottom": 2, "right": 2});
    call(
        &mut s,
        &json!({"cmd":"calc_create_table","name":"Items","sheet":"Sheet1","range":range,"header":true}),
    );
    let section = call(&mut s, &json!({"cmd":"document"}))["document"]["sections"][0]["id"].clone();
    let text = |t: &str| json!({"type":"text","text":t});
    let blocks = [
        json!({"type":"paragraph","inlines":[
            text("Deposits grew. "),
            {"type":"footnote","inlines":[text("Term deposits only.")]},
            {"type":"data_pill","reference":"Sheet1!A2"},
            text(" and dep"),
            {"type":"text","text":"osits","marks":{"bold":true}},
        ]}),
        json!({"type":"equation","latex":"\\text{deposits}"}),
        json!({"type":"table","table":"Items","caption":[text("Deposits by item")]}),
    ];
    let commands: Vec<Value> = blocks
        .into_iter()
        .enumerate()
        .map(|(i, content)| json!({"op":"insert_block","section":section,"index":i,"block":{"id":format!("f{i}"),"content":content}}))
        .chain([json!({"op":"set_title","title":"Deposits report"})])
        .collect();
    call(
        &mut s,
        &json!({"cmd":"edit","label":"Fill","commands":commands}),
    );
    s
}

#[test]
fn find_and_replace_across_the_report_is_one_undo_step() {
    let mut s = report_about_deposits();
    let r = call(&mut s, &json!({"cmd":"find","text":"DEPOSITS"}));
    assert_eq!(r["total"], 4, "{r}");
    assert_eq!(
        r["left"],
        json!({"live_values":1,"equations":1,"table_cells":1,"titles":1})
    );
    let at: Vec<&Value> = r["matches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| &m["at"])
        .collect();
    assert_eq!(
        at[0],
        &json!({"block":"f0","slot":"body","start":0,"end":8})
    );
    // Counted as the editor does: the footnote and the live value are one each.
    assert_eq!(
        at[1],
        &json!({"block":"f0","slot":"body","start":22,"end":30})
    );
    assert_eq!(
        at[2],
        &json!({"block":"f0","slot":"body","footnote":15,"start":5,"end":13})
    );
    assert_eq!(
        at[3],
        &json!({"block":"f2","slot":"caption","start":0,"end":8})
    );
    assert_eq!(r["matches"][2]["context"], "Term deposits only.");

    // One match, by its place; then that place holds no match any more.
    let one = json!({"cmd":"replace","text":"deposits","with":"savings","at":at[2]});
    assert_eq!(call(&mut s, &one)["count"], 1);
    assert_eq!(call(&mut s, &one)["count"], 0);
    let r = call(
        &mut s,
        &json!({"cmd":"replace","text":"deposits","with":"আমানত"}),
    );
    assert_eq!(r["count"], 3);
    assert_eq!(r["state"]["undo_label"], "Replace all");
    let doc = call(&mut s, &json!({"cmd":"document"}))["document"].clone();
    let blocks = &doc["sections"][0]["blocks"];
    let first = &blocks[0]["content"]["inlines"];
    assert_eq!(first[0]["text"], "আমানত grew. ");
    assert_eq!(first[1]["inlines"][0]["text"], "Term savings only.");
    assert_eq!(first[2]["type"], "data_pill");
    assert_eq!(first[3]["text"], " and আমানত");
    assert_eq!(blocks[1]["content"]["latex"], "\\text{deposits}");
    assert_eq!(doc["title"], "Deposits report");
    // The whole replace is one step, the single one before it another.
    call(&mut s, &json!({"cmd":"undo"}));
    assert_eq!(
        call(&mut s, &json!({"cmd":"find","text":"deposits"}))["total"],
        3
    );
    call(&mut s, &json!({"cmd":"undo"}));
    assert_eq!(
        call(&mut s, &json!({"cmd":"find","text":"deposits"}))["total"],
        4
    );
    let r = call(&mut s, &json!({"cmd":"find","text":""}));
    assert_eq!(r["kind"], "error");
}

#[test]
fn words_are_counted_with_live_values_captions_and_footnotes() {
    let mut s = report_about_deposits();
    let r = call(&mut s, &json!({"cmd":"count_words"}));
    // "Deposits grew. Deposits and deposits", "Term deposits only.",
    // "Deposits by item".
    assert_eq!(
        (&r["words"], &r["characters"], &r["characters_no_spaces"]),
        (&json!(11), &json!(71), &json!(63))
    );
    let r = call(&mut s, &json!({"cmd":"count_words","text":"ব্যাংকের আমানত"}));
    assert_eq!(r["words"], 2);
}

/// A paragraph "Net {-incom-}{+result+} reveneu fell" after the others, with
/// tracking on.
fn track_a_change(s: &mut Session<FakeHost>) {
    let section = call(s, &json!({"cmd":"document"}))["document"]["sections"][0]["id"].clone();
    let by = json!({"author":"Mina","at":"2026-12-26T21:30:00+06:00"});
    let block = json!({"id":"t1","content":{"type":"paragraph","inlines":[
        {"type":"text","text":"Net "},
        {"type":"text","text":"incom","marks":{"track":{"deleted":by}}},
        {"type":"text","text":"result","marks":{"track":{"inserted":by}}},
        {"type":"text","text":" reveneu fell"},
    ]}});
    let r = call(
        s,
        &json!({"cmd":"edit","label":"Track","commands":[
            {"op":"insert_block","section":section,"index":3,"block":block},
            {"op":"set_track_changes","on":true},
        ]}),
    );
    assert_eq!(r["kind"], "edited", "{r}");
}

#[test]
fn tracked_changes_are_read_over_and_made_by_replace() {
    let mut s = report_about_deposits();
    let count = |s: &mut Session<FakeHost>| call(s, &json!({"cmd":"count_words"}))["words"].clone();
    let before = count(&mut s).as_u64().unwrap();
    track_a_change(&mut s);
    assert_eq!(count(&mut s), before + 4);
    let found = |s: &mut Session<FakeHost>, t: &str| call(s, &json!({"cmd":"find","text":t}));
    assert_eq!(found(&mut s, "incom")["total"], 0);
    let r = found(&mut s, "net result");
    let at = json!({"block":"t1","slot":"body","start":0,"end":15});
    assert_eq!(r["matches"][0]["at"], at);

    call(&mut s, &json!({"cmd":"set_writing_settings","name":"Rana"}));
    let r = call(
        &mut s,
        &json!({"cmd":"replace","text":"fell","with":"rose"}),
    );
    assert_eq!(
        (&r["count"], &r["state"]["track_changes"]),
        (&json!(1), &json!(true))
    );
    let doc = call(&mut s, &json!({"cmd":"document"}))["document"].clone();
    let inlines = &doc["sections"][0]["blocks"][3]["content"]["inlines"];
    let change = |i: usize, what: &str| {
        let by = &inlines[i]["marks"]["track"][what]["author"];
        (inlines[i]["text"].clone(), by.clone())
    };
    assert_eq!(change(4, "deleted"), (json!("fell"), json!("Rana")));
    assert_eq!(change(5, "inserted"), (json!("rose"), json!("Rana")));

    // An export has the text with the changes made, and says so.
    let dir = tempfile::tempdir().unwrap();
    s.host_mut().save.push_back(dir.path().join("Copy.docx"));
    let r = call(&mut s, &json!({"cmd":"export_docx"}));
    assert!(r["warnings"].to_string().contains("tracked changes"), "{r}");
    // Or it has the changes.
    let plain = std::fs::read(dir.path().join("Copy.docx")).unwrap();
    for (request, file) in [
        (json!({"cmd":"export_docx","changes":true}), "Changes.docx"),
        (
            json!({"cmd":"export_pdf","preset":"digital","changes":true}),
            "Changes.pdf",
        ),
    ] {
        s.host_mut().save.push_back(dir.path().join(file));
        let r = call(&mut s, &request);
        assert!(r["warnings"].to_string().contains("tracked changes"), "{r}");
        assert!(!r["warnings"].to_string().contains("changes made"), "{r}");
    }
    assert!(
        std::fs::read(dir.path().join("Changes.docx"))
            .unwrap()
            .len()
            > plain.len()
    );
    call(&mut s, &json!({"cmd":"undo"}));
    let r = call(&mut s, &json!({"cmd":"undo"}));
    assert_eq!(r["state"]["track_changes"], false);
}

#[test]
fn deleted_words_are_not_checked() {
    if dictionaries().is_none() {
        return;
    }
    let mut s = report_about_deposits();
    track_a_change(&mut s);
    let r = call(&mut s, &json!({"cmd":"proofread","blocks":["t1"]}));
    assert_eq!(issue_words(&r), ["reveneu"], "{r}");
    let at = json!({"block":"t1","slot":"body","start":16,"end":23});
    assert_eq!(r["issues"][0]["at"], at);
}

/// Three languages, a word split by formatting, a list, a caption and a
/// footnote, with one misspelling in each, and things to leave alone.
fn report_with_misspellings() -> Session<FakeHost> {
    let mut s = report_about_deposits();
    let section = call(&mut s, &json!({"cmd":"document"}))["document"]["sections"][0]["id"].clone();
    let text = |t: &str| json!({"type":"text","text":t});
    let blocks = [
        json!({"type":"heading","level":1,"inlines":[text("The Bank’s NPLs and liqudity")]}),
        json!({"type":"paragraph","inlines":[
            text("💰 Reve"),
            {"type":"text","text":"neu","marks":{"bold":true}},
            {"type":"footnote","inlines":[text("See https://exampel.com, a sorce.")]},
            text(" grew to "),
            {"type":"data_pill","reference":"Sheet1!B2"},
            text("bn. বাংলাাা ভাষা"),
        ]}),
        json!({"type":"list","ordered":false,"items":[
            {"inlines":[text("Fine")],"children":[{"inlines":[text("كتابببب")],"children":[]}]},
        ]}),
    ];
    let commands: Vec<Value> = blocks
        .into_iter()
        .enumerate()
        .map(|(i, content)| json!({"op":"insert_block","section":section,"index":i,"block":{"id":format!("s{i}"),"content":content}}))
        .collect();
    let r = call(
        &mut s,
        &json!({"cmd":"edit","label":"Fill","commands":commands}),
    );
    assert_eq!(kind(&r), "edited", "{r}");
    s
}

fn issue_words(r: &Value) -> Vec<&str> {
    let issues = r["issues"].as_array().unwrap();
    issues.iter().map(|i| i["text"].as_str().unwrap()).collect()
}

#[test]
fn spelling_is_checked_everywhere_and_fixed_in_place() {
    if dictionaries().is_none() {
        return;
    }
    let mut s = report_with_misspellings();
    let r = call(&mut s, &json!({"cmd":"proofread"}));
    let words = ["liqudity", "Reveneu", "বাংলাাা", "sorce", "كتابببب"];
    assert_eq!(issue_words(&r), words, "{r}");
    assert_eq!((&r["total"], &r["missing"]), (&json!(5), &json!([])));
    // UTF-16 units: the coin sign counts two.
    assert_eq!(
        r["issues"][1],
        json!({"at":{"block":"s1","slot":"body","start":3,"end":10},"kind":"spelling","text":"Reveneu"})
    );
    assert_eq!(r["issues"][3]["at"]["footnote"], 10);
    assert_eq!(r["issues"][4]["at"]["slot"], json!({"item":[0, 0]}));

    // Only the blocks asked for.
    let one = call(&mut s, &json!({"cmd":"proofread","blocks":["s0", "gone"]}));
    assert_eq!(issue_words(&one), ["liqudity"]);

    // Every issue is a place `replace` takes, whatever text it is in.
    let better = call(
        &mut s,
        &json!({"cmd":"spelling_suggestions","word":"Reveneu"}),
    );
    assert_eq!(better["words"][0], "Revenue", "{better}");
    for issue in r["issues"].as_array().unwrap().iter().rev() {
        let fixed = call(
            &mut s,
            &json!({"cmd":"replace","text":issue["text"],"with":"fine","match_case":true,"at":issue["at"]}),
        );
        assert_eq!(fixed["count"], 1, "{issue}");
    }
    assert_eq!(call(&mut s, &json!({"cmd":"proofread"}))["total"], 0);
}

#[test]
fn autocorrect_settings_are_the_users() {
    let mut s = report_with_misspellings();
    let bank = json!([{"typed":"bb","put":"Bangladesh Bank"}]);
    let r = call(
        &mut s,
        &json!({"cmd":"set_writing_settings","dashes":false,"replacements":bank,"symbols":["৳"],"units":"inch","classic_editor":true,"name":" Human "}),
    );
    let now = json!({"kind":"writing_settings","spelling":true,"grammar":true,"english":"both","rules_off":[],"words":[],
                     "quotes":true,"dashes":false,"replacements":bank,"ruler":true,"classic_editor":true,"units":"inch","symbols":["৳"],"autosave":false,"keep_versions":false,"name":"Human"});
    assert_eq!(r, now);
    // One that can't be kept changes nothing.
    let bad = json!({"cmd":"set_writing_settings","quotes":false,
                     "replacements":[{"typed":"x","put":""}]});
    assert_eq!(kind(&call(&mut s, &bad)), "error");
    assert_eq!(call(&mut s, &json!({"cmd":"writing_settings"})), now);
    // A command's text stays as given.
    let straight = "He said \"bb\" -- once.";
    call(
        &mut s,
        &json!({"cmd":"edit","label":"t","commands":[{"op":"replace_block","block":
            {"id":"s0","content":{"type":"paragraph","inlines":[{"type":"text","text":straight}]}}}]}),
    );
    let doc = call(&mut s, &json!({"cmd":"document"}));
    assert!(doc.to_string().contains(&json!(straight).to_string()));
}

#[test]
fn words_are_learned_ignored_and_taken_back() {
    if dictionaries().is_none() {
        return;
    }
    let mut s = report_with_misspellings();
    let left = |s: &mut Session<FakeHost>| call(s, &json!({"cmd":"proofread"}))["total"].clone();
    let r = call(
        &mut s,
        &json!({"cmd":"learn_word","word":"liqudity","keep":true}),
    );
    assert_eq!(
        r,
        json!({"kind":"writing_settings","spelling":true,"grammar":true,"english":"both","rules_off":[],"words":["liqudity"],
               "quotes":true,"dashes":true,"replacements":[],"ruler":true,"classic_editor":false,"units":"auto","symbols":[],"autosave":false,"keep_versions":false,"name":""})
    );
    assert_eq!(left(&mut s), 4);
    // Ignored: not in the dictionary, but no longer an issue.
    let r = call(
        &mut s,
        &json!({"cmd":"learn_word","word":"sorce","keep":false}),
    );
    assert_eq!(r["words"], json!(["liqudity"]));
    assert_eq!(left(&mut s), 3);
    let r = call(
        &mut s,
        &json!({"cmd":"set_writing_settings","spelling":false,"words":["বাংলাাা"]}),
    );
    assert_eq!(
        (&r["spelling"], &r["words"]),
        (&json!(false), &json!(["বাংলাাা"]))
    );
    assert_eq!(left(&mut s), 3, "liqudity again, বাংলাাা no more");
    assert_eq!(
        kind(&call(
            &mut s,
            &json!({"cmd":"learn_word","word":" ","keep":true})
        )),
        "error"
    );
}

#[test]
fn without_dictionaries_nothing_is_underlined() {
    let config = SessionConfig {
        crash_guard: false,
        ..SessionConfig::default()
    };
    let mut s = Session::new(FakeHost::default(), config).unwrap();
    let r = call(&mut s, &json!({"cmd":"proofread"}));
    assert_eq!(
        (&r["total"], &r["missing"]),
        (&json!(0), &json!(["ar", "bn", "en", "en-GB"]))
    );
}

/// A report with grammar mistakes beside a live value, a misspelled word and
/// Bangla text.
#[test]
fn grammar_is_checked_fixed_ignored_and_turned_off() {
    if dictionaries().is_none() || render_worker_exe().is_none() {
        return;
    }
    let mut s = session();
    let doc = call(&mut s, &json!({"cmd":"document"}));
    let section = doc["document"]["sections"][0]["id"].clone();
    let text = |t: &str| json!({"type":"text","text":t});
    let paragraphs = [
        json!([text("The Board could "), {"type":"text","text":"of","marks":{"bold":true}}, text(" agreed on on it.")]),
        // Next to an equation: what it says is not known.
        json!([text("Growth was a "), {"type":"math","latex":"8%"}, text(" rise.")]),
        json!([text("ব্যাংকের আমানত বেড়েছে the the.")]),
        json!([text("The organisation has an liqudity plan.")]),
    ];
    let commands: Vec<Value> = paragraphs
        .iter()
        .enumerate()
        .map(|(i, inlines)| {
            json!({"op":"insert_block","section":section,"index":i,"block":
                {"id":format!("g{i}"),"content":{"type":"paragraph","inlines":inlines}}})
        })
        .collect();
    let r = call(
        &mut s,
        &json!({"cmd":"edit","label":"t","commands":commands}),
    );
    assert_eq!(kind(&r), "edited", "{r}");

    let proof = |s: &mut Session<FakeHost>| call(s, &json!({"cmd":"proofread"}));
    let r = proof(&mut s);
    assert_eq!(
        issue_words(&r),
        ["could of", "on on", "an", "liqudity"],
        "{r}"
    );
    assert_eq!(r["missing"], json!([]));
    let first = &r["issues"][0];
    assert_eq!(
        (&first["kind"], &first["fixes"][0]),
        (&json!("grammar"), &json!("could have"))
    );
    assert!(
        first["message"].as_str().unwrap().contains("have"),
        "{first}"
    );

    // A fix goes through `replace`, across formatting.
    let fixed = call(
        &mut s,
        &json!({"cmd":"replace","text":first["text"],"with":first["fixes"][0],"match_case":true,"at":first["at"]}),
    );
    assert_eq!(fixed["count"], 1, "{fixed}");
    call(
        &mut s,
        &json!({"cmd":"ignore_grammar","rule":"RepeatedWords","text":"on on"}),
    );
    let r = proof(&mut s);
    assert_eq!(issue_words(&r), ["an", "liqudity"], "{r}");

    // A rule turned off, one kind of English, and no grammar at all.
    let rule = &r["issues"][0]["rule"];
    let set = json!({"cmd":"set_writing_settings","rules_off":[rule],"english":"american"});
    let now = call(&mut s, &set);
    assert_eq!(
        (&now["rules_off"], &now["english"]),
        (&json!([rule]), &json!("american"))
    );
    assert_eq!(issue_words(&proof(&mut s)), ["organisation", "liqudity"]);
    call(
        &mut s,
        &json!({"cmd":"set_writing_settings","rules_off":[],"english":"british","grammar":false}),
    );
    assert_eq!(issue_words(&proof(&mut s)), ["liqudity"]);
}

#[test]
fn misspellings_on_the_pages_have_boxes() {
    if dictionaries().is_none() {
        return;
    }
    let mut s = report_with_misspellings();
    let laid = call(&mut s, &json!({"cmd":"live_layout"}));
    assert_eq!(kind(&laid), "live_pages", "{laid}");
    let r = call(&mut s, &json!({"cmd":"live_proof","pages":[0]}));
    assert_eq!(kind(&r), "live_proof", "{r}");
    assert_eq!(issue_words(&r).len(), 5);
    let marked: std::collections::BTreeSet<u64> = r["marks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["mark"].as_u64().unwrap())
        .collect();
    assert_eq!(marked.len(), 5, "each one has a box: {r}");
    let none = call(&mut s, &json!({"cmd":"live_proof","pages":[7]}));
    assert_eq!((&none["issues"], &none["marks"]), (&json!([]), &json!([])));
}

/// Phase 11: standard texts kept with the report: put in, renamed with
/// Calc, undone, and still there after the file is opened again.
/// Phase 13 part 4.
#[test]
fn an_equation_is_checked_and_drawn() {
    let mut s = session();
    let mut ask = |latex: &str, draw: Value| {
        call(
            &mut s,
            &json!({"cmd":"check_equation","latex":latex,"draw":draw}),
        )
    };
    let checked = ask(r"\frac{a}{2}", Value::Null);
    assert_eq!(checked, json!({"kind":"equation","ok":true,"message":null}));
    let own = ask(r"\frac{a}{2}", json!("own_line"));
    assert_eq!(own["ok"], true, "{own}");
    assert!(own["svg"].as_str().unwrap().starts_with("<svg"));
    assert_ne!(ask(r"\frac{a}{2}", json!("in_text"))["svg"], own["svg"]);
    let bad = ask(r"\nosuchthing", json!("own_line"));
    assert_eq!((&bad["ok"], &bad["svg"]), (&json!(false), &Value::Null));
    assert!(bad["message"].is_string());
}

/// Phase 11 part 7.
#[test]
fn sparklines_follow_calc() {
    let mut s = session();
    let cells = json!({"cmd":"calc_set_cells","sheet":"Sheet1","top":1,"left":1,
                       "rows":[["Month","Amount"],["Jan","10"],["Feb","30"],["Mar","20"]]});
    call(&mut s, &cells);
    let table = json!({"cmd":"calc_create_table","sheet":"Sheet1","name":"Sales","header":true,
                       "range":{"top":1,"left":1,"bottom":4,"right":2}});
    assert_eq!(kind(&call(&mut s, &table)), "calc_changed");
    let sec = first_section(&mut s);
    let line =
        json!([{"type":"text","text":"Sales "},{"type":"sparkline","reference":"Sales[Amount]"}]);
    insert(&mut s, &sec, 0, paragraph("b1", line));

    let drawn = |s: &mut Session<FakeHost>, reference: &str| {
        let req =
            json!({"cmd":"draw_sparklines","sparklines":[{"reference":reference,"style":"bars"}]});
        call(s, &req)["svgs"][0].clone()
    };
    let before = drawn(&mut s, "Sales[Amount]");
    assert!(before.as_str().unwrap().starts_with("<svg"));
    assert_eq!(drawn(&mut s, "Sales[Month]"), Value::Null, "no numbers");

    // A change in Calc changes the drawing; a renamed table is followed.
    call(
        &mut s,
        &json!({"cmd":"calc_set_cell","sheet":"Sheet1","row":3,"col":2,"input":"5"}),
    );
    assert_ne!(drawn(&mut s, "Sales[Amount]"), before);
    let uses = call(&mut s, &json!({"cmd":"calc_referenced_by","table":"Sales"}));
    assert!(uses.to_string().contains("Sparkline in block b1"), "{uses}");
    call(
        &mut s,
        &json!({"cmd":"calc_rename_table","table":"Sales","name":"Income"}),
    );
    let doc = call(&mut s, &json!({"cmd":"document"}));
    let inline = &doc["document"]["sections"][0]["blocks"][0]["content"]["inlines"][1];
    assert_eq!(
        *inline,
        json!({"type":"sparkline","reference":"Income[Amount]"}),
        "{doc}"
    );
    let state = call(&mut s, &json!({"cmd":"state"}));
    assert_eq!(state["broken"], json!([]));

    // A reference that is lost stops the export, not the preview. A table
    // that isn't there is refused (rule 3), so it goes after the sparkline.
    call(&mut s, &json!({"cmd":"calc_add_sheet","name":"G"}));
    call(
        &mut s,
        &json!({"cmd":"calc_set_cells","sheet":"G","top":1,"left":1,"rows":[["Amount"],["1"],["2"]]}),
    );
    call(
        &mut s,
        &json!({"cmd":"calc_create_table","sheet":"G","name":"Gone",
                "range":{"top":1,"left":1,"bottom":3,"right":1},"header":true}),
    );
    let lost = paragraph(
        "b2",
        json!([{"type":"sparkline","reference":"Gone[Amount]"}]),
    );
    assert_eq!(kind(&insert(&mut s, &sec, 1, lost)), "edited");
    call(
        &mut s,
        &json!({"cmd":"calc_delete_table","table":"Gone","keep_cells":true}),
    );
    let state = call(&mut s, &json!({"cmd":"state"}));
    assert!(
        state["broken"]
            .to_string()
            .contains("sparkline Gone[Amount]")
    );
    let preview = call(&mut s, &json!({"cmd":"preview","max_pages":1}));
    assert_eq!(kind(&preview), "preview", "{preview}");
    let bad = paragraph(
        "b3",
        json!([{"type":"sparkline","reference":"A","color":"red"}]),
    );
    let req = json!({"cmd":"edit","label":"x","commands":[
        {"op":"insert_block","section":sec,"index":0,"block":bad}]});
    assert!(
        call(&mut s, &req)["kind"] != "edited",
        "a colour is #RRGGBB"
    );
}

#[test]
fn saved_texts_are_kept_put_in_and_follow_calc() {
    let mut s = session();
    let table = json!({"cmd":"calc_set_cells","sheet":"Sheet1","top":1,"left":1,
                       "rows":[["Item","Amount"],["Cash","10"]]});
    call(&mut s, &table);
    let table = json!({"cmd":"calc_create_table","sheet":"Sheet1","name":"Sales","header":true,
                       "range":{"top":1,"left":1,"bottom":2,"right":2}});
    assert_eq!(kind(&call(&mut s, &table)), "calc_changed");
    let sec = first_section(&mut s);
    let first = paragraph("b1", json!([{"type":"text","text":"First"}]));
    insert(&mut s, &sec, 0, first);
    let text = json!({"name":"Disclaimer","blocks":[
        paragraph("x1", json!([{"type":"text","text":"Total "},{"type":"data_pill","reference":"Sales[Amount]"}])),
        paragraph("x2", json!([{"type":"text","text":"Unaudited."}])),
    ]});
    let save =
        json!({"cmd":"edit","label":"Save text","commands":[{"op":"save_text","text":text}]});
    assert_eq!(kind(&call(&mut s, &save)), "edited");
    let texts = |s: &mut Session<FakeHost>| call(s, &json!({"cmd":"saved_texts"}))["texts"].clone();
    assert_eq!(texts(&mut s)[0]["name"], "Disclaimer");

    let blocks = |s: &mut Session<FakeHost>| {
        call(s, &json!({"cmd":"document"}))["document"]["sections"][0]["blocks"]
            .as_array()
            .unwrap()
            .clone()
    };
    let before = blocks(&mut s).len();
    let put = |s: &mut Session<FakeHost>, req: Value| kind(&call(s, &req)).to_owned();
    let req = json!({"cmd":"insert_saved_text","name":"disclaimer","after":"b1"});
    assert_eq!(put(&mut s, req), "edited");
    assert_eq!(
        put(
            &mut s,
            json!({"cmd":"insert_saved_text","name":"Disclaimer"})
        ),
        "edited"
    );
    assert_eq!(
        put(&mut s, json!({"cmd":"insert_saved_text","name":"None"})),
        "error"
    );
    let now = blocks(&mut s);
    assert_eq!(now.len(), before + 4);
    assert_eq!(now[2]["content"]["inlines"][0]["text"], "Unaudited.");
    assert_ne!(now[1]["id"], "x1", "a copy has ids of its own");
    assert_eq!(now[1]["content"], now[before + 2]["content"]);
    call(&mut s, &json!({"cmd":"undo"}));
    assert_eq!(blocks(&mut s).len(), before + 2, "one undo step");

    // A renamed table is followed in the saved text too.
    call(
        &mut s,
        &json!({"cmd":"calc_rename_table","table":"Sales","name":"Revenue"}),
    );
    assert!(texts(&mut s).to_string().contains("Revenue[Amount]"));

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("Texts.dgd");
    s.host_mut().save.push_back(file.clone());
    assert_eq!(put(&mut s, json!({"cmd":"save"})), "saved");
    let mut t = session();
    t.host_mut().open.push_back(file);
    assert_eq!(put(&mut t, json!({"cmd":"open_document"})), "document");
    assert_eq!(texts(&mut t), texts(&mut s));
}

#[test]
fn hidden_marks_of_the_pages_are_found() {
    let mut s = session();
    let sec = first_section(&mut s);
    let inlines = json!([{"type":"text","text":"One two"},{"type":"line_break"},{"type":"text","text":"three"}]);
    insert(&mut s, &sec, 0, paragraph("b1", inlines));
    let page_break = json!({"id":"b2","content":{"type":"page_break"}});
    insert(&mut s, &sec, 1, page_break);
    assert_eq!(
        kind(&call(&mut s, &json!({"cmd":"live_layout"}))),
        "live_pages"
    );
    let kinds = |s: &mut Session<FakeHost>, page: usize| -> Vec<String> {
        let r = call(s, &json!({"cmd":"live_hidden","pages":[page]}));
        assert_eq!(kind(&r), "live_hidden", "{r}");
        let marks = r["marks"].as_array().unwrap().iter();
        marks
            .map(|m| m["kind"].as_str().unwrap().to_owned())
            .collect()
    };
    let mut first = kinds(&mut s, 0);
    first.sort();
    assert_eq!(first, ["line", "page_break", "paragraph", "space"]);
    assert_eq!(
        kinds(&mut s, 1),
        ["paragraph"],
        "the empty line it starts with"
    );
}

/// Phase TC: what the pages show of tracked changes besides the text.
#[test]
fn tracked_changes_are_found_on_the_pages() {
    let mut s = session();
    let sec = first_section(&mut s);
    let by = |author: &str, day| json!({"author": author, "at": format!("2026-12-{day}T21:30:00+06:00")});
    let mut first = paragraph("b1", json!([{"type":"text","text":"One two"}]));
    first["track"] = json!({"inserted": by("Rana", 25)});
    let mut second = paragraph(
        "b2",
        json!([
            {"type":"text","text":"three","marks":{"track":{"deleted":by("Asha", 26)}}},
        ]),
    );
    second["track"] = json!({"inserted": by("Rana", 25), "deleted": by("Asha", 26)});
    let blocks = [
        first,
        second,
        json!({"id":"b3","content":{"type":"list","ordered":false,"items":[
            {"inlines":[{"type":"text","text":"item"}]},
            {"inlines":[{"type":"text","text":"new item"}],"track":{"inserted":by("Rana", 26)}},
        ]}}),
        json!({"id":"b4","content":{"type":"contents"},"track":{"deleted":by("Rana", 26)}}),
        json!({"id":"b5","content":{"type":"page_break"},"track":{"inserted":by("Rana", 26)}}),
        paragraph("b6", json!([{"type":"text","text":"as it was"}])),
    ];
    for (i, block) in blocks.into_iter().enumerate() {
        insert(&mut s, &sec, i, block);
    }
    let r = call(&mut s, &json!({"cmd":"live_layout"}));
    assert_eq!(kind(&r), "live_pages", "{r}");
    let r = call(&mut s, &json!({"cmd":"live_changes","pages":[0,1]}));
    assert_eq!(kind(&r), "live_changes", "{r}");
    let list = |v: &Value| v.as_array().unwrap().clone();
    let boxes: Vec<_> = list(&r["blocks"])
        .iter()
        .map(|b| {
            (
                b["block"].as_str().unwrap().to_owned(),
                b["whole"]["kind"].clone(),
                list(&b["changes"]).len(),
            )
        })
        .collect();
    let expected = [
        ("b1", Value::Null, 1),
        ("b2", Value::Null, 2),
        ("b3", Value::Null, 1),
        ("b4", json!("deleted"), 1),
    ];
    assert_eq!(
        boxes,
        expected.map(|(id, whole, n)| (id.to_owned(), whole, n)),
        "{r}"
    );
    let signs: Vec<_> = list(&r["signs"])
        .iter()
        .map(|m| {
            format!(
                "{} {} {}",
                m["at"]["kind"], m["change"]["kind"], m["change"]["author"]
            )
            .replace('"', "")
        })
        .collect();
    assert_eq!(
        signs,
        [
            "paragraph inserted Rana",
            "paragraph deleted Asha",
            "paragraph inserted Rana",
            "page_break inserted Rana",
        ]
    );
    for b in list(&r["blocks"]) {
        assert!(
            b["bottom"].as_f64() > b["top"].as_f64() && b["edge"].as_f64() <= b["left"].as_f64(),
            "{b}"
        );
    }
}

/// Phase TC: a live value that changes is not an edit of the report.
#[test]
fn new_data_is_not_a_tracked_change() {
    let mut s = session();
    let sec = first_section(&mut s);
    let set = |s: &mut Session<FakeHost>, v: &str| {
        let r = call(
            s,
            &json!({"cmd":"calc_set_cell","sheet":"Sheet1","row":2,"col":1,"input":v}),
        );
        assert_ne!(kind(&r), "error", "{r}");
        r
    };
    set(&mut s, "41");
    let pill = json!({"type":"data_pill","reference":"Sheet1!A2"});
    let put_in = json!({"type":"data_pill","reference":"Sheet1!A2",
        "track":{"inserted":{"author":"Rana","at":"2026-12-26T21:30:00+06:00"}}});
    insert(&mut s, &sec, 0, paragraph("b1", json!([pill])));
    call(
        &mut s,
        &json!({"cmd":"edit","label":"Track","commands":[{"op":"set_track_changes","on":true}]}),
    );
    let document =
        |s: &mut Session<FakeHost>| call(s, &json!({"cmd":"document"}))["document"].clone();
    let before = document(&mut s);
    let r = set(&mut s, "42");
    assert_eq!(r["change_authors"], json!([]), "{r}");
    assert_eq!(document(&mut s), before);

    // One put in as a change stays one, whatever its value is.
    insert(&mut s, &sec, 1, paragraph("b2", json!([put_in])));
    let before = document(&mut s);
    let r = set(&mut s, "43");
    assert_eq!(
        r["change_authors"],
        json!([{"name":"Rana","color":"#1D4ED8"}]),
        "{r}"
    );
    assert_eq!(document(&mut s), before);
}

/// Phase TC session 5: the changes are listed, and accepted or rejected as
/// one undo step.
#[test]
fn tracked_changes_are_settled_and_undone() {
    let mut s = session();
    let sec = first_section(&mut s);
    let by = |who: &str| json!({"author":who,"at":"2026-12-26T21:30:00+06:00"});
    let text = |t: &str, track: Value| json!({"type":"text","text":t,"marks":{"track":track}});
    let one = json!([{"type":"text","text":"Net "}, text("loss", json!({"deleted":by("Rana")})),
        text("profit", json!({"inserted":by("Rana")}))]);
    insert(&mut s, &sec, 0, paragraph("b1", one));
    let table = json!({"id":"b2","track":{"inserted":by("Mina")},"content":{"type":"page_break"}});
    insert(&mut s, &sec, 1, table);
    let listed = |s: &mut Session<FakeHost>| {
        let r = call(s, &json!({"cmd":"changes"}));
        assert_eq!(kind(&r), "changes");
        r["changes"].clone()
    };
    let changes = listed(&mut s);
    assert_eq!(
        changes[1],
        json!({"id":"in:b1:body:8","kind":"inserted","author":"Rana","at":"2026-12-26T21:30:00+06:00",
            "text":"profit","block":"b1","place":{"block":"b1","slot":"body","start":8,"end":14}})
    );
    assert_eq!(changes[2]["text"], "[page break]");
    assert_eq!(changes[2]["place"], Value::Null);
    let document =
        |s: &mut Session<FakeHost>| call(s, &json!({"cmd":"document"}))["document"].clone();
    let before = document(&mut s);

    let r = call(
        &mut s,
        &json!({"cmd":"settle_changes","accept":false,"ids":["in:b1:body:8"]}),
    );
    assert_eq!(
        (kind(&r), &r["count"]),
        ("changes_settled", &json!(1)),
        "{r}"
    );
    assert_eq!(r["state"]["undo_label"], "Reject change");
    assert_eq!(listed(&mut s).as_array().unwrap().len(), 2);
    call(&mut s, &json!({"cmd":"undo"}));
    assert_eq!(document(&mut s), before);

    let r = call(&mut s, &json!({"cmd":"settle_changes","accept":true}));
    assert_eq!(
        (&r["count"], &r["state"]["change_authors"]),
        (&json!(3), &json!([]))
    );
    let blocks = &document(&mut s)["sections"][0]["blocks"];
    assert_eq!(
        blocks[0]["content"]["inlines"],
        json!([{"type":"text","text":"Net profit"}])
    );
    // Nothing left: no undo step.
    let r = call(&mut s, &json!({"cmd":"settle_changes","accept":true}));
    assert_eq!(
        (&r["count"], &r["state"]["undo_label"]),
        (&json!(0), &json!("Accept all changes"))
    );
}

/// Phase 11 part 8: sources are kept by edits (undo works), citations are
/// written from them, and a cited source that is gone is listed as broken.
#[test]
fn sources_are_cited_listed_and_undone() {
    let mut s = session();
    let sec = first_section(&mut s);
    let para = paragraph(
        "b1",
        json!([{"type":"text","text":"As shown "},{"type":"citation","source":"bb","pages":"4"}]),
    );
    insert(&mut s, &sec, 0, para);
    let source =
        json!({"id":"bb","authors":["Bangladesh Bank"],"title":"Annual Report","year":2023});
    let save = json!({"cmd":"edit","label":"Add source","commands":[{"op":"save_source","source":source}]});
    assert_eq!(kind(&call(&mut s, &save)), "edited");
    let list = call(&mut s, &json!({"cmd":"citations"}));
    assert_eq!(list["style"], "author_date");
    assert_eq!(list["sources"][0]["short"], "Bangladesh Bank, 2023");
    assert_eq!(list["sources"][0]["uses"], 1);
    assert_eq!(list["list"][0], "Bangladesh Bank (2023). Annual Report.");

    let style = json!({"cmd":"edit","label":"Citation style","commands":[{"op":"set_citation_style","style":"numbered"}]});
    assert_eq!(kind(&call(&mut s, &style)), "edited");
    let list = call(&mut s, &json!({"cmd":"citations"}));
    assert_eq!(list["sources"][0]["short"], "1");
    assert_eq!(list["list"][0], "[1] Bangladesh Bank, Annual Report, 2023.");
    call(&mut s, &json!({"cmd":"undo"}));
    assert_eq!(
        call(&mut s, &json!({"cmd":"citations"}))["style"],
        "author_date"
    );

    let bad = json!({"cmd":"edit","label":"Add source","commands":[{"op":"save_source","source":
        {"id":"x","title":"T","url":"mailto:a@b.c"}}]});
    assert_eq!(kind(&call(&mut s, &bad)), "error");

    call(&mut s, &json!({"cmd":"undo"}));
    let state = call(&mut s, &json!({"cmd":"state"}));
    let broken = state["broken"].as_array().cloned().unwrap_or_default();
    assert!(
        broken.iter().any(|b| b == "citation of source bb"),
        "{broken:?}"
    );
}

/// Phase 11 part 8: words marked for the index are listed in its order.
#[test]
fn index_terms_are_listed_in_order() {
    let mut s = session();
    let sec = first_section(&mut s);
    let mark = |text: &str, term: Value| json!({"type":"text","text":text,"marks":{"index":term}});
    let para = paragraph(
        "b1",
        json!([
            mark("NSFR", json!({"term":"Ratios","sub":"NSFR"})),
            {"type":"text","text":" and "},
            mark("capital", json!({"term":"Capital"}))
        ]),
    );
    insert(&mut s, &sec, 0, para);
    let index = json!({"id":"b2","content":{"type":"index"}});
    insert(&mut s, &sec, 1, index);
    let r = call(&mut s, &json!({"cmd":"index_terms"}));
    assert_eq!(r["kind"], "index_terms");
    assert_eq!(
        r["terms"],
        json!([
            {"term":"Capital","places":1,"subs":[]},
            {"term":"Ratios","places":0,"subs":[{"term":"NSFR","places":1,"subs":[]}]}
        ])
    );
}

/// A program that doesn't carry the layout engine (`dgd`) says what is
/// missing when there is no render worker.
#[test]
fn without_a_worker_or_the_engine_nothing_is_laid_out() {
    let config = SessionConfig {
        crash_guard: false,
        ..SessionConfig::default()
    };
    let mut s = Session::new(FakeHost::default(), config).unwrap();
    let sec = first_section(&mut s);
    insert(
        &mut s,
        &sec,
        0,
        paragraph("b1", json!([{"type":"text","text":"Hello"}])),
    );
    let r = call(&mut s, &json!({"cmd":"preview"}));
    assert_eq!(kind(&r), "error");
    assert!(
        r.to_string().contains("docugrid-renderworker is missing"),
        "{r}"
    );
}

#[test]
fn page_design_goes_on_one_master_page_or_on_all() {
    // Phase WP: Layout > Page design.
    let mut s = session();
    call(&mut s, &json!({"cmd":"document"}));
    let svg = "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAxMCA1Ij48cmVjdCB3aWR0aD0iMTAiIGhlaWdodD0iNSIvPjwvc3ZnPg==";
    let logo = call(&mut s, &json!({"cmd":"add_image","data_base64":svg}))["asset"].clone();
    let set = call(
        &mut s,
        &json!({"cmd":"set_page_setup","master_page":"report-body",
            "setup":{"border":{"style":"dashed"},"background":{"picture":{"asset":logo}}},
            "all_pages":{"watermark":{"text":"DRAFT"}}}),
    );
    assert_eq!(kind(&set), "document", "{set}");
    let looks = &set["state"]["page_looks"];
    for key in ["cover", "front-matter", "report-body", "wide-landscape"] {
        assert_eq!(looks[key]["watermark"]["text"], "DRAFT", "{key}");
    }
    assert_eq!(
        looks["report-body"]["border"]["edges"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(looks["cover"]["border"], Value::Null);
    assert_eq!(looks["cover"]["setup"]["border"]["edges"], json!([]));

    // What the window sends back for "none" takes it away.
    let bare = json!({"text":"","color":"#9AA4AE","opacity_percent":18});
    let off = call(
        &mut s,
        &json!({"cmd":"set_page_setup","master_page":"cover","setup":{"watermark":bare}}),
    );
    assert_eq!(
        off["state"]["page_looks"]["cover"]["watermark"],
        Value::Null
    );
    assert_eq!(
        off["state"]["page_looks"]["report-body"]["watermark"]["text"],
        "DRAFT"
    );

    // A mistake changes nothing and says what is wrong.
    let wrong = |s: &mut Session<FakeHost>, setup: Value| {
        let r = call(
            s,
            &json!({"cmd":"set_page_setup","master_page":"cover","setup":setup}),
        );
        assert_eq!(kind(&r), "error", "{r}");
        r["message"].as_str().unwrap().to_owned()
    };
    let gone = json!({"background":{"picture":{"asset":format!("{}.png", "0".repeat(64))}}});
    assert!(wrong(&mut s, gone).contains("not in this report"));
    let far = json!({"border":{"distance_mm":35.0}});
    assert!(wrong(&mut s, far).starts_with("The page border must be in the margins"));

    // One step for one Apply, on all pages.
    call(&mut s, &json!({"cmd":"undo"}));
    let r = call(&mut s, &json!({"cmd":"undo"}));
    assert_eq!(
        r["state"]["page_looks"]["wide-landscape"]["watermark"],
        Value::Null
    );
    assert_eq!(
        r["state"]["page_looks"]["report-body"]["border"],
        Value::Null
    );
}

#[test]
fn line_numbers_and_hyphenation_are_undo_steps() {
    // Phase WP session 6: Page setup's line numbers, Layout > Hyphenation.
    let mut s = session();
    let looks = |s: &mut Session<FakeHost>| call(s, &json!({"cmd":"state"}));
    let set = call(
        &mut s,
        &json!({"cmd":"set_page_setup","master_page":"report-body","setup":{
            "line_numbers":{"restart":"section","every":5}}}),
    );
    assert_eq!(kind(&set), "document", "{set}");
    let lines = &set["state"]["page_looks"]["report-body"]["setup"]["line_numbers"];
    assert_eq!(lines, &json!({"restart":"section","every":5}));
    let bad = call(
        &mut s,
        &json!({"cmd":"set_page_setup","master_page":"report-body","setup":{
            "line_numbers":{"every":101}}}),
    );
    assert_eq!(kind(&bad), "error", "{bad}");
    let off = call(
        &mut s,
        &json!({"cmd":"set_page_setup","master_page":"report-body","setup":{
            "line_numbers":{"every":0}}}),
    );
    assert_eq!(
        off["state"]["page_looks"]["report-body"]["setup"]["line_numbers"]["every"],
        0
    );

    let on = call(&mut s, &json!({"cmd":"set_hyphenation","on":true}));
    assert_eq!(on["state"]["type_look"]["hyphenate"], true, "{on}");
    call(&mut s, &json!({"cmd":"undo"}));
    assert_eq!(looks(&mut s)["type_look"]["hyphenate"], false);
    call(&mut s, &json!({"cmd":"undo"}));
    assert_eq!(
        looks(&mut s)["page_looks"]["report-body"]["setup"]["line_numbers"]["every"],
        5
    );
}

#[test]
fn the_report_look_changes_what_it_is_given() {
    // Phase 12 session 5.
    let mut s = session();
    call(&mut s, &json!({"cmd":"new_document"}));
    let look = |s: &mut _| call(s, &json!({"cmd":"state"}))["type_look"].clone();
    let before = look(&mut s);
    let set = call(
        &mut s,
        &json!({"cmd":"set_report_look","look":{"body_size_pt":12,"heading_size_pt":[20,15,10],
            "heading_color":"#14532D","number_headings":false}}),
    );
    let now = &set["state"]["type_look"];
    assert_eq!(now["body_size_pt"], 12.0, "{set}");
    assert_eq!(
        now["heading_size_pt"],
        json!([20.0, 15.0, 10.0, 10.0, 10.0, 10.0])
    );
    assert_eq!(now["heading_color"], "#14532D");
    assert_eq!(now["number_headings"], false);
    assert_eq!(now["link_color"], before["link_color"]);
    for bad in [
        json!({"body_size_pt":40}),
        json!({"heading_size_pt":[12,11]}),
        json!({"text_color":"red"}),
        json!({"font":"a;b"}),
        json!({"leading_em":1}),
    ] {
        let r = call(&mut s, &json!({"cmd":"set_report_look","look":bad}));
        assert_eq!(r["kind"], "error", "{r}");
    }
    call(&mut s, &json!({"cmd":"undo"}));
    assert_eq!(look(&mut s), before);
}

#[test]
fn own_styles_are_made_changed_and_taken_away() {
    // Phase 12 session 3.
    let mut s = session();
    let styles = |r: &Value| r["state"]["styles"].clone();
    let key = json!({"name":" Key message ","text":{"bold":true}});
    let made = call(&mut s, &json!({"cmd":"save_style","style":key}));
    assert_eq!(kind(&made), "document", "{made}");
    assert_eq!(
        styles(&made),
        json!({"key-message":{"name":"Key message","kind":"paragraph","text":{"bold":true}}})
    );
    let again = call(
        &mut s,
        &json!({"cmd":"save_style","style":{"name":"KEY MESSAGE"}}),
    );
    assert_eq!(kind(&again), "error", "{again}");
    let named = call(
        &mut s,
        &json!({"cmd":"save_style","id":"key-message","style":{"name":"Summary","align":"center"}}),
    );
    assert_eq!(styles(&named)["key-message"]["name"], "Summary", "{named}");
    let kind_changed =
        json!({"cmd":"save_style","id":"key-message","style":{"name":"S","kind":"character"}});
    assert_eq!(kind(&call(&mut s, &kind_changed)), "error");

    let mut block = paragraph("p-own", json!([{"type":"text","text":"Up"}]));
    block["format"] = json!({"style":"key-message"});
    let section = made["document"]["sections"][0]["id"].clone();
    let put = call(
        &mut s,
        &json!({"cmd":"edit","label":"Style","commands":[
            {"op":"insert_block","section":section,"index":0,"block":block}]}),
    );
    assert_eq!(kind(&put), "edited", "{put}");
    let gone = call(&mut s, &json!({"cmd":"remove_style","id":"key-message"}));
    assert_eq!(styles(&gone), json!({}), "{gone}");
    // Text still names the style that was deleted, so a new one of its name
    // gets another id.
    let new = call(
        &mut s,
        &json!({"cmd":"save_style","style":{"name":"Key message"}}),
    );
    assert!(styles(&new).get("key-message-2").is_some(), "{new}");
    for _ in 0..2 {
        call(&mut s, &json!({"cmd":"undo"}));
    }
    let back = call(&mut s, &json!({"cmd":"state"}));
    assert_eq!(back["styles"]["key-message"]["name"], "Summary", "{back}");
}

fn versions(answer: &Value) -> Vec<(String, String)> {
    let word = |v: &Value| v.as_str().unwrap().to_owned();
    let list = answer["versions"].as_array().unwrap();
    list.iter()
        .map(|v| (word(&v["kind"]), word(&v["name"])))
        .collect()
}

fn set_text(s: &mut Session<FakeHost>, id: &str, text: &str) {
    let block = paragraph(id, json!([{"type":"text","text":text}]));
    let r = call(
        s,
        &json!({"cmd":"edit","label":"Typing","commands":[{"op":"replace_block","block":block}]}),
    );
    assert_eq!(kind(&r), "edited", "{r}");
}

#[test]
fn versions_are_kept_compared_and_gone_back_to() {
    let dir = tempfile::tempdir().unwrap();
    let list = json!({"cmd":"versions"});
    let mut s = session_in(dir.path());
    type_text(&mut s, "b1", "The LCR was 112% in June.");
    type_text(&mut s, "b2", "Leaves soon.");
    let svg = "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAxMCA1Ij48cmVjdCB3aWR0aD0iMTAiIGhlaWdodD0iNSIvPjwvc3ZnPg==";
    let image = call(&mut s, &json!({"cmd":"add_image","data_base64":svg}));
    let asset = image["asset"].clone();
    let section = first_section(&mut s);
    let picture = json!({"id":"pic","content":{"type":"image","asset":asset,"alt":"Logo"}});
    let r = insert(&mut s, &section, 0, picture);
    assert_eq!(kind(&r), "edited", "{r}");

    let empty = call(&mut s, &json!({"cmd":"keep_version","name":"  "}));
    assert_eq!(kind(&empty), "error");
    let r = call(&mut s, &json!({"cmd":"keep_version","name":"To the board"}));
    assert_eq!(
        versions(&r),
        [("named".into(), "To the board".into())],
        "{r}"
    );
    assert_eq!(r["state"]["dirty"], true);
    let first = r["versions"][0]["id"].clone();

    set_text(&mut s, "b1", "The LCR was 118% in June.");
    for id in ["b2", "pic"] {
        let gone =
            json!({"cmd":"edit","label":"Delete","commands":[{"op":"remove_block","block":id}]});
        assert_eq!(kind(&call(&mut s, &gone)), "edited");
    }
    type_text(&mut s, "b3", "New here.");
    let cell = json!({"cmd":"calc_set_cell","sheet":"Sheet1","row":2,"col":3,"input":"=1+1"});
    let r = call(&mut s, &cell);
    assert_ne!(kind(&r), "error", "{r}");
    // In the file, with the picture that only the version shows.
    let file = dir.path().join("Plan.dgd");
    s.host_mut().save.push_back(file.clone());
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    let mut s = session_in(dir.path());
    s.host_mut().open.push_back(file);
    call(&mut s, &json!({"cmd":"open_document"}));
    assert_eq!(versions(&call(&mut s, &list)).len(), 1);

    let r = call(&mut s, &json!({"cmd":"compare_versions","from":first}));
    assert_eq!(kind(&r), "compared", "{r}");
    let kinds = r["changes"].as_array().unwrap().iter();
    let mut kinds: Vec<_> = kinds
        .map(|c| {
            format!(
                "{} {}",
                c["kind"].as_str().unwrap(),
                c["what"].as_str().unwrap()
            )
        })
        .collect();
    kinds.sort();
    assert_eq!(
        kinds,
        [
            "added Paragraph",
            "changed Paragraph",
            "removed Paragraph",
            "removed Picture"
        ]
    );
    let changed = r["changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == "changed");
    assert_eq!(
        changed.unwrap()["text"],
        json!([{"fate":"same","text":"The LCR was "},{"fate":"removed","text":"112"},
               {"fate":"added","text":"118"},{"fate":"same","text":"% in June."}])
    );
    assert_eq!(
        (&r["cells"], &r["more_cells"], &r["theme"]),
        (
            &json!([{"cell":"Sheet1!C2","before":"","after":"2 (=1+1)"}]),
            &json!(0),
            &json!(false)
        )
    );

    let back = call(&mut s, &json!({"cmd":"restore_version","id":first}));
    assert_eq!(kind(&back), "document", "{back}");
    let text = back["document"].to_string();
    assert!(text.contains("112%") && text.contains("Leaves soon") && !text.contains("New here"));
    let state = &back["state"];
    assert_eq!(
        (&state["file_name"], &state["dirty"]),
        (&json!("Plan.dgd"), &json!(true))
    );
    // What was open before is a version now, and it can be gone back to.
    let r = call(&mut s, &list);
    assert_eq!(versions(&r)[0], ("before".into(), String::new()));
    let same = json!({"cmd":"compare_versions","from":first});
    let same = call(&mut s, &same);
    assert_eq!((&same["changes"], &same["cells"]), (&json!([]), &json!([])));
    let back = call(
        &mut s,
        &json!({"cmd":"restore_version","id":r["versions"][0]["id"]}),
    );
    assert!(back["document"].to_string().contains("New here"));

    // Deleted: out of the file, its picture too.
    let r = call(&mut s, &json!({"cmd":"drop_versions","id":first}));
    assert!(!versions(&r).iter().any(|v| v.0 == "named"));
    assert_eq!(
        kind(&call(&mut s, &json!({"cmd":"restore_version","id":first}))),
        "error"
    );
    assert_eq!(versions(&call(&mut s, &json!({"cmd":"drop_versions"}))), []);
    call(&mut s, &json!({"cmd":"save"}));
    let bytes = std::fs::read(dir.path().join("Plan.dgd")).unwrap();
    for part in [&b"versions"[..], &b"assets/"[..]] {
        assert!(!bytes.windows(part.len()).any(|w| w == part));
    }
}

#[test]
fn saves_keep_a_version_by_the_hour_when_asked() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session_in(dir.path());
    s.host_mut().save.push_back(dir.path().join("Plan.dgd"));
    type_text(&mut s, "b1", "One");
    call(&mut s, &json!({"cmd":"save"}));
    let list = json!({"cmd":"versions"});
    assert!(
        versions(&call(&mut s, &list)).is_empty(),
        "off until turned on"
    );
    let on = json!({"cmd":"set_writing_settings","keep_versions":true});
    assert_eq!(call(&mut s, &on)["keep_versions"], true);
    // Nothing changed: nothing kept.
    call(&mut s, &json!({"cmd":"save"}));
    assert!(versions(&call(&mut s, &list)).is_empty());
    for n in 0..5 {
        set_text(&mut s, "b1", &format!("Text {n}"));
        call(&mut s, &json!({"cmd":"save"}));
    }
    let r = call(&mut s, &list);
    // Two if the clock struck in between.
    assert!((1..=2).contains(&versions(&r).len()), "{r}");
    let newest = json!({"cmd":"compare_versions","from":r["versions"][0]["id"]});
    assert_eq!(call(&mut s, &newest)["changes"], json!([]));
}

fn go_to(s: &mut Session<FakeHost>, id: &Value) -> Value {
    let r = call(s, &json!({"cmd":"switch_document","id":id}));
    assert_eq!(kind(&r), "document", "{r}");
    r
}

/// A file with several documents (Phase MD): each with its text, undo steps
/// and versions, all with the same tables.
#[test]
fn a_file_holds_several_documents() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session_in(dir.path());
    let ok = |r: Value| {
        assert_ne!(kind(&r), "error", "{r}");
        r
    };
    for (row, value) in [(1, "Branch"), (2, "Dhaka")] {
        let cell = json!({"cmd":"calc_set_cell","sheet":"Sheet1","row":row,"col":1,"input":value});
        ok(call(&mut s, &cell));
    }
    ok(call(
        &mut s,
        &json!({"cmd":"calc_create_table","sheet":"Sheet1","range":{"top":1,"left":1,"bottom":2,"right":1},"name":"Sales","header":true}),
    ));
    let table = |id: &str| json!({"id":id,"content":{"type":"table","table":"Sales"}});
    let first = call(&mut s, &json!({"cmd":"state"}))["document"].clone();
    type_text(&mut s, "b1", "Quarterly text");
    let section = first_section(&mut s);
    ok(insert(&mut s, &section, 0, table("t1")));

    let add = json!({"cmd":"add_document","title":"Monthly","group":"Monthly report"});
    let r = ok(call(&mut s, &add));
    let second = r["state"]["document"].clone();
    assert_eq!(
        (&r["state"]["title"], &r["state"]["documents"]),
        (&json!("Monthly"), &json!(2))
    );
    // Its text has no steps yet: undo would take the document away again.
    assert_eq!(r["state"]["undo_label"], "Add document Monthly");
    // The same block ids do no harm in another document.
    type_text(&mut s, "b1", "Monthly text");
    let section = first_section(&mut s);
    ok(insert(&mut s, &section, 0, table("t1")));
    ok(call(&mut s, &json!({"cmd":"keep_version","name":"Sent"})));

    // Each has its own undo steps, and a rename in Calc is followed by both.
    let rename = json!({"cmd":"calc_rename_table","table":"Sales","name":"Income"});
    ok(call(&mut s, &rename));
    let text = |v: &Value| v["document"].to_string();
    let r = go_to(&mut s, &first);
    assert!(text(&r).contains("Quarterly text") && text(&r).contains("Income"));
    assert_eq!(
        (&r["state"]["broken"], &r["state"]["can_undo"]),
        (&json!([]), &json!(true))
    );
    let versions_here = call(&mut s, &json!({"cmd":"versions"}));
    assert_eq!(versions(&versions_here), []);
    // The rename is a step of the other document's too: undone from here, it
    // is undone in both.
    let r = ok(call(&mut s, &json!({"cmd":"calc_undo"})));
    assert!(text(&r).contains("Sales") && !text(&r).contains("Income"));
    let r = go_to(&mut s, &second);
    assert!(text(&r).contains("Sales") && !text(&r).contains("Income"));
    ok(call(&mut s, &json!({"cmd":"calc_redo"})));
    let r = go_to(&mut s, &first);
    assert!(text(&r).contains("Income"));
    // An older text comes back with the table's new name.
    let gone =
        json!({"cmd":"edit","label":"Delete","commands":[{"op":"remove_block","block":"t1"}]});
    ok(call(&mut s, &gone));
    go_to(&mut s, &second);
    ok(call(&mut s, &json!({"cmd":"calc_undo"})));
    go_to(&mut s, &first);
    let r = ok(call(&mut s, &json!({"cmd":"undo"})));
    assert!(
        text(&r).contains("Sales") && !text(&r).contains("Income"),
        "{r}"
    );
    go_to(&mut s, &second);
    ok(call(&mut s, &json!({"cmd":"calc_redo"})));
    let r = go_to(&mut s, &first);
    assert!(text(&r).contains("Income"));
    let used = ok(call(
        &mut s,
        &json!({"cmd":"calc_referenced_by","table":"Income"}),
    ));
    assert!(used.to_string().contains("of Monthly"), "{used}");

    // All of it is in the file, open where it was left.
    let file = dir.path().join("Reports.dgd");
    s.host_mut().save.push_back(file.clone());
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    let mut s = session_in(dir.path());
    s.host_mut().open.push_back(file);
    let r = call(&mut s, &json!({"cmd":"open_document"}));
    assert_eq!(r["state"]["document"], first, "{r}");
    let r = go_to(&mut s, &second);
    assert_eq!(r["state"]["dirty"], false, "looking changes nothing");
    let list = call(&mut s, &json!({"cmd":"documents"}));
    assert_eq!(
        list["groups"],
        json!([
            {"name":"Documents","documents":[{"id":first,"name":"Untitled report","open":false}]},
            {"name":"Monthly report","documents":[{"id":second,"name":"Monthly","open":true}]}
        ])
    );

    // Going back changes this document's text and nothing of the others.
    set_text(&mut s, "b1", "Changed");
    let kept = call(&mut s, &json!({"cmd":"versions"}));
    let back = json!({"cmd":"restore_version","id":kept["versions"][0]["id"]});
    let r = ok(call(&mut s, &back));
    assert!(text(&r).contains("Monthly text"));
    assert_eq!(r["state"]["documents"], 2);
    let tables = call(&mut s, &json!({"cmd":"calc_overview"}));
    assert!(tables.to_string().contains("Income"), "{tables}");
    let r = go_to(&mut s, &first);
    assert!(text(&r).contains("Quarterly text"));
}

/// The Documents panel (Phase MD): documents are copied, named, moved and
/// deleted, and a delete is taken back with all that was the document's.
#[test]
fn documents_are_arranged_deleted_and_brought_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session_in(dir.path());
    let ok = |r: Value| {
        assert_ne!(kind(&r), "error", "{r}");
        r
    };
    /// Each group with its documents, the open one with a star.
    fn shape(s: &mut Session<FakeHost>) -> String {
        let r = call(s, &json!({"cmd":"documents"}));
        let group = |g: &Value| {
            let documents = g["documents"].as_array().unwrap().iter();
            let names = documents.map(|d| {
                let star = if d["open"] == true { "*" } else { "" };
                format!("{}{star}", d["name"].as_str().unwrap())
            });
            let names: Vec<String> = names.collect();
            format!("{}: {}", g["name"].as_str().unwrap(), names.join(", "))
        };
        let groups: Vec<String> = r["groups"].as_array().unwrap().iter().map(group).collect();
        groups.join("; ")
    }
    type_text(&mut s, "b1", "First text");
    let first = call(&mut s, &json!({"cmd":"state"}))["document"].clone();
    let only = call(&mut s, &json!({"cmd":"delete_document","id":first}));
    assert!(only["message"].as_str().unwrap().contains("at least one"));
    ok(call(&mut s, &json!({"cmd":"keep_version","name":"Sent"})));

    // A copy goes after its document and opens; the versions stay.
    let r = ok(call(
        &mut s,
        &json!({"cmd":"duplicate_document","id":first}),
    ));
    let copy = r["state"]["document"].clone();
    assert!(r["document"].to_string().contains("First text"));
    assert_eq!(r["state"]["document_name"], "Untitled report (copy)");
    assert_eq!(versions(&call(&mut s, &json!({"cmd":"versions"}))), []);
    set_text(&mut s, "b1", "Copy text");
    let name = json!({"cmd":"rename_document","id":copy,"name":" October "});
    let r = ok(call(&mut s, &name));
    assert_eq!(
        (kind(&r), &r["state"]["dirty"]),
        ("documents", &json!(true))
    );
    ok(call(&mut s, &json!({"cmd":"add_group","name":"Memos"})));
    ok(call(
        &mut s,
        &json!({"cmd":"move_document","id":first,"group":"memos"}),
    ));
    ok(call(
        &mut s,
        &json!({"cmd":"move_group","name":"Memos","at":0}),
    ));
    let all = "Memos: Untitled report; Documents: October*";
    assert_eq!(shape(&mut s), all);
    for bad in [
        json!({"cmd":"rename_group","name":"Memos","to":"documents"}),
        json!({"cmd":"add_group","name":" "}),
        json!({"cmd":"move_document","id":"gone","group":"Memos"}),
        json!({"cmd":"restore_deleted"}),
    ] {
        let r = call(&mut s, &bad);
        assert_eq!(kind(&r), "error", "{bad}");
        assert!(r["message"].as_str().unwrap().ends_with('.'), "{r}");
    }

    // The group goes with its document. The open one stays open.
    let r = ok(call(&mut s, &json!({"cmd":"delete_group","name":"Memos"})));
    assert_eq!((kind(&r), &r["deleted"]), ("documents", &json!("Memos")));
    assert_eq!(shape(&mut s), "Documents: October*");
    // Saved without it, and brought back with its undo steps and version.
    s.host_mut().save.push_back(dir.path().join("Reports.dgd"));
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    let r = ok(call(&mut s, &json!({"cmd":"restore_deleted"})));
    assert_eq!(r["deleted"], Value::Null);
    assert_eq!(shape(&mut s), all);
    let r = go_to(&mut s, &first);
    assert!(r["document"].to_string().contains("First text"));
    assert_eq!(r["state"]["can_undo"], true);
    let kept = call(&mut s, &json!({"cmd":"versions"}));
    assert_eq!(versions(&kept).len(), 1);
    let back = json!({"cmd":"restore_version","id":kept["versions"][0]["id"]});
    ok(call(&mut s, &back));

    // Deleting the open document opens the next.
    let r = ok(call(&mut s, &json!({"cmd":"delete_document","id":first})));
    assert_eq!((kind(&r), &r["state"]["document"]), ("document", &copy));
    assert_eq!(shape(&mut s), "Memos: ; Documents: October*");
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    ok(call(&mut s, &json!({"cmd":"restore_deleted"})));
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");

    let mut s = session_in(dir.path());
    s.host_mut().open.push_back(dir.path().join("Reports.dgd"));
    ok(call(&mut s, &json!({"cmd":"open_document"})));
    assert_eq!(shape(&mut s), all);
    go_to(&mut s, &first);
    // The one before going back is kept too.
    assert_eq!(versions(&call(&mut s, &json!({"cmd":"versions"}))).len(), 2);
}

/// A Calc step made with an edit of a document that was deleted waits for
/// the document; a rename in Calc reaches it all the same.
#[test]
fn calc_and_a_deleted_document_stay_in_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session_in(dir.path());
    let ok = |r: Value| {
        assert_ne!(kind(&r), "error", "{r}");
        r
    };
    for (row, value) in [(1, "Branch"), (2, "Dhaka")] {
        let cell = json!({"cmd":"calc_set_cell","sheet":"Sheet1","row":row,"col":1,"input":value});
        ok(call(&mut s, &cell));
    }
    let table = json!({"cmd":"calc_create_table","sheet":"Sheet1","range":{"top":1,"left":1,"bottom":2,"right":1},"name":"Sales","header":true});
    ok(call(&mut s, &table));
    let first = call(&mut s, &json!({"cmd":"state"}))["document"].clone();
    ok(call(&mut s, &json!({"cmd":"add_document","title":"Memo"})));
    let memo = call(&mut s, &json!({"cmd":"state"}))["document"].clone();
    let section = first_section(&mut s);
    let block = json!({"id":"t1","content":{"type":"table","table":"Sales"}});
    ok(insert(&mut s, &section, 0, block));
    // A step of both.
    let rename = |to: &str| json!({"cmd":"calc_rename_table","table":to,"name":if to == "Sales" {"Income"} else {"Revenue"}});
    ok(call(&mut s, &rename("Sales")));
    ok(call(&mut s, &json!({"cmd":"delete_document","id":memo})));
    let r = call(&mut s, &json!({"cmd":"calc_undo"}));
    assert!(
        r["message"].as_str().unwrap().contains("bring it back"),
        "{r}"
    );
    ok(call(&mut s, &rename("Income")));
    ok(call(&mut s, &json!({"cmd":"restore_deleted"})));
    let r = go_to(&mut s, &memo);
    assert!(r["document"].to_string().contains("Revenue"));
    ok(call(&mut s, &json!({"cmd":"calc_undo"})));
    let r = ok(call(&mut s, &json!({"cmd":"calc_undo"})));
    assert!(!r.to_string().contains("Revenue"), "{r}");
    let r = call(&mut s, &json!({"cmd":"document"}));
    assert!(r["document"].to_string().contains("Sales"), "{r}");
    go_to(&mut s, &first);
}

/// Saving keeps a version of each document that was edited.
#[test]
fn a_save_keeps_a_version_of_each_edited_document() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session_in(dir.path());
    let on = json!({"cmd":"set_writing_settings","keep_versions":true});
    call(&mut s, &on);
    let mut ids = vec![call(&mut s, &json!({"cmd":"state"}))["document"].clone()];
    type_text(&mut s, "b1", "One");
    for title in ["Two", "Three"] {
        let r = call(&mut s, &json!({"cmd":"add_document","title":title}));
        ids.push(r["state"]["document"].clone());
    }
    s.host_mut().save.push_back(dir.path().join("Reports.dgd"));
    let count = |s: &mut Session<FakeHost>, id: &Value| {
        go_to(s, id);
        versions(&call(s, &json!({"cmd":"versions"}))).len()
    };
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    assert!(ids.iter().all(|id| count(&mut s, id) == 1));
    let r = call(&mut s, &json!({"cmd":"drop_versions"}));
    assert_eq!(versions(&r), []);
    assert_eq!(count(&mut s, &ids[0]), 1, "only the open document's went");
    // Not one of a document that nobody touched.
    set_text(&mut s, "b1", "One more");
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    assert_eq!(count(&mut s, &ids[2]), 0);
}

/// A template's pivot tables are first worked out without the data engine:
/// a refresh with it gives the same (Phase 12).
#[test]
fn a_refresh_gives_the_pivots_of_a_template_again() {
    let pivot = |more: Value| {
        let mut p = json!({ "from": "Sales", "rows": ["Region", "Year"] });
        p.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        p
    };
    let every = json!([
        { "function": "count" },
        { "column": "Amount", "function": "sum" },
        { "column": "Amount", "function": "average" },
        { "column": "Amount", "function": "median" },
        { "column": "Amount", "function": "min" },
        { "column": "Amount", "function": "max" },
        { "column": "Branch", "function": "count_distinct" }
    ]);
    let template = json!({
        "format": "docugrid-template",
        "version": 1,
        "name": "Pivots",
        "tables": { "Sales": {
            "columns": [{ "name": "Region" }, { "name": "Branch" }, { "name": "Year" }, { "name": "Month" },
                        { "name": "Amount" }],
            "rows": [
                ["North", "A", 2026, "Jan", 10.5],
                ["North", "B", 2025, "Jan", 20],
                ["South", "C", 2026, "Feb", 5],
                ["South", "C", 2026, "Mar", null],
                ["North", "A", 2026, "Feb", 7],
                ["East", "D", 2026, "Jan", 1]
            ]
        } },
        "pivots": {
            "Plain": pivot(json!({ "values": every })),
            "Grand": pivot(json!({ "values": every, "totals": "grand" })),
            "Levels": pivot(json!({ "totals": "subtotals" })),
            "Months": pivot(json!({ "columns": ["Month"], "values": [{ "column": "Amount", "function": "sum" }] })),
            "Years": { "from": "Sales", "columns": ["Year", "Month"],
                       "filters": [{ "column": "Region", "keep": ["North", "South"] }] }
        },
        "document": { "sections": [{ "master_page": "report-body", "blocks": [] }] }
    });
    let (report, built) = docugrid_core::template::check(
        template.to_string().as_bytes(),
        &mut |_| Err("none".into()),
    );
    let mut s = session();
    s.start_from_template(built.unwrap_or_else(|| panic!("{}", report.to_text())))
        .unwrap();
    let tables = ["Plain", "Grand", "Levels", "Months", "Years"];
    let shown = |s: &mut Session<FakeHost>| {
        tables.map(|t| {
            let ask = json!({"cmd":"calc_cells","sheet":t,"top":1,"left":1,"rows":12,"cols":10});
            let r = call(s, &ask);
            assert_eq!(kind(&r), "calc_cells", "{r}");
            let rows = r["cells"].as_array().unwrap().iter();
            let text = |c: &Value| c["text"].as_str().unwrap().to_owned();
            rows.map(|row| {
                row.as_array()
                    .unwrap()
                    .iter()
                    .map(text)
                    .collect::<Vec<_>>()
                    .join("|")
            })
            .collect::<Vec<_>>()
        })
    };
    let first = shown(&mut s);
    let r = call(&mut s, &json!({"cmd":"refresh_all"}));
    assert_eq!(kind(&r), "state", "{r}");
    for ((table, was), now) in tables.iter().zip(first).zip(shown(&mut s)) {
        assert_eq!(was, now, "{table}");
    }
}

/// A document's own changes to the look go over the file's, which still
/// reaches the rest of it (Phase MD).
#[test]
fn a_document_changes_the_look_for_itself() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session_in(dir.path());
    let ok = |s: &mut _, request: Value| {
        let r = call(s, &request);
        assert_ne!(kind(&r), "error", "{r}");
        r
    };
    let style = |look: Value| {
        let mut style = json!({"name":"Key"});
        style
            .as_object_mut()
            .unwrap()
            .extend(look.as_object().unwrap().clone());
        style
    };
    let house = style(json!({"text":{"bold":true},"format":{"space_before_pt":12}}));
    ok(&mut s, json!({"cmd":"save_style","style":house}));
    let first = call(&mut s, &json!({"cmd":"state"}))["document"].clone();
    let r = ok(&mut s, json!({"cmd":"add_document","title":"Memo"}));
    let memo = r["state"]["document"].clone();
    assert_eq!(
        r["state"].get("own_look").or(r["state"].get("file_look")),
        None
    );

    let mut block = paragraph("p-own", json!([{"type":"text","text":"Up"}]));
    block["format"] = json!({"style":"key"});
    let section = first_section(&mut s);
    ok(
        &mut s,
        json!({"cmd":"edit","label":"Style","commands":[
        {"op":"insert_block","section":section,"index":0,"block":block}]}),
    );
    let picture = |s: &mut _| ok(s, json!({"cmd":"preview","max_pages":1}))["pages"].clone();
    let before = picture(&mut s);
    let look = json!({"body_size_pt":12,"heading_size_pt":[17,13.5,9]});
    ok(
        &mut s,
        json!({"cmd":"set_report_look","look":look,"scope":"document"}),
    );
    let own = style(json!({"text":{"color":"#112233"},"format":{"space_before_pt":12}}));
    let r = ok(
        &mut s,
        json!({"cmd":"save_style","id":"key","style":own,"scope":"document"}),
    );
    assert_eq!(
        r["state"]["own_look"],
        json!({"type":{"body_size_pt":12.0,"heading_size_pt":[null,null,9.0,null,null,null]},
            "styles":{"key":{"text":{"color":"#112233"},"not_from_file":["bold"]}}})
    );
    assert_eq!(
        r["state"]["file_look"]["styles"]["key"]["text"],
        json!({"bold":true})
    );
    assert_ne!(picture(&mut s), before);

    // The other document has the file's look, and changes it for both.
    let r = go_to(&mut s, &first);
    assert_eq!(r["state"]["type_look"]["body_size_pt"], 10.5);
    assert_eq!(r["state"]["styles"]["key"]["text"], json!({"bold":true}));
    let look = json!({"body_size_pt":11,"heading_color":"#14532D"});
    ok(&mut s, json!({"cmd":"set_report_look","look":look}));
    let house = style(json!({"text":{"bold":true,"italic":true},"format":{"space_before_pt":20}}));
    ok(&mut s, json!({"cmd":"save_style","id":"key","style":house}));
    let r = go_to(&mut s, &memo);
    let type_look = &r["state"]["type_look"];
    assert_eq!(
        (
            &type_look["body_size_pt"],
            &type_look["heading_color"],
            &type_look["heading_size_pt"][5]
        ),
        (&json!(12.0), &json!("#14532D"), &json!(9.0))
    );
    assert_eq!(
        r["state"]["styles"]["key"],
        json!({"name":"Key","kind":"paragraph","text":{"italic":true,"color":"#112233"},"format":{"space_before_pt":20}})
    );

    // The changes to the file's look came later: they are undone first, in
    // this document too, and then its own.
    for label in ["Change a style", "Report look"] {
        let r = ok(&mut s, json!({"cmd":"undo"}));
        assert_eq!(r["undone"], json!({"label":label,"changed":["look"]}));
        assert_eq!(
            r["state"]["styles"]["key"]["text"]["color"],
            json!("#112233")
        );
    }
    let r = ok(&mut s, json!({"cmd":"undo"}));
    assert_eq!(r["state"]["styles"]["key"]["text"], json!({"bold":true}));
    for _ in 0..3 {
        ok(&mut s, json!({"cmd":"redo"}));
    }

    for (refused, why) in [
        (
            json!({"cmd":"save_style","style":own,"scope":"document"}),
            "whole file",
        ),
        (
            json!({"cmd":"save_style","id":"key","style":{"name":"Other"},"scope":"document"}),
            "same name",
        ),
        (
            json!({"cmd":"save_style","id":"gone","style":own,"scope":"document"}),
            "no longer",
        ),
        (
            json!({"cmd":"set_report_look","look":{"body_size_pt":40},"scope":"document"}),
            "6 to 24",
        ),
    ] {
        let r = call(&mut s, &refused);
        assert!(r["message"].as_str().unwrap().contains(why), "{r}");
    }

    // A copy has the changes too, and so has the file when it is opened again.
    let r = ok(&mut s, json!({"cmd":"duplicate_document","id":memo}));
    let copy = r["state"]["document"].clone();
    let r = go_to(&mut s, &copy);
    assert_eq!(r["state"]["own_look"]["type"]["body_size_pt"], 12.0, "{r}");
    let path = dir.path().join("Look.dgd");
    s.host_mut().save.push_back(path.clone());
    assert_eq!(kind(&call(&mut s, &json!({"cmd":"save"}))), "saved");
    let mut s = session_in(dir.path());
    s.host_mut().open.push_back(path);
    ok(&mut s, json!({"cmd":"open_document"}));
    go_to(&mut s, &memo);

    // Back to the file's look, part by part.
    let r = ok(&mut s, json!({"cmd":"follow_file_look","style":"key"}));
    assert_eq!(r["state"]["own_look"].get("styles"), None);
    ok(
        &mut s,
        json!({"cmd":"set_document_font","font":"Noto Sans Bengali"}),
    );
    let r = ok(
        &mut s,
        json!({"cmd":"set_document_font","font":null,"scope":"document"}),
    );
    assert_eq!(r["state"]["own_look"]["type"]["font"], "Noto Sans");
    assert_eq!(r["state"]["type_look"]["font"], json!(null));
    let r = ok(&mut s, json!({"cmd":"follow_file_look"}));
    assert_eq!(
        r["state"].get("own_look").or(r["state"].get("file_look")),
        None
    );
    assert_eq!(r["state"]["type_look"]["font"], "Noto Sans Bengali");

    // Set as the file has it, a style is no change.
    let house = r["state"]["styles"]["key"].clone();
    let r = ok(
        &mut s,
        json!({"cmd":"save_style","id":"key","style":house,"scope":"document"}),
    );
    assert_eq!(r["state"].get("own_look"), None);
}

/// Gap fix 1 (rule 2): a live value tied to a cell keeps showing that cell
/// when rows or columns are inserted or deleted, in one undo step with
/// Calc, and shows as broken when its cell is deleted.
#[test]
fn live_values_follow_inserted_and_deleted_rows() {
    let mut s = session();
    for (r, v) in [(1, "100"), (2, "200")] {
        call(
            &mut s,
            &json!({"cmd":"calc_set_cell","sheet":"Sheet1","row":r,"col":1,"input":v}),
        );
    }
    call(
        &mut s,
        &json!({"cmd":"calc_define_name","name":"Second","refers_to":"Sheet1!$A$2"}),
    );
    let sec = first_section(&mut s);
    let r = insert(
        &mut s,
        &sec,
        0,
        paragraph(
            "b000000000000000000000091",
            json!([{"type":"data_pill","reference":"Sheet1!A2"},
                   {"type":"text","text":" "},
                   {"type":"data_pill","reference":"Second"},
                   {"type":"math","latex":"{{Sheet1!A2}} \\times 2"}]),
        ),
    );
    assert_eq!(kind(&r), "edited", "{r}");
    let value = |s: &mut Session<FakeHost>, reference: &str| {
        call(s, &json!({"cmd":"resolve_pills","references":[reference]}))["values"][0].clone()
    };
    let doc =
        |s: &mut Session<FakeHost>| call(s, &json!({"cmd":"document"}))["document"].to_string();

    let r = call(
        &mut s,
        &json!({"cmd":"calc_insert_rows","sheet":"Sheet1","at":1,"count":1}),
    );
    assert_eq!(kind(&r), "calc_changed", "{r}");
    let text = doc(&mut s);
    assert!(
        text.contains("\"Sheet1!A3\"") && text.contains("{{Sheet1!A3}}"),
        "{text}"
    );
    assert_eq!(value(&mut s, "Sheet1!A3"), json!("200"));
    assert_eq!(value(&mut s, "Second"), json!("200"));

    // Undo and redo take the document along.
    call(&mut s, &json!({"cmd":"calc_undo"}));
    assert!(doc(&mut s).contains("\"Sheet1!A2\""));
    call(&mut s, &json!({"cmd":"calc_redo"}));
    assert!(doc(&mut s).contains("\"Sheet1!A3\""));

    let r = call(
        &mut s,
        &json!({"cmd":"calc_insert_columns","sheet":"Sheet1","at":1,"count":2}),
    );
    assert_eq!(kind(&r), "calc_changed", "{r}");
    assert!(doc(&mut s).contains("\"Sheet1!C3\""));
    assert_eq!(value(&mut s, "Sheet1!C3"), json!("200"));

    // Its cell deleted: broken, never another cell's number.
    let r = call(
        &mut s,
        &json!({"cmd":"calc_delete_rows","sheet":"Sheet1","at":3,"count":1}),
    );
    assert_eq!(kind(&r), "calc_changed", "{r}");
    let text = doc(&mut s);
    assert!(
        !text.contains("Sheet1!C3") && text.contains("#REF!"),
        "{text}"
    );
    let state = call(&mut s, &json!({"cmd":"state"}));
    assert!(state["broken"].to_string().contains("#REF!"), "{state}");
    call(&mut s, &json!({"cmd":"calc_undo"}));
    assert!(doc(&mut s).contains("\"Sheet1!C3\""));
}

/// Gap fix 3 (rule 3): a name that isn't here is refused with the ones
/// that are, and nothing changes; a name the file already had is kept.
#[test]
fn wrong_names_are_refused_with_the_choices() {
    let mut s = session();
    call(&mut s, &json!({"cmd":"calc_add_sheet","name":"Data"}));
    call(
        &mut s,
        &json!({"cmd":"calc_set_cells","sheet":"Data","top":1,"left":1,
                "rows":[["Item","Amount"],["Cash","10"],["Loans","20"]]}),
    );
    call(
        &mut s,
        &json!({"cmd":"calc_create_table","sheet":"Data","name":"Sales",
                "range":{"top":1,"left":1,"bottom":3,"right":2},"header":true}),
    );
    let sec = first_section(&mut s);
    let blocks = |s: &mut Session<FakeHost>| {
        call(s, &json!({"cmd":"document"}))["document"]["sections"][0]["blocks"]
            .as_array()
            .map_or(0, Vec::len)
    };
    let before = blocks(&mut s);
    let refused = |s: &mut Session<FakeHost>, inlines: Value, says: &str| {
        let r = insert(s, &sec, 0, paragraph("b000000000000000000000092", inlines));
        assert_eq!(kind(&r), "error", "{r}");
        assert!(r.to_string().contains(says), "{r}");
    };
    refused(
        &mut s,
        json!([{"type":"data_pill","reference":"Deposits[Amount]"}]),
        "No table called Deposits. Tables here: Sales.",
    );
    refused(
        &mut s,
        json!([{"type":"data_pill","reference":"Sales[Nope]"}]),
        "Table Sales has no column Nope. Its columns: Item, Amount.",
    );
    refused(
        &mut s,
        json!([{"type":"data_pill","reference":"Nowhere!A1"}]),
        "No sheet called Nowhere. Sheets here: Sheet1, Data.",
    );
    refused(
        &mut s,
        json!([{"type":"cross_ref","target":"b000000000000000000000099"}]),
        "No heading, table or figure has the ID b000000000000000000000099.",
    );
    refused(
        &mut s,
        json!([{"type":"text","text":"x","marks":{"font":"Nope Font"}}]),
        "No font called Nope Font. Fonts here: ",
    );
    let r = insert(
        &mut s,
        &sec,
        0,
        json!({"id":"b000000000000000000000093","content":{"type":"table","table":"Nope"}}),
    );
    assert!(
        r.to_string()
            .contains("No table called Nope. Tables here: Sales."),
        "{r}"
    );
    assert_eq!(blocks(&mut s), before);

    let r = call(
        &mut s,
        &json!({"cmd":"set_document_font","font":"Nope Font"}),
    );
    assert_eq!(kind(&r), "error", "{r}");
    assert!(r.to_string().contains("Noto Sans"), "{r}");
    let r = call(
        &mut s,
        &json!({"cmd":"set_document_font","font":"Noto Sans Bengali"}),
    );
    assert_ne!(kind(&r), "error", "{r}");

    let r = call(
        &mut s,
        &json!({"cmd":"calc_set_cell","sheet":"Sheet1","row":1,"col":1,"input":"=SUM(Sales[Nope])"}),
    );
    assert!(
        r.to_string().contains("Table Sales has no column Nope"),
        "{r}"
    );

    // A name that breaks later stays editable.
    let ok = insert(
        &mut s,
        &sec,
        0,
        paragraph(
            "b000000000000000000000094",
            json!([{"type":"data_pill","reference":"Sales[Amount]"}]),
        ),
    );
    assert_eq!(kind(&ok), "edited", "{ok}");
    let r = call(
        &mut s,
        &json!({"cmd":"calc_delete_table","table":"Sales","keep_cells":true}),
    );
    assert_ne!(kind(&r), "error", "{r}");
    let typed = call(
        &mut s,
        &json!({"cmd":"edit","label":"Typing","commands":[{"op":"replace_block","block":
            {"id":"b000000000000000000000094","content":{"type":"paragraph","inlines":[
                {"type":"data_pill","reference":"Sales[Amount]"},{"type":"text","text":" more"}]}}}]}),
    );
    assert_eq!(kind(&typed), "edited", "{typed}");
    let split = insert(
        &mut s,
        &sec,
        1,
        paragraph(
            "b000000000000000000000095",
            json!([{"type":"data_pill","reference":"Sales[Amount]"}]),
        ),
    );
    assert_eq!(kind(&split), "edited", "{split}");
}
