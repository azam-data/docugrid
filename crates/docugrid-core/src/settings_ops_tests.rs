//! Each document's own numbers, with a stand-in for the data engine that
//! knows one table and filter steps on its period.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use dgd_dataworker::duck::Cell;
use docugrid_pipeline::{Condition, Expr, Step, Value};
use serde_json::{Value as Json, json};

use super::*;
use crate::host::FileKind;
use crate::session::SessionConfig;

const SALES: [(&str, &str, i64); 4] = [
    ("Q3", "Dhaka", 10),
    ("Q3", "Khulna", 20),
    ("Q4", "Dhaka", 30),
    ("Q5", "Dhaka", 50),
];

pub(crate) struct OneFile(pub(crate) PathBuf);

impl Host for OneFile {
    fn pick_open(&mut self, _: FileKind) -> Option<PathBuf> {
        Some(self.0.clone())
    }
    fn pick_save(&mut self, kind: FileKind, suggested: &str) -> Option<PathBuf> {
        match kind {
            FileKind::Pdf | FileKind::Docx => Some(self.0.with_file_name(suggested)),
            _ => Some(self.0.clone()),
        }
    }
    fn open_link(&mut self, _: &str) -> std::result::Result<(), String> {
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct Engine {
    runs: AtomicUsize,
    pub(crate) broken: AtomicBool,
}

impl Engine {
    fn rows(&self, queries: &DataQueries, view: &Id) -> Result<Rows> {
        self.runs.fetch_add(1, Ordering::SeqCst);
        if self.broken.load(Ordering::SeqCst) {
            return Err("the data engine stopped".into());
        }
        let mut rows = SALES.to_vec();
        for step in &queries.pipeline(view).unwrap().steps {
            let Step::Filter {
                condition: Condition::Compare { right, .. },
            } = step
            else {
                continue;
            };
            match right {
                Expr::Literal {
                    value: Value::Text(period),
                } => rows.retain(|r| r.0 == period),
                Expr::Setting { name } => {
                    return Err(format!("no setting named {}", name.as_str()));
                }
                _ => {}
            }
        }
        let text = |s: &str| Cell::Text(s.into());
        Ok(Rows {
            columns: vec!["Branch".into(), "Amount".into()],
            types: vec!["VARCHAR".into(), "BIGINT".into()],
            rows: rows
                .iter()
                .map(|r| vec![text(r.1), Cell::Int(r.2)])
                .collect(),
        })
    }
}

/// A session, its data engine and the ids of what is in it.
pub(crate) struct Bench {
    pub(crate) s: Session<OneFile>,
    pub(crate) engine: Arc<Engine>,
    dir: tempfile::TempDir,
}

fn session(file: PathBuf, engine: &Arc<Engine>) -> Session<OneFile> {
    let config = SessionConfig {
        crash_guard: false,
        layout_in_app: Some(crate::layout_in_app()),
        ..SessionConfig::default()
    };
    let mut s = Session::new(OneFile(file), config).unwrap();
    let engine = Arc::clone(engine);
    s.test_engine = Some(Box::new(move |q, v| engine.rows(q, v)));
    s
}

fn period_filter(right: &Json) -> Json {
    let period = json!({"kind":"column","name":"Period"});
    json!([{"op":"filter","condition":{"kind":"compare","left":period,"op":"eq","right":right}}])
}

impl Bench {
    /// A document whose period is Q3, with the view `Now` of that period's
    /// sales in the Calc table `Sales` and a chart of them, and a Calc cell
    /// with their total.
    pub(crate) fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let engine = Arc::new(Engine::default());
        let s = session(dir.path().join("Reports.dgd"), &engine);
        let mut b = Self { s, engine, dir };
        b.ok(
            json!({"cmd":"data_paste","name":"All","text":"Period\tBranch\tAmount\nQ3\tDhaka\t10"}),
        );
        b.set("Period", "Q3");
        let steps = period_filter(&json!({"kind":"setting","name":"period"}));
        b.ok(json!({"cmd":"data_add_view","input":b.source(),"name":"Now","steps":steps}));
        let view = b.view();
        b.ok(json!({"cmd":"data_send_to_calc","pipeline":view,"table":"Sales"}));
        let total = "=SUM(Sales[Amount])&\" in \"&Settings[Period]";
        b.ok(json!({"cmd":"calc_set_cell","sheet":"Sheet1","row":1,"col":1,"input":total}));
        let spec = json!({"kind":"bar","title":"Sales","categories":["a"],"series":[{"name":"Amount","values":[1]}]});
        b.ok(json!({"cmd":"chart_save","spec":spec,"binding":
            {"table":"","view":view,"category_column":"Branch","series_columns":["Amount"]}}));
        b
    }

    pub(crate) fn call(&mut self, request: Json) -> Json {
        serde_json::from_str(&self.s.call(&request.to_string())).unwrap()
    }

    pub(crate) fn ok(&mut self, request: Json) -> Json {
        let answer = self.call(request);
        assert_ne!(answer["kind"], "error", "{answer}");
        answer
    }

    fn view_at(&self, i: usize) -> String {
        self.s.doc.queries.pipelines[i].id.to_string()
    }

    pub(crate) fn source(&self) -> String {
        self.view_at(0)
    }

    pub(crate) fn view(&self) -> String {
        self.view_at(1)
    }

    pub(crate) fn set(&mut self, name: &str, value: &str) -> Json {
        self.ok(
            json!({"cmd":"set_document_setting","name":name,"value":{"type":"text","value":value}}),
        )
    }

    fn add_document(&mut self, title: &str) -> String {
        let r = self.ok(json!({"cmd":"add_document","title":title}));
        r["state"]["document"].as_str().unwrap().to_owned()
    }

    fn open(&mut self, id: &str) -> Json {
        self.ok(json!({"cmd":"switch_document","id":id}))
    }

    fn total(&mut self) -> String {
        let r = self.ok(json!({"cmd":"resolve_pills","references":["Sheet1!A1"]}));
        r["values"][0].as_str().unwrap_or("#REF!").to_owned()
    }

    /// Writes the total in the open document.
    fn write_total(&mut self, id: &str) {
        let block = json!({"id":id,"content":{"type":"paragraph","inlines":[
            {"type":"data_pill","reference":"Sheet1!A1"}]}});
        let section = self.s.doc.document().sections[0].id.to_string();
        self.ok(json!({"cmd":"edit","label":"Insert","commands":[
            {"op":"insert_block","section":section,"index":0,"block":block}]}));
    }

    fn chart(&self) -> Vec<Option<f64>> {
        let spec = self.s.doc.charts.charts.values().next().unwrap();
        spec.series[0].values.clone()
    }

    fn runs(&self) -> usize {
        self.engine.runs.swap(0, Ordering::SeqCst)
    }
}

#[test]
fn each_document_has_its_own_numbers() {
    let mut b = Bench::new();
    assert_eq!(b.total(), "30 in Q3");
    assert_eq!(b.chart(), [Some(10.0), Some(20.0)]);

    // A new document starts with the settings of the one it is added from.
    let first = b.s.doc.package.open_id().to_string();
    b.runs();
    let second = b.add_document("Fourth quarter");
    assert_eq!((b.total().as_str(), b.runs()), ("30 in Q3", 0));
    let r = b.set("PERIOD", "Q4");
    assert_eq!(r["state"]["settings"].as_array().unwrap().len(), 1);
    assert_eq!((b.total().as_str(), b.runs()), ("30 in Q4", 1));
    assert_eq!(b.chart(), [Some(30.0)]);

    // Going from one to the other works nothing out, and shows its own.
    for (id, total, bars) in [(&first, "30 in Q3", 2), (&second, "30 in Q4", 1)] {
        let r = b.open(id);
        assert_eq!(r["state"]["broken"], json!([]));
        assert_eq!((b.total().as_str(), b.chart().len()), (total, bars));
    }
    assert_eq!(b.runs(), 0);

    // Undo is the document's own, and takes the numbers with it.
    let r = b.ok(json!({"cmd":"undo"}));
    assert_eq!(r["state"]["settings"][0]["value"]["value"], "Q3");
    assert_eq!(b.total(), "30 in Q3");
    b.ok(json!({"cmd":"redo"}));

    // All of it is in the file: no data engine is needed to read it.
    b.ok(json!({"cmd":"save"}));
    let engine = Arc::new(Engine::default());
    engine.broken.store(true, Ordering::SeqCst);
    b.s = session(b.dir.path().join("Reports.dgd"), &engine);
    b.engine = engine;
    let r = b.ok(json!({"cmd":"open_document"}));
    assert_eq!(r["state"]["broken"], json!([]));
    assert_eq!(b.total(), "30 in Q4");
    let r = b.open(&first);
    assert_eq!(
        (&r["state"]["broken"], &r["state"]["dirty"]),
        (&json!([]), &json!(false))
    );
    assert_eq!((b.total().as_str(), b.runs()), ("30 in Q3", 0));
}

#[test]
fn numbers_of_other_settings_are_never_exported() {
    let mut b = Bench::new();
    b.engine.broken.store(true, Ordering::SeqCst);
    let r = b.set("Period", "Q4");
    let broken = r["state"]["broken"].to_string();
    assert!(broken.contains("Now: the data engine stopped"), "{broken}");
    for request in [
        json!({"cmd":"export_pdf","preset":"digital","layers":false}),
        json!({"cmd":"export_docx"}),
    ] {
        assert_eq!(b.ok(request)["kind"], "export_blocked");
    }
    // Refreshing the data puts it right.
    b.engine.broken.store(false, Ordering::SeqCst);
    b.ok(json!({"cmd":"refresh_all"}));
    let r = b.ok(json!({"cmd":"state"}));
    assert_eq!(r["broken"], json!([]));
    assert_eq!(b.total(), "30 in Q4");

    // A setting that a view reads and the document hasn't is named.
    let r = b.ok(json!({"cmd":"set_document_setting","name":"Period"}));
    assert_eq!(
        r["state"]["missing_settings"].to_string().to_lowercase(),
        "[\"period\"]"
    );
    assert!(
        r["state"]["broken"]
            .to_string()
            .contains("no setting named period")
    );
    let gone = b.call(json!({"cmd":"set_document_setting","name":"Period"}));
    assert_eq!(gone["kind"], "error");
}

#[test]
fn a_refresh_works_out_every_document() {
    let mut b = Bench::new();
    let first = b.s.doc.package.open_id().to_string();
    b.add_document("Fifth quarter");
    b.set("Period", "Q5");
    b.runs();
    b.ok(json!({"cmd":"refresh_all"}));
    assert_eq!((b.runs(), b.total().as_str()), (2, "50 in Q5"));

    // One that fails keeps the numbers there were, and says which document.
    b.engine.broken.store(true, Ordering::SeqCst);
    let r = b.call(json!({"cmd":"refresh_all"}));
    let why = r["message"].as_str().unwrap();
    assert!(
        why.contains("Untitled report: Now: the data engine stopped"),
        "{why}"
    );
    assert_eq!(b.ok(json!({"cmd":"state"}))["broken"], json!([]));
    assert_eq!(b.total(), "50 in Q5");

    // New steps: the other document's rows are worked out when it is opened.
    b.engine.broken.store(false, Ordering::SeqCst);
    let mut steps = period_filter(&json!({"kind":"setting","name":"Period"}));
    let limit = json!({"op":"limit","count":10});
    steps.as_array_mut().unwrap().push(limit);
    let view = b.view();
    b.ok(json!({"cmd":"data_set_steps","pipeline":view,"steps":steps}));
    b.runs();
    b.open(&first);
    assert_eq!((b.runs(), b.total().as_str()), (1, "30 in Q3"));
}

#[test]
fn an_undo_in_calc_keeps_the_open_documents_numbers() {
    let mut b = Bench::new();
    let first = b.s.doc.package.open_id().to_string();
    let cell = json!({"cmd":"calc_set_cell","sheet":"Sheet1","row":3,"col":3,"input":"note"});
    b.ok(cell);
    b.add_document("Fourth quarter");
    b.set("Period", "Q4");
    b.ok(json!({"cmd":"calc_undo"}));
    assert_eq!((b.total().as_str(), b.chart().len()), ("30 in Q4", 1));
    b.ok(json!({"cmd":"calc_redo"}));
    assert_eq!((b.total().as_str(), b.chart().len()), ("30 in Q4", 1));
    b.open(&first);
    assert_eq!((b.total().as_str(), b.chart().len()), ("30 in Q3", 2));
}

#[test]
fn a_view_that_no_longer_reads_a_setting_is_shared() {
    let mut b = Bench::new();
    let view = b.view();
    let fixed = period_filter(&json!({"kind":"literal","value":"Q5"}));
    b.ok(json!({"cmd":"data_set_steps","pipeline":view,"steps":fixed}));
    b.ok(json!({"cmd":"refresh_all"}));
    b.runs();
    b.set("Period", "Q4");
    assert_eq!((b.runs(), b.total().as_str()), (0, "50 in Q4"));
    b.ok(json!({"cmd":"save"}));
    assert!(b.s.doc.package.part(SETTING_ROWS_PART).is_none());
}

#[test]
fn damaged_rows_are_refused() {
    let read = |json: &str| {
        let mut package = Package::new(Document::new("T").unwrap());
        package
            .set_part(SETTING_ROWS_PART, json.as_bytes().to_vec())
            .unwrap();
        SettingRows::read(&package)
    };
    let part = |rows: &str| {
        format!(
            r#"{{"main":{{"settings":[],"views":{{"v":{{"columns":["A"],"types":[],"rows":{rows}}}}}}}}}"#
        )
    };
    assert_eq!(read(&part("[[1],[null]]")).unwrap().kept.len(), 1);
    for bad in [
        part("[[1,2]]"),
        part("[[]]"),
        "[]".into(),
        r#"{"MAIN!":{}}"#.into(),
    ] {
        assert!(read(&bad).is_err(), "{bad}");
    }
}

/// Phase MD: a group's file has each document with its own numbers and look,
/// and the open document is as it was.
#[test]
fn a_group_is_exported_with_each_documents_numbers() {
    let mut b = Bench::new();
    b.write_total("total");
    let first = b.s.doc.package.open_id().to_string();
    let second = b.add_document("Khulna");
    b.write_total("total");
    b.set("Period", "Q4");
    b.ok(json!({"cmd":"rename_document","id":first,"name":"Dhaka"}));
    b.ok(json!({"cmd":"save"}));

    let group = json!({"title":"Branch pack","numbers":"run_on","cover":true,"contents":true});
    let r = b.ok(json!({"cmd":"export_pdf","preset":"digital","group":group}));
    assert_eq!(
        (&r["kind"], &r["pages"]),
        (&json!("exported"), &json!(4)),
        "{r}"
    );
    assert_eq!(r["file_name"], "Branch pack.pdf");
    let pdf = std::fs::read(b.dir.path().join("Branch pack.pdf")).unwrap();
    let text = docugrid_typeset::extract_tagged_text(&pdf).unwrap();
    let text: Vec<&str> = text.iter().map(|t| t.text.trim()).collect();
    for line in ["Branch pack", "30 in Q3", "30 in Q4"] {
        assert_eq!(
            text.iter().filter(|t| **t == line).count(),
            1,
            "{line}: {text:?}"
        );
    }
    // It is one file to sign.
    let signed = signback_core::Exported::open(&pdf).unwrap();
    assert_eq!(signed.page_count(), 4);

    let r = b.ok(json!({"cmd":"export_docx","group":{"name":"documents"}}));
    assert_eq!(r["file_name"], "Documents.docx", "{r}");

    // Nothing changed here.
    let state = b.ok(json!({"cmd":"state"}));
    assert_eq!(
        (&state["document"], &state["dirty"]),
        (&json!(second), &json!(false))
    );
    assert_eq!((b.total().as_str(), b.chart().len()), ("30 in Q4", 1));

    // What stops it is named with the document it is in.
    b.open(&first);
    b.ok(json!({"cmd":"set_document_setting","name":"Period"}));
    b.open(&second);
    let r = b.ok(json!({"cmd":"export_pdf","preset":"digital","group":{}}));
    assert_eq!(r["kind"], "export_blocked");
    let problem = r["problems"][0].as_str().unwrap();
    assert!(problem.starts_with("Dhaka: Now: no setting"), "{problem}");
    let r = b.call(json!({"cmd":"export_pdf","preset":"digital","group":{"name":"Other"}}));
    assert_eq!(r["message"], "That group is not in this file.");
    b.ok(json!({"cmd":"add_group","name":"Empty"}));
    let r = b.call(json!({"cmd":"export_docx","group":{"name":"Empty"}}));
    assert_eq!(r["message"], "There are no documents in Empty.");
}

/// Phase MD: a letter to each branch, whose rows are in the Calc table
/// `Branches`: with the period that its numbers are of, the balance as Calc
/// shows it, and an empty row in between.
fn letters() -> (Bench, Json) {
    let mut b = Bench::new();
    b.write_total("total");
    let rows = json!([
        ["Branch", "Period", "Balance (Tk)", "Due"],
        ["Dhaka", "Q4", "1250000", "46387"],
        ["", "", "", ""],
        ["Khulna: 2", "Q5", "900", "46388"]
    ]);
    b.ok(json!({"cmd":"calc_set_cells","sheet":"Sheet1","top":20,"left":1,"rows":rows}));
    for (col, format) in [(3, "thousands"), (4, "date")] {
        let range = json!({"top":21,"left":col,"bottom":23,"right":col});
        let change = json!({"type":"number_format","value":format});
        b.ok(json!({"cmd":"calc_format","sheet":"Sheet1","range":range,"change":change}));
    }
    let range = json!({"top":20,"left":1,"bottom":23,"right":4});
    b.ok(json!({"cmd":"calc_create_table","sheet":"Sheet1","range":range,"name":"Branches","header":true}));
    let r = b.ok(json!({"cmd":"mail_merge_table","table":"branches"}));
    (b, r)
}

/// The words of a PDF that was exported.
fn words_of(b: &Bench, file: &str) -> Vec<String> {
    let pdf = std::fs::read(b.dir.path().join(file)).unwrap();
    let text = docugrid_typeset::extract_tagged_text(&pdf).unwrap();
    text.iter().map(|t| t.text.trim().to_owned()).collect()
}

#[test]
fn a_mail_merge_makes_a_copy_for_each_row() {
    let (mut b, table) = letters();
    assert_eq!(table["rows"], json!(["Dhaka", "Khulna: 2"]));
    let kinds = json!([
        {"name":"Branch","fills":null,"setting":{"name":"Branch","value":{"type":"text","value":"Dhaka"}}},
        {"name":"Period","fills":"Period","setting":{"name":"Period","value":{"type":"text","value":"Q4"}}},
        {"name":"Balance (Tk)","fills":null,"setting":{"name":"Balance Tk","value":{"type":"text","value":"1,250,000"}}},
        {"name":"Due","fills":null,"setting":{"name":"Due","value":{"type":"date","value":"2026-12-31"}}}
    ]);
    assert_eq!(table["columns"], kinds);
    // The columns become settings, and the text reads them.
    for column in table["columns"].as_array().unwrap() {
        let s = &column["setting"];
        if column["fills"].is_null() {
            b.ok(json!({"cmd":"set_document_setting","name":s["name"],"value":s["value"]}));
        }
    }
    let pill = |name: &str| json!({"type":"data_pill","reference":format!("Settings[{name}]")});
    let space = json!({"type":"text","text":" / "});
    let block = json!({"id":"to","content":{"type":"paragraph","inlines":
        [pill("Branch"), space, pill("Balance Tk"), space, pill("Due")]}});
    let section = b.s.doc.document().sections[0].id.to_string();
    b.ok(json!({"cmd":"edit","label":"Insert","commands":[
        {"op":"insert_block","section":section,"index":0,"block":block}]}));
    b.ok(json!({"cmd":"save"}));

    // A file for each row, beside the one asked for; none is written over.
    let merge = json!({"table":"Branches"});
    let export = json!({"cmd":"export_pdf","preset":"digital","merge":merge});
    b.runs();
    let r = b.ok(export.clone());
    let (dhaka, khulna) = (
        "Untitled report - Dhaka.pdf",
        "Untitled report - Khulna_ 2.pdf",
    );
    assert_eq!(r["file_names"], json!([dhaka, khulna]), "{r}");
    assert_eq!(b.runs(), 2, "the open document's own numbers were kept");
    let first = words_of(&b, dhaka);
    assert!(
        first.contains(&"Dhaka / 1,250,000 / 31 December 2026".to_owned()),
        "{first:?}"
    );
    assert!(first.contains(&"30 in Q4".to_owned()), "{first:?}");
    let second = words_of(&b, khulna);
    assert!(
        second.contains(&"Khulna: 2 / 900 / 1 January 2027".to_owned()),
        "{second:?}"
    );
    assert!(second.contains(&"50 in Q5".to_owned()), "{second:?}");
    let r = b.ok(export);
    assert_eq!(r["file_names"][0], "Untitled report - Dhaka (2).pdf");
    assert!(!b.dir.path().join("Untitled report.pdf").exists());

    // Or one file with both, each with its own page numbers.
    let one = json!({"table":"Branches","name_by":"period","one_file":true});
    let r = b.ok(json!({"cmd":"export_pdf","preset":"digital","merge":one}));
    assert_eq!((&r["kind"], &r["pages"]), (&json!("exported"), &json!(2)));
    let both = words_of(&b, "Untitled report.pdf");
    for line in ["30 in Q4", "50 in Q5"] {
        assert_eq!(both.iter().filter(|t| *t == line).count(), 1, "{both:?}");
    }
    let r = b.ok(json!({"cmd":"export_docx","merge":merge}));
    assert_eq!(r["file_names"][1], "Untitled report - Khulna_ 2.docx");
    let r = b.ok(json!({"cmd":"export_docx","merge":one}));
    assert_eq!(r["file_name"], "Untitled report.docx");

    // One copy to look at.
    let r = b.ok(json!({"cmd":"preview","max_pages":1,"merge_row":{"table":"Branches","row":1}}));
    assert_eq!(r["page_count"], 1);

    // The document and its numbers are as they were.
    let state = b.ok(json!({"cmd":"state"}));
    assert_eq!(
        (&state["dirty"], &state["settings"][0]["value"]["value"]),
        (&json!(false), &json!("Q3"))
    );
    assert_eq!((b.total().as_str(), b.chart().len()), ("30 in Q3", 2));
}

#[test]
fn what_stops_a_mail_merge_names_the_row() {
    let (mut b, _) = letters();
    let merge = json!({"table":"Branches"});
    let export = json!({"cmd":"export_pdf","preset":"digital","merge":merge});

    // An error leaves nothing of the row behind.
    b.engine.broken.store(true, Ordering::SeqCst);
    let r = b.ok(export.clone());
    let problem = r["problems"][0].as_str().unwrap();
    assert!(problem.starts_with("Dhaka: Now: "), "{r}");
    assert_eq!(b.total(), "30 in Q3");
    b.engine.broken.store(false, Ordering::SeqCst);

    b.ok(json!({"cmd":"set_document_setting","name":"Due","value":{"type":"date","value":"2026-12-31"}}));
    let cell = |row: i32, col: i32, input: &str| json!({"cmd":"calc_set_cell","sheet":"Sheet1","row":row,"col":col,"input":input});
    b.ok(cell(23, 4, ""));
    b.ok(cell(21, 2, "=1/0"));
    let r = b.ok(export);
    let wrong = json!([
        "Dhaka: Period shows #DIV/0!",
        "Khulna: 2: Due is empty, and its setting holds a date"
    ]);
    assert_eq!(r["problems"], wrong);

    let message = |b: &mut Bench, extra: Json| {
        let mut request = json!({"cmd":"export_docx"});
        for (key, value) in extra.as_object().unwrap() {
            request[key] = value.clone();
        }
        b.call(request)["message"].as_str().unwrap().to_owned()
    };
    let why = message(&mut b, json!({"merge":{"table":"Nothing"}}));
    assert_eq!(why, "There is no table named Nothing in Calc.");
    let why = message(&mut b, json!({"merge":merge,"group":{}}));
    assert!(why.starts_with("A mail merge is of the open document"));
    for name in ["Due", "Period"] {
        b.ok(json!({"cmd":"set_document_setting","name":name}));
    }
    let why = message(&mut b, json!({"merge":merge}));
    assert!(why.contains("Add the columns to its settings"), "{why}");
}
