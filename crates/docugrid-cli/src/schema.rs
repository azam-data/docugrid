//! A JSON Schema for every command (part 6-4).
//!
//! Made from the app's own `Request` type, so it can't drift from what the
//! window sends: each command's schema is its variant of `Request`, without
//! the `cmd` tag, plus `"file"` for commands that open or write a file.
//! Each schema carries only the definitions it uses.

use std::collections::{BTreeMap, BTreeSet};

use docugrid_core::ipc::Request;
use serde_json::{Map, Value, json};

use crate::agent::DRY_RUN;
use crate::examples::example;
use crate::policy::{COMMANDS, Policy};

/// One command's schema and description.
#[derive(Debug, Clone)]
pub struct CommandSchema {
    /// The command's name, as sent in `cmd`.
    pub name: &'static str,
    /// What agents may do with it.
    pub policy: Policy,
    /// The command's own description, from the app's source.
    pub description: String,
    /// JSON Schema (draft 2020-12) for the command's fields, `file`
    /// included where it takes one.
    pub input_schema: Value,
    /// One line for `dgd run` that uses it, where there is one yet.
    pub example: Option<&'static str>,
}

impl CommandSchema {
    /// The description with the example, for tools.
    #[must_use]
    pub fn full_description(&self) -> String {
        self.example.map_or_else(
            || self.description.clone(),
            |e| format!("{} Example: {e}", self.description),
        )
    }
}

fn file_property(policy: Policy) -> Value {
    let text = match policy {
        Policy::Save => {
            "Full path of the .dgd file to save to, inside a folder this agent may edit. \
             Needed only when the document has never been saved; leave it out to save in place."
        }
        Policy::Export => {
            "Full path of the file to write, inside a folder this agent may export to."
        }
        _ => "Full path of the file to open, inside a folder this agent was given.",
    };
    json!({ "type": "string", "minLength": 1, "description": text })
}

/// The field that every command which does something takes.
fn dry_run_property() -> Value {
    json!({
        "type": "boolean",
        "description": "true: only say what it would do, and do nothing.",
    })
}

fn collect_refs(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                if k == "$ref" {
                    if let Some(name) = v.as_str().and_then(|r| r.strip_prefix("#/$defs/")) {
                        out.insert(name.to_owned());
                    }
                } else {
                    collect_refs(v, out);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|v| collect_refs(v, out)),
        _ => {}
    }
}

/// The definitions `schema` uses, directly or through other definitions.
fn defs_used(schema: &Value, all: &Map<String, Value>) -> Map<String, Value> {
    let mut wanted = BTreeSet::new();
    collect_refs(schema, &mut wanted);
    let mut done = BTreeMap::new();
    while let Some(name) = wanted.pop_first() {
        if done.contains_key(&name) {
            continue;
        }
        if let Some(def) = all.get(&name) {
            let mut more = BTreeSet::new();
            collect_refs(def, &mut more);
            wanted.extend(more.into_iter().filter(|n| !done.contains_key(n)));
            done.insert(name, def.clone());
        }
    }
    done.into_iter().collect()
}

/// Every command's schema, in the order of [`COMMANDS`].
///
/// # Panics
/// Never in a built tool: the parity tests check that every command has a
/// variant in the generated schema.
#[must_use]
pub fn command_schemas() -> Vec<CommandSchema> {
    let root = serde_json::to_value(schemars::schema_for!(Request)).unwrap_or(Value::Null);
    let all = root
        .get("$defs")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut variants: BTreeMap<String, Value> = BTreeMap::new();
    for v in root
        .get("oneOf")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(name) = v.pointer("/properties/cmd/const").and_then(Value::as_str) {
            variants.insert(name.to_owned(), v.clone());
        }
    }
    COMMANDS
        .iter()
        .map(|&(name, policy)| {
            let mut schema = variants
                .remove(name)
                .unwrap_or_else(|| json!({ "type": "object" }));
            let description = schema
                .as_object_mut()
                .and_then(|o| o.remove("description"))
                .and_then(|d| d.as_str().map(|s| s.replace('\n', " ")))
                .unwrap_or_default();
            if let Some(props) = schema.get_mut("properties").and_then(Value::as_object_mut) {
                props.remove("cmd");
            }
            let props = schema
                .as_object_mut()
                .map(|s| s.entry("properties").or_insert_with(|| json!({})));
            if let Some(props) = props.and_then(Value::as_object_mut) {
                if policy.takes_file() {
                    props.insert("file".to_owned(), file_property(policy));
                }
                if policy.takes_dry_run() {
                    props.insert(DRY_RUN.to_owned(), dry_run_property());
                }
            }
            if let Some(obj) = schema.as_object_mut() {
                let required: Vec<Value> = obj
                    .get("required")
                    .and_then(Value::as_array)
                    .map(|r| r.iter().filter(|v| *v != "cmd").cloned().collect())
                    .unwrap_or_default();
                if required.is_empty() {
                    obj.remove("required");
                } else {
                    obj.insert("required".to_owned(), Value::Array(required));
                }
                obj.insert("type".to_owned(), json!("object"));
                obj.insert("additionalProperties".to_owned(), json!(false));
            }
            let defs = defs_used(&schema, &all);
            if !defs.is_empty() {
                schema["$defs"] = Value::Object(defs);
            }
            CommandSchema {
                name,
                policy,
                description,
                input_schema: schema,
                example: example(name),
            }
        })
        .collect()
}

/// `dgd schema`: every command with its description and schema.
#[must_use]
pub fn schema_json() -> Value {
    let commands: Vec<Value> = command_schemas()
        .into_iter()
        .map(|c| {
            let mut v = json!({
                "cmd": c.name,
                "does": c.policy.word(),
                "agents": !matches!(c.policy, Policy::PeopleOnly(_)),
                "description": c.description,
                "input_schema": c.input_schema,
            });
            if let Some(example) = c.example {
                v["example"] = Value::from(example);
            }
            if let Policy::PeopleOnly(reason) = c.policy {
                v["why_not"] = Value::from(reason);
            }
            v
        })
        .collect();
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "tool": crate::TOOL,
        "commands": commands,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn every_command_has_its_own_schema() {
        let schemas = command_schemas();
        assert_eq!(schemas.len(), COMMANDS.len());
        for c in &schemas {
            let s = &c.input_schema;
            assert_eq!(s["type"], "object", "{}", c.name);
            assert!(s["properties"].get("cmd").is_none(), "{}", c.name);
            assert_eq!(
                s["properties"].get("file").is_some(),
                c.policy.takes_file(),
                "{}",
                c.name
            );
            assert!(!c.description.is_empty(), "{} has no description", c.name);
            // Every reference resolves inside the command's own schema.
            let mut refs = BTreeSet::new();
            collect_refs(s, &mut refs);
            for r in refs {
                assert!(s["$defs"].get(&r).is_some(), "{}: {r} missing", c.name);
            }
        }
    }

    #[test]
    fn fields_are_described() {
        let edit = command_schemas()
            .into_iter()
            .find(|c| c.name == "edit")
            .unwrap();
        let req = edit.input_schema["required"].as_array().unwrap();
        assert!(req.contains(&json!("label")) && req.contains(&json!("commands")));
        assert!(edit.input_schema["$defs"].get("Command").is_some());
    }
}
