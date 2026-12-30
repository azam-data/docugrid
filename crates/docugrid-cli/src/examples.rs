//! One example for each command (rule 9), shown in `dgd schema` and in the
//! descriptions of the tools.
//!
//! Every new command gets one here; those from before 2026-12-30 follow in
//! session 7 of `docs/gaps-4-9-notes.md`.

/// Commands with a line for `dgd run` that uses them. Without `cmd`, its
/// fields are the tool's arguments.
const EXAMPLES: &[(&str, &str)] = &[("outline", r#"{"cmd":"outline","table":"Loans"}"#)];

/// The example of the command called `name`.
#[must_use]
pub fn example(name: &str) -> Option<&'static str> {
    EXAMPLES.iter().find(|(n, _)| *n == name).map(|(_, e)| *e)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use docugrid_core::ipc::Request;

    use super::*;

    #[test]
    fn every_example_is_a_request_of_its_command() {
        for (name, line) in EXAMPLES {
            let request: Request = serde_json::from_str(line).unwrap();
            assert_eq!(crate::policy::policy(&request).0, *name);
        }
    }
}
