# Standing rules for DocuGrid

These are the owner's standing rules, in the owner's own words (2026-12-29). Follow them in all future work.

The goal: a person, a script, or a small local AI model (about 4B, offline) can all operate the app safely.

1. One set of commands. Every action that changes a document is a named command with clear, typed inputs. The buttons, the CLI and the MCP server all call the same commands. No feature may exist only in the UI code.

2. Stable names. Every table, figure and other item that can be referred to has a fixed name or ID. Formulas and references in text use it, never a position, so they still work when things move.

3. Refuse, don't guess. If a command is unclear, or names something that doesn't exist, change nothing and return a short error that says what is wrong and lists the valid choices. Example: "No table called Deposits. Tables here: Deposit_Summary, Loans."

4. Outline first. Provide a read-only command that returns a short outline of the document: headings, tables, column names and types, a few sample values, and named figures. An agent should not need the whole document.

5. The app calculates. All numbers come from the app's formula engine. An AI model only gives commands and never works out or types a result itself.

6. Preview and undo. Every command can describe in plain words what it will do before it runs, and every command can be undone in one step.

7. Keep commands few, simple and steady. Prefer flat inputs over nested ones. Once a command is released, don't rename it or change its meaning without keeping the old form working.

8. Test without the UI. Each command has automatic tests that run it on a sample document and check the result. These tests will later grade an AI model's answers.

9. Keep one command reference, generated from the code, with a short description and one example for each command.

10. Everything works offline, and the app works fully with no AI model installed.

## How rule 7 is kept (2026-12-31)

Not the owner's words: how the code holds to rule 7.

- `crates/docugrid-cli/released-commands.txt` lists every command for agents and scripts with its
  fields; `crates/docugrid-cli/tests/steady.rs` fails when a name or field goes, or a field becomes
  needed. A new command gets its line when it is added (the test prints it); a new field is optional,
  with a default that does what the command did before.
- To rename a command, keep the old name with `#[serde(alias = "old")]` on its variant of `Request`
  and add the pair to `RENAMED` in `crates/docugrid-cli/src/policy.rs`.
- `dgd mcp --tools small` is the set for a small local AI model: few tools, short texts, flat inputs
  (`SMALL_COMMANDS` in `crates/docugrid-cli/src/mcp.rs`; `tests/mcp.rs` holds it under 16 KB).

## How rules 3, 8 and 9 are kept (2026-12-31)

Not the owner's words either.

- A new command gets a line in `crates/docugrid-cli/examples.jsonl` (its example) and one in
  `crates/docugrid-cli/tests/commands.jsonl` (what the example does to the sample report, how it is taken
  back, and what a wrong name is told). Tests fail for a command that lacks either.
- `docs/command-reference.md` is made by `dgd reference`; a test fails when it is out of date.
- A command that names one thing of the file gets its arm in `Session::check_known`
  (`crates/docugrid-core/src/known_ops.rs`), so that a wrong name is refused with those that are here.
