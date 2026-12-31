//! `dgd`: DocuGrid for agents and scripts. See `dgd --help`.

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use docugrid_cli::{Agent, COMMANDS, Grants, Level, Policy, Server, TOOL, ToolSet, schema_json};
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
      With \"dry_run\":true a command that changes or writes something only
      says what it would do, in plain words, and does nothing.
        --read DIR    files in DIR may be opened
        --edit DIR    files in DIR may be opened, and documents saved there
        --export DIR  files in DIR may be opened, and PDF and Word exports
                      written there
  dgd mcp [--tools all|few|small] [--read DIR]... [--edit DIR]... [--export DIR]...
      A local tool server for AI agents (Model Context Protocol over
      standard input and output; no network port is opened). Each command
      agents may use is a tool, with the same folder limits as dgd run.
        --tools few   38 tools, for AI apps that take only so many: the main
                      commands, and two tools that list and run the others
        --tools small 15 tools with short texts and flat inputs, for a small
                      AI model on this PC; the others still work the same way
  dgd template list | check FILE | new FILE --out REPORT.dgd | schema
      Templates for letterheads, letters, memos and reports: list those
      beside the program, check one and explain every problem, make a
      report from one, or print the template format as a JSON Schema. See
      dgd template --help.
  dgd schema
      A JSON Schema for every command's fields, as JSON.
  dgd reference
      Every command to read, as Markdown: what it does, its fields and an
      example.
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

fn grants(args: &[String]) -> Result<Grants, String> {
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
    Ok(grants)
}

fn config() -> SessionConfig {
    SessionConfig {
        worker_exe: dgd_dataworker::client::default_worker_path()
            .ok()
            .filter(|p| p.exists()),
        render_worker_exe: docugrid_renderworker::client::default_worker_path()
            .ok()
            .filter(|p| p.exists()),
        font_dirs: font_dirs(),
        dictionaries: docugrid_core::default_dictionaries(),
        templates: docugrid_core::template::library::default_dir(),
        ..SessionConfig::default()
    }
}

/// Answers each line of standard input with at most one line of output.
fn serve(mut answer: impl FnMut(&str) -> Option<String>) -> Result<(), String> {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| format!("reading input: {e}"))?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = answer(&line) {
            writeln!(out, "{reply}").map_err(|e| format!("writing output: {e}"))?;
            out.flush().map_err(|e| format!("writing output: {e}"))?;
        }
    }
    Ok(())
}

fn run(args: &[String]) -> Result<(), String> {
    let mut agent = Agent::new(grants(args)?, config())?;
    serve(|line| Some(agent.run_line(line)))
}

/// Takes `--tools` out of the options of `dgd mcp`; the folders are left.
fn tool_set(args: &[String]) -> Result<(ToolSet, Vec<String>), String> {
    // Options come in pairs, so a folder of that name isn't taken for it.
    let Some(pair) = args.iter().step_by(2).position(|a| a == "--tools") else {
        return Ok((ToolSet::default(), args.to_vec()));
    };
    let at = 2 * pair;
    let set = args
        .get(at + 1)
        .ok_or("--tools needs all, few or small")?
        .parse()?;
    Ok((set, [&args[..at], &args[at + 2..]].concat()))
}

fn mcp(args: &[String]) -> Result<(), String> {
    let (set, folders) = tool_set(args)?;
    let grants = grants(&folders)?;
    let agent = Agent::new(grants.clone(), config())?;
    let mut server = Server::new(agent, &grants, set);
    serve(|line| server.handle(line))
}

/// Stack for the commands. Windows gives a program's main thread 1 MB, which a
/// debug build fills when it works out the state; Linux gives 8 MB.
const STACK_SIZE: usize = 8 * 1024 * 1024;

fn main() -> ExitCode {
    let work = std::thread::Builder::new()
        .name("dgd".into())
        .stack_size(STACK_SIZE)
        .spawn(command);
    match work {
        // A panic has already written why.
        Ok(thread) => thread.join().unwrap_or(ExitCode::FAILURE),
        Err(e) => {
            eprintln!("dgd: {e}");
            ExitCode::FAILURE
        }
    }
}

fn command() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("run") => run(&args[1..]),
        Some("mcp") => mcp(&args[1..]),
        Some("template") => {
            let mut out = std::io::stdout().lock();
            match docugrid_cli::template::main(&args[1..], config(), &mut out) {
                Ok(true) => Ok(()),
                Ok(false) => return ExitCode::from(1),
                Err(e) => Err(e),
            }
        }
        Some("schema") => {
            println!(
                "{}",
                serde_json::to_string_pretty(&schema_json()).unwrap_or_default()
            );
            Ok(())
        }
        Some("reference") => {
            print!("{}", docugrid_cli::reference::reference());
            Ok(())
        }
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
