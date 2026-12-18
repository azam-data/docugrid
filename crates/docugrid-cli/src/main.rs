//! `dgd`: DocuGrid for agents and scripts. See `dgd --help`.

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use docugrid_cli::{Agent, COMMANDS, Grants, Level, Policy, TOOL};
use docugrid_core::SessionConfig;

const HELP: &str = "\
dgd: DocuGrid's commands for agents and scripts, with no window.

USAGE
  dgd run [--read DIR]... [--edit DIR]... [--export DIR]...
      Reads one JSON request per line on standard input and writes one
      JSON answer per line on standard output. Requests are the same ones
      the app's window sends, e.g. {\"cmd\":\"state\"}. Commands that open
      or write a file name it with \"file\", e.g.
      {\"cmd\":\"open_document\",\"file\":\"reports/q4.dgd\"}.
        --read DIR    files in DIR may be opened
        --edit DIR    files in DIR may be opened, and documents saved there
        --export DIR  files in DIR may be opened, and PDF and Word exports
                      written there
  dgd commands
      Lists every command as JSON: its name, what it does (read, change,
      open, save, export) and whether agents may use it.
  dgd --version
  dgd --help

Agents can't trust linked files or saved SQL views, use passphrases or
keyfiles, open windows or links, or clear the SQL change log. Each command
that changes or writes something is noted in the file's agent log, which
the app shows under the shield.
";

fn commands_json() -> String {
    let list: Vec<serde_json::Value> = COMMANDS
        .iter()
        .map(|(name, p)| {
            let mut v = serde_json::json!({
                "cmd": name,
                "does": p.word(),
                "agents": !matches!(p, Policy::PeopleOnly(_)),
                "takes_file": p.takes_file(),
                "logged": p.logged(),
            });
            if let Policy::PeopleOnly(reason) = p {
                v["why_not"] = serde_json::Value::from(*reason);
            }
            v
        })
        .collect();
    serde_json::to_string_pretty(&list).unwrap_or_default()
}

fn font_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if cfg!(windows) {
        if let Some(root) = std::env::var_os("SystemRoot") {
            dirs.push(PathBuf::from(root).join("Fonts"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(
                PathBuf::from(local)
                    .join("Microsoft")
                    .join("Windows")
                    .join("Fonts"),
            );
        }
    }
    dirs
}

fn run(args: &[String]) -> Result<(), String> {
    let mut grants = Grants::default();
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let level = match flag.as_str() {
            "--read" => Level::Read,
            "--edit" => Level::Edit,
            "--export" => Level::Export,
            other => return Err(format!("unknown option {other}; see dgd --help")),
        };
        let dir = it.next().ok_or_else(|| format!("{flag} needs a folder"))?;
        grants.add(std::path::Path::new(dir), level)?;
    }
    let config = SessionConfig {
        worker_exe: dgd_dataworker::client::default_worker_path()
            .ok()
            .filter(|p| p.exists()),
        render_worker_exe: docugrid_renderworker::client::default_worker_path()
            .ok()
            .filter(|p| p.exists()),
        font_dirs: font_dirs(),
        ..SessionConfig::default()
    };
    let mut agent = Agent::new(grants, config)?;
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| format!("reading input: {e}"))?;
        if line.trim().is_empty() {
            continue;
        }
        let answer = agent.run_line(&line);
        writeln!(out, "{answer}").map_err(|e| format!("writing output: {e}"))?;
        out.flush().map_err(|e| format!("writing output: {e}"))?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("run") => run(&args[1..]),
        Some("commands") => {
            println!("{}", commands_json());
            Ok(())
        }
        Some("--version" | "-V") => {
            println!("{TOOL}");
            Ok(())
        }
        Some("--help" | "-h") | None => {
            print!("{HELP}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command {other}; see dgd --help")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("dgd: {e}");
            ExitCode::FAILURE
        }
    }
}
