//! Rule 7: once released, a command keeps its name and its fields. The list
//! of what was released is `released-commands.txt` beside `Cargo.toml`; the
//! rule for changing it is at its top and in `CLAUDE.md`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;

use docugrid_cli::policy::RENAMED;
use docugrid_cli::{Policy, command_schemas};
use docugrid_core::ipc::Request;
use serde_json::Value;

const RELEASED: &str = include_str!("../released-commands.txt");

/// A command as it was released: its name, required and other fields.
struct Released<'a> {
    name: &'a str,
    required: BTreeSet<&'a str>,
    optional: BTreeSet<&'a str>,
}

fn fields(text: &str) -> BTreeSet<&str> {
    text.split(',')
        .map(str::trim)
        .filter(|f| !f.is_empty())
        .collect()
}

fn released() -> Vec<Released<'static>> {
    RELEASED
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|line| {
            let (name, rest) = line.split_once(':').unwrap_or((line, ""));
            let (required, optional) = rest.split_once('|').unwrap_or((rest, ""));
            Released {
                name: name.trim(),
                required: fields(required),
                optional: fields(optional),
            }
        })
        .collect()
}

/// The line of `released-commands.txt` for a command as it is now.
fn line_of(name: &str, schema: &Value) -> String {
    let required: BTreeSet<&str> = schema["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let all: BTreeSet<&str> = schema["properties"]
        .as_object()
        .map(|p| p.keys().map(String::as_str).collect())
        .unwrap_or_default();
    let optional: Vec<&str> = all.difference(&required).copied().collect();
    let required: Vec<&str> = required.into_iter().collect();
    match (required.is_empty(), optional.is_empty()) {
        (true, true) => format!("{name}:"),
        (false, true) => format!("{name}: {}", required.join(", ")),
        (true, false) => format!("{name}: | {}", optional.join(", ")),
        (false, false) => format!("{name}: {} | {}", required.join(", "), optional.join(", ")),
    }
}

#[test]
fn released_commands_keep_their_names_and_fields() {
    let now = command_schemas();
    for old in released() {
        let name = RENAMED
            .iter()
            .find(|(was, _)| *was == old.name)
            .map_or(old.name, |(_, is)| *is);
        // The old name still reaches the command, whatever else is missing.
        let asked = format!("{{\"cmd\":\"{}\"}}", old.name);
        if let Err(e) = serde_json::from_str::<Request>(&asked) {
            assert!(
                !e.to_string().contains("unknown variant"),
                "{}: {e}",
                old.name
            );
        }
        let schema = &now
            .iter()
            .find(|c| c.name == name)
            .unwrap_or_else(|| panic!("{} is gone: keep it, or name it in RENAMED", old.name))
            .input_schema;
        let props = schema["properties"].as_object().unwrap();
        for field in old.required.iter().chain(&old.optional) {
            assert!(
                props.contains_key(*field),
                "{}: the field {field} is gone",
                old.name
            );
        }
        for field in schema["required"].as_array().into_iter().flatten() {
            let field = field.as_str().unwrap();
            assert!(
                old.required.contains(field),
                "{}: {field} is needed now, so old calls without it fail. Give it a default.",
                old.name
            );
        }
    }
}

#[test]
fn every_command_for_agents_is_in_the_list() {
    let listed: BTreeSet<&str> = released().iter().map(|r| r.name).collect();
    let missing: Vec<String> = command_schemas()
        .iter()
        .filter(|c| !matches!(c.policy, Policy::PeopleOnly(_)))
        .filter(|c| !listed.contains(c.name))
        .map(|c| line_of(c.name, &c.input_schema))
        .collect();
    assert!(
        missing.is_empty(),
        "Add these lines to released-commands.txt:\n{}",
        missing.join("\n")
    );
}

#[test]
fn each_old_name_reaches_its_new_command() {
    for (was, is) in RENAMED {
        let asked = format!("{{\"cmd\":\"{was}\"}}");
        let parsed = serde_json::from_str::<Request>(&asked);
        if let Err(e) = &parsed {
            assert!(!e.to_string().contains("unknown variant"), "{was}: {e}");
        }
        assert!(command_schemas().iter().any(|c| c.name == *is), "{is}");
    }
}
