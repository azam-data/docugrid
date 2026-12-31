//! One example for each command (rule 9), shown in `dgd schema`, in the
//! command reference and in the descriptions of the tools.
//!
//! They are in `examples.jsonl` beside `Cargo.toml`, one line each, as `dgd
//! run` takes them; without `cmd`, a line's fields are the tool's arguments.
//! A new command gets a line there, and one in `tests/commands.jsonl` that
//! says what its example does on the sample report.

/// A line for each command for agents, starting with `{"cmd":"its name"`.
const EXAMPLES: &str = include_str!("../examples.jsonl");

/// The example of the command called `name`.
#[must_use]
pub fn example(name: &str) -> Option<&'static str> {
    let start = format!("{{\"cmd\":\"{name}\"");
    EXAMPLES.lines().find(|line| line.starts_with(&start))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use docugrid_core::ipc::Request;

    use super::*;
    use crate::policy::{COMMANDS, Policy, policy};

    /// Rule 9: a command for agents without an example fails here.
    #[test]
    fn every_command_has_one_example_in_the_order_of_the_list() {
        let names: Vec<String> = EXAMPLES
            .lines()
            .map(|line| {
                // `file` is for dgd and the tools, not for the app.
                let mut value: serde_json::Value = serde_json::from_str(line).unwrap();
                value.as_object_mut().unwrap().remove("file");
                let request: Request = serde_json::from_value(value).unwrap();
                let name = policy(&request).0;
                assert_eq!(
                    example(name),
                    Some(line),
                    "{name} has one line, `cmd` first"
                );
                name.to_owned()
            })
            .collect();
        let agents = COMMANDS.iter();
        let agents = agents.filter(|(_, p)| !matches!(p, Policy::PeopleOnly(_)));
        let agents: Vec<&str> = agents.map(|(name, _)| *name).collect();
        for name in &agents {
            let has = names.iter().any(|n| n == name);
            assert!(
                has,
                "{name} has no example: add a line to crates/docugrid-cli/examples.jsonl"
            );
        }
        assert_eq!(names, agents);
    }
}
