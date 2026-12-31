//! `dgd reference`: every command for agents on one page (rule 9), made from
//! the same schemas and examples as the tools. `docs/command-reference.md` is
//! this text; `tests/reference.rs` fails when it is out of date.

use std::fmt::Write;

use serde_json::Value;

use crate::policy::Policy;
use crate::schema::{CommandSchema, command_schemas};

const INTRO: &str = "\
# Command reference

Made by `dgd reference` from the code; don't change it by hand. To bring it up to date:
`dgd reference > docs/command-reference.md`.

Each command has a description, its fields and an example, which is a line for `dgd run`. As a tool
of `dgd mcp` it takes the same fields without `cmd`. The examples run on the sample report of
`docs/samples/gaps-4-9-outline.jsonl`; `crates/docugrid-cli/tests/commands.jsonl` says what comes
before each and what it must do.

- Fields in **bold** are needed.
- A command that changes, opens, saves or exports also takes `dry_run`: with `true` it only says what
  it would do.
- Names and IDs come from `outline`. A name that isn't here is refused, with those that are.
- `dgd schema` gives the same as JSON Schema, with the parts of nested fields.
";

/// What the commands of a policy do, as a heading.
const KINDS: &[(&str, &str)] = &[
    ("read", "Commands that only look"),
    ("open_to_read", "Commands that check a file"),
    ("change", "Commands that change the open report"),
    ("open", "Commands that open a file"),
    ("save", "Commands that save the report"),
    ("export", "Commands that export a file"),
];

/// A field's type in a word or two.
fn kind(schema: &Value) -> String {
    let of = |list: &Value| -> Vec<String> {
        let list = list.as_array().into_iter().flatten();
        list.map(kind).filter(|k| k != "nothing").collect()
    };
    if let Some(name) = schema["$ref"].as_str() {
        return name.rsplit('/').next().unwrap_or(name).to_owned();
    }
    if schema["anyOf"].is_array() {
        return of(&schema["anyOf"]).join(" or ");
    }
    let word = |word: &str| {
        match word {
            "string" => "text",
            "integer" => "whole number",
            "boolean" => "true or false",
            "null" => "nothing",
            "object" => "fields",
            other => other,
        }
        .to_owned()
    };
    match &schema["type"] {
        Value::String(t) if t == "array" => format!("list of {}", kind(&schema["items"])),
        Value::String(t) => word(t),
        Value::Array(all) => {
            let all = all
                .iter()
                .filter_map(Value::as_str)
                .filter(|t| *t != "null");
            let all = all.map(|t| match t {
                "array" => format!("list of {}", kind(&schema["items"])),
                t => word(t),
            });
            all.collect::<Vec<_>>().join(" or ")
        }
        _ => "any value".to_owned(),
    }
}

/// The words that a named type can be, when it is only words.
fn choices(schema: &Value, defs: &Value) -> Option<Vec<String>> {
    if let Some(name) = schema["$ref"].as_str() {
        return choices(&defs[name.rsplit('/').next()?], defs);
    }
    if let Some(any) = schema["anyOf"].as_array() {
        let [one] = any
            .iter()
            .filter(|s| s["type"] != "null")
            .collect::<Vec<_>>()[..]
        else {
            return None;
        };
        return choices(one, defs);
    }
    if let Some(one) = schema["const"].as_str() {
        return Some(vec![one.to_owned()]);
    }
    if let Some(all) = schema["enum"].as_array() {
        let all = all.iter().map(|v| v.as_str().map(str::to_owned));
        return all.collect();
    }
    let all = schema["oneOf"].as_array()?.iter().map(|s| choices(s, defs));
    Some(all.collect::<Option<Vec<_>>>()?.concat())
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn section(out: &mut String, c: &CommandSchema) {
    let _ = writeln!(out, "\n### {}\n\n{}\n", c.name, one_line(&c.description));
    let schema = &c.input_schema;
    let needed = schema["required"].as_array().cloned().unwrap_or_default();
    let fields = schema["properties"].as_object().into_iter().flatten();
    // The needed ones first; `dry_run` is told once, at the top.
    let (first, then): (Vec<_>, Vec<_>) = fields
        .filter(|(name, _)| *name != crate::DRY_RUN)
        .partition(|(name, _)| needed.contains(&Value::from(name.as_str())));
    for (needed, (name, field)) in first
        .into_iter()
        .map(|f| (true, f))
        .chain(then.into_iter().map(|f| (false, f)))
    {
        let mark = if needed { "**" } else { "" };
        let kind = match choices(field, &schema["$defs"]) {
            Some(words) => format!("`{}`", words.join("`, `")),
            None => kind(field),
        };
        let _ = write!(out, "- {mark}`{name}`{mark} ({kind})");
        let told = one_line(field["description"].as_str().unwrap_or_default());
        let _ = match told.as_str() {
            "" => writeln!(out),
            told => writeln!(out, ": {told}"),
        };
    }
    if !out.ends_with("\n\n") {
        out.push('\n');
    }
    let _ = writeln!(out, "```json\n{}\n```", c.example.unwrap_or_default());
}

/// The whole reference, as Markdown.
#[must_use]
pub fn reference() -> String {
    let commands = command_schemas();
    let mut out = INTRO.to_owned();
    for (word, heading) in KINDS {
        let _ = writeln!(out, "\n## {heading}");
        for c in commands.iter().filter(|c| c.policy.word() == *word) {
            section(&mut out, c);
        }
    }
    out.push_str(
        "\n## Commands for people only\n\nAn agent or script that sends one is refused.\n\n",
    );
    for c in &commands {
        if let Policy::PeopleOnly(why) = c.policy {
            let _ = writeln!(out, "- `{}`: {}.", c.name, one_line(why));
        }
    }
    out
}
