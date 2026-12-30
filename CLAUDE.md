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
