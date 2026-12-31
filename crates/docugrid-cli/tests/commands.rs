//! Rule 8: every command for agents, without the window, on the sample report
//! of `docs/samples/gaps-4-9-outline.jsonl`. A command to come fails here
//! until it has an example and a case.
//!
//! The command run is its example (`examples.jsonl`). `commands.jsonl` beside
//! this file has a line for each:
//!
//! - `first`: what is done to the sample before it;
//! - `then`: what must be so after it: `at` a place in the answer to `ask`
//!   (or in the command's own answer) stands `is`, or `has` somewhere in it;
//!   `is: null` is nothing there;
//! - `back`: how it is taken back when that isn't `undo`: another command, or
//!   why there is nothing to take back;
//! - `refuses`: fields with a wrong name, and what the refusal says (rule 3);
//! - `needs`: the data engine, the dictionaries or the render worker, which not every machine
//!   has. On CI a case that can't run is a failure.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../../signback-core/tests/support/synth.rs"]
mod synth;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use docugrid_cli::{Agent, Grants, Level, Policy, command_schemas};
use docugrid_core::SessionConfig;
use serde_json::{Value, json};

const SAMPLE: &str = include_str!("../../../docs/samples/gaps-4-9-outline.jsonl");
const CASES: &str = include_str!("commands.jsonl");
/// The folder that the examples name.
const FOLDER: &str = r"C:\Reports\";
/// Checks the grammar.
const RENDER_WORKER: &str = "docugrid-renderworker";

/// The report and what else a command can change, as far as it can be asked.
/// `state` and what comes with it are left out: they name the undo steps.
fn all(a: &mut Agent) -> Vec<Value> {
    let asks = [
        json!({"cmd": "document"}),
        json!({"cmd": "documents"}),
        json!({"cmd": "calc_overview"}),
        json!({"cmd": "calc_cells", "sheet": "Data", "top": 1, "left": 1, "rows": 12, "cols": 12}),
        json!({"cmd": "calc_cells", "sheet": "Sheet1", "top": 1, "left": 1, "rows": 6, "cols": 6}),
        json!({"cmd": "chart_list"}),
        json!({"cmd": "chart_get", "id": "chart1"}),
        json!({"cmd": "data_state"}),
        json!({"cmd": "frames"}),
        json!({"cmd": "signback_state"}),
        json!({"cmd": "state"}),
    ];
    asks.iter()
        .map(|ask| {
            let mut said = answer(a, ask);
            let fields = said.as_object_mut().unwrap();
            let steps = ["can_undo", "can_redo", "undo_label", "redo_label"];
            let calc = ["calc_undo_label", "calc_redo_label"];
            // A deleted document that came back by undo has no name there.
            for field in steps
                .iter()
                .chain(&calc)
                .chain(&["dirty", "state", "deleted"])
            {
                fields.remove(*field);
            }
            said
        })
        .collect()
}

fn answer(a: &mut Agent, req: &Value) -> Value {
    serde_json::from_str(&a.run_line(&req.to_string())).unwrap()
}

fn beside_the_tests(name: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let file = exe
        .parent()?
        .parent()?
        .join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    file.exists().then_some(file)
}

/// The sample report, by an agent that may do all in `dir`.
fn sample(dir: &Path) -> Agent {
    let mut grants = Grants::default();
    grants.add(dir, Level::Edit).unwrap();
    grants.add(dir, Level::Export).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let config = SessionConfig {
        layout_in_app: Some(docugrid_core::layout_in_app()),
        preview_timeout: Duration::from_secs(120),
        export_timeout: Duration::from_secs(300),
        crash_guard: false,
        worker_exe: beside_the_tests("docugrid-dataworker"),
        render_worker_exe: beside_the_tests(RENDER_WORKER),
        dictionaries: Some(root.join("dictionaries")),
        templates: Some(root.join("templates")),
        ..SessionConfig::default()
    };
    let mut a = Agent::new(grants, config).unwrap();
    for line in SAMPLE.lines() {
        let req: Value = serde_json::from_str(line).unwrap();
        if req["cmd"] != "save_as" && req["cmd"] != "outline" {
            let said = answer(&mut a, &req);
            assert_ne!(said["kind"], "error", "{req}: {said}");
        }
    }
    a
}

/// The files that the examples open.
fn files(dir: &Path, cmd: &str) {
    static SIGNED: OnceLock<Vec<u8>> = OnceLock::new();
    let signed = || {
        SIGNED.get_or_init(|| {
            let [(_, signed), ..] = synth::sample_scans();
            signed
        })
    };
    if cmd.starts_with("signback") {
        std::fs::write(dir.join("loans.pdf"), synth::exported()).unwrap();
        std::fs::write(dir.join("page1.png"), signed()).unwrap();
    } else if cmd == "insert_image" {
        std::fs::write(dir.join("logo.png"), signed()).unwrap();
    } else if cmd == "data_add_file" {
        let csv = "Branch,City\nDhaka,Dhaka\nKhulna,Khulna\n";
        std::fs::write(dir.join("branches.csv"), csv).unwrap();
    }
}

/// `req` with its file in `dir`.
fn here(req: &Value, dir: &Path) -> Value {
    let mut req = req.clone();
    if let Some(name) = req["file"].as_str().and_then(|f| f.strip_prefix(FOLDER)) {
        req["file"] = json!(dir.join(name));
    }
    req
}

fn dry(req: &Value) -> Value {
    let mut req = req.clone();
    req["dry_run"] = json!(true);
    req
}

/// What goes wrong with one case; `Err` when this machine lacks what it needs.
fn try_case(case: &Value, example: &Value, policy: Policy) -> Result<Vec<String>, String> {
    let cmd = case["cmd"].as_str().unwrap();
    if case["needs"] == "render worker" && beside_the_tests(RENDER_WORKER).is_none() {
        return Err("docugrid-renderworker isn't built".to_owned());
    }
    let dir = tempfile::tempdir().unwrap();
    files(dir.path(), cmd);
    let mut a = sample(dir.path());
    let mut wrong = Vec::new();
    let lacks = |said: &Value| {
        let why = said["message"].as_str().unwrap_or_default();
        let lacks = [
            "cannot load DuckDB",
            "data engine is not available",
            "The dictionary for this word",
        ];
        case["needs"].is_string() && lacks.iter().any(|l| why.contains(l))
    };
    for req in case["first"].as_array().into_iter().flatten() {
        let said = answer(&mut a, &here(req, dir.path()));
        if lacks(&said) {
            return Err(said["message"].to_string());
        }
        if said["kind"] == "error" {
            wrong.push(format!("first {req}: {said}"));
        }
    }
    // Steps that set the case up by being refused, such as a scan.
    for req in case["refused_first"].as_array().into_iter().flatten() {
        let said = answer(&mut a, &here(req, dir.path()));
        if said["kind"] != "error" {
            wrong.push(format!("refused_first {req} was not refused: {said}"));
        }
    }
    let req = here(example, dir.path());
    let before = all(&mut a);

    // Rule 3: a wrong name changes nothing, and the refusal says why.
    for refused in case["refuses"].as_array().into_iter().flatten() {
        let mut bad = req.clone();
        for (field, value) in refused[0].as_object().unwrap() {
            bad[field] = value.clone();
        }
        let said = answer(&mut a, &bad);
        let why = said["message"].as_str().unwrap_or_default();
        if said["kind"] != "error" || !why.contains(refused[1].as_str().unwrap()) {
            wrong.push(format!(
                "{bad} should be refused with {}: {said}",
                refused[1]
            ));
        }
        if all(&mut a) != before {
            wrong.push(format!("{bad} was refused, but changed something"));
        }
    }

    // Rule 6: it says what it would do, and does nothing yet.
    if policy.takes_dry_run() {
        let said = answer(&mut a, &dry(&req));
        if lacks(&said) {
            return Err(said["message"].to_string());
        }
        let would = said["would"].as_array();
        if would.is_none_or(Vec::is_empty) {
            wrong.push(format!("its dry run: {said}"));
        }
        if all(&mut a) != before {
            wrong.push("its dry run changed something".to_owned());
        }
    }

    let done = answer(&mut a, &req);
    if lacks(&done) {
        return Err(done["message"].to_string());
    }
    if done["kind"] == "error" {
        wrong.push(format!("{done}"));
        return Ok(wrong);
    }
    let then = case["then"].as_array().unwrap();
    if then.is_empty() {
        wrong.push("`then` says nothing".to_owned());
    }
    for t in then {
        let said = match &t["ask"] {
            Value::Null => done.clone(),
            ask => answer(&mut a, ask),
        };
        let at = t["at"].as_str().unwrap_or_default();
        let found = said.pointer(at).cloned().unwrap_or(Value::Null);
        let so = match t["has"].as_str() {
            Some(has) => found.to_string().contains(has),
            None => found == t["is"],
        };
        if !so {
            let found: String = found.to_string().chars().take(300).collect();
            wrong.push(format!("not so: {t}, but {found}"));
        }
    }
    if !policy.takes_dry_run() {
        // It only looks.
        if all(&mut a) != before {
            wrong.push("it changed something".to_owned());
        }
        return Ok(wrong);
    }

    // Rule 6: one step takes it back.
    let back = match &case["back"] {
        Value::Null => json!({"cmd": "undo"}),
        Value::String(_) => return Ok(wrong),
        other => other.clone(),
    };
    let said = answer(&mut a, &back);
    if said["kind"] == "error" {
        wrong.push(format!("{back}: {said}"));
    }
    let after = all(&mut a);
    for (was, is) in before.iter().zip(&after).filter(|(was, is)| was != is) {
        wrong.push(format!(
            "{back} doesn't take it back: {} was {was}, is {is}",
            was["kind"]
        ));
    }
    Ok(wrong)
}

#[test]
fn every_command_does_what_its_example_says() {
    let cases: Vec<Value> = CASES
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let commands: Vec<_> = command_schemas()
        .into_iter()
        .filter(|c| !matches!(c.policy, Policy::PeopleOnly(_)))
        .collect();
    let named = cases.iter().map(|c| c["cmd"].as_str().unwrap());
    let named: Vec<&str> = named.collect();
    for c in &commands {
        let how = "add a line to crates/docugrid-cli/tests/commands.jsonl";
        assert!(named.contains(&c.name), "{} has no test: {how}", c.name);
    }
    let wanted: Vec<&str> = commands.iter().map(|c| c.name).collect();
    assert_eq!(
        named, wanted,
        "one line each, in the order of `dgd commands`"
    );

    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism()
        .map_or(2, usize::from)
        .min(8);
    let work = || {
        let mut said = Vec::new();
        loop {
            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let (Some(case), Some(c)) = (cases.get(i), commands.get(i)) else {
                return said;
            };
            let example = c.example.map(|e| serde_json::from_str(e).unwrap());
            said.push((c.name, try_case(case, &example.expect(c.name), c.policy)));
        }
    };
    let said: Vec<_> = std::thread::scope(|s| {
        let all: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });

    let mut wrong = Vec::new();
    for (name, said) in said {
        match said {
            Ok(problems) => wrong.extend(problems.iter().map(|p| format!("{name}: {p}"))),
            Err(why) if std::env::var_os("CI").is_some() => wrong.push(format!("{name}: {why}")),
            Err(why) => eprintln!("not tried here: {name}: {why}"),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
