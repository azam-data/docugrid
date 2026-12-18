//! Every action the app's window can take has a `dgd` command.
//!
//! The window reaches Rust only through two Tauri commands, `app_info` and
//! `ipc`; `ipc` carries one `Request`. This test fails when:
//! - the app gains another Tauri command (agents would have no way in);
//! - a `Request` has no entry in `dgd commands`, or the other way round;
//! - the window sends a command name that `dgd` doesn't know.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use docugrid_cli::COMMANDS;

/// Reads a source file with `\n` line endings, whatever git checked out.
fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn snake(name: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            if prev_lower {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
            prev_lower = false;
        } else {
            out.push(c);
            prev_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        }
    }
    out
}

/// Variant names of `pub enum Request`, from the source.
fn request_names() -> BTreeSet<String> {
    let src = read(&root().join("crates/docugrid-core/src/ipc.rs"));
    let start = src.find("pub enum Request {").expect("Request enum");
    let body = &src[start..];
    let end = body.find("\n}\n").unwrap();
    body[..end]
        .lines()
        .filter_map(|l| {
            let rest = l.strip_prefix("    ")?;
            let first = rest.chars().next()?;
            if !first.is_ascii_uppercase() {
                return None;
            }
            let name: String = rest
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect();
            Some(snake(&name))
        })
        .collect()
}

fn listed() -> BTreeSet<String> {
    COMMANDS.iter().map(|(n, _)| (*n).to_owned()).collect()
}

#[test]
fn every_request_is_listed() {
    let requests = request_names();
    assert!(
        requests.len() > 100,
        "found only {} requests",
        requests.len()
    );
    let listed = listed();
    let missing: Vec<_> = requests.difference(&listed).collect();
    let extra: Vec<_> = listed.difference(&requests).collect();
    assert!(
        missing.is_empty(),
        "requests missing from dgd commands: {missing:?}"
    );
    assert!(
        extra.is_empty(),
        "dgd lists commands that don't exist: {extra:?}"
    );
}

#[test]
fn the_app_has_no_other_way_in() {
    let src = read(&root().join("apps/desktop/src/lib.rs"));
    let mut found = BTreeSet::new();
    let mut lines = src.lines();
    while let Some(l) = lines.next() {
        if l.trim() == "#[tauri::command]" {
            let decl = lines.next().unwrap();
            let name = decl
                .split("fn ")
                .nth(1)
                .unwrap()
                .split(['(', '<'])
                .next()
                .unwrap()
                .to_owned();
            found.insert(name);
        }
    }
    let expected: BTreeSet<String> = ["app_info", "ipc"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    assert_eq!(
        found, expected,
        "the window gained a Tauri command; give dgd a matching command and update this test"
    );
    // `app_info` is the `app_info` request too.
    assert!(listed().contains("app_info"));
}

/// The first argument of each call that sends a request.
fn sent_commands(js: &str) -> Vec<String> {
    const SENDERS: [&str; 3] = ["call(", "callInOrder(", "change("];
    let bytes = js.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < js.len() {
        let Some(sender) = SENDERS
            .iter()
            .find(|s| bytes[i..].starts_with(s.as_bytes()))
        else {
            i += 1;
            continue;
        };
        let word_start = i == 0
            || !(bytes[i - 1].is_ascii_alphanumeric()
                || bytes[i - 1] == b'_'
                || bytes[i - 1] == b'.');
        // `function change(cmd, …)` and the like are definitions.
        let defn = js[..i].trim_end().ends_with("function");
        i += sender.len();
        if !word_start || defn {
            continue;
        }
        // The argument runs to the first top-level comma or `)`.
        let mut depth = 0i32;
        let mut j = i;
        let mut quote: Option<u8> = None;
        while j < js.len() {
            let c = bytes[j];
            match quote {
                Some(q) => {
                    if c == b'\\' {
                        j += 1;
                    } else if c == q {
                        quote = None;
                    }
                }
                None => match c {
                    b'\'' | b'"' | b'`' => quote = Some(c),
                    b'(' | b'[' | b'{' => depth += 1,
                    b')' | b']' | b'}' if depth == 0 => break,
                    b')' | b']' | b'}' => depth -= 1,
                    b',' if depth == 0 => break,
                    _ => {}
                },
            }
            j += 1;
        }
        let arg = &js[i..j];
        // Every string in it is a command name (or a template for some).
        let mut k = 0;
        let ab = arg.as_bytes();
        while k < arg.len() {
            let c = ab[k];
            if c == b'\'' || c == b'"' || c == b'`' {
                let end = arg[k + 1..].find(c as char).map(|e| k + 1 + e).unwrap();
                out.push(arg[k + 1..end].to_owned());
                k = end + 1;
            } else {
                k += 1;
            }
        }
        i = j;
    }
    out
}

/// Whether a command name, or a template like `calc_${x}_${y}`, matches a
/// known command.
fn known(name: &str, listed: &BTreeSet<String>) -> bool {
    if !name.contains("${") {
        return listed.contains(name);
    }
    // Literal pieces must appear in order.
    let mut pieces = Vec::new();
    let mut rest = name;
    while let Some(start) = rest.find("${") {
        pieces.push(&rest[..start]);
        let end = rest[start..].find('}').unwrap();
        rest = &rest[start + end + 1..];
    }
    pieces.push(rest);
    listed.iter().any(|cmd| {
        let mut at = 0;
        let first_ok = cmd.starts_with(pieces[0]);
        let last_ok = cmd.ends_with(pieces[pieces.len() - 1]);
        first_ok
            && last_ok
            && pieces.iter().all(|p| match cmd[at..].find(p) {
                Some(pos) => {
                    at += pos + p.len();
                    true
                }
                None => false,
            })
    })
}

#[test]
fn every_command_the_window_sends_is_known() {
    let dir = root().join("apps/desktop/frontend/src");
    let listed = listed();
    let mut sent = BTreeSet::new();
    let mut unknown = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("js") {
            continue;
        }
        let js = read(&path);
        for name in sent_commands(&js) {
            if !known(&name, &listed) {
                unknown.push(format!(
                    "{}: {name}",
                    path.file_name().unwrap().to_string_lossy()
                ));
            }
            sent.insert(name);
        }
    }
    assert!(
        sent.len() > 60,
        "found only {} commands sent: {sent:?}",
        sent.len()
    );
    assert!(
        unknown.is_empty(),
        "the window sends commands dgd doesn't know: {unknown:?}"
    );
}

#[test]
fn template_matching_is_strict() {
    let listed: BTreeSet<String> = ["calc_insert_rows", "calc_delete_columns"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    assert!(known("calc_${a}_${b}", &listed));
    assert!(known("calc_insert_rows", &listed));
    assert!(!known("calc_move_rows", &listed));
    assert!(!known("chart_${x}", &listed));
}
