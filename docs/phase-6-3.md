# Phase 6, part 3: `dgd`, the command-line tool for agents

The first half of release must-have 1 ("agents can use the whole app").
`dgd` runs DocuGrid with no window. It takes the same requests the app's
window sends, one JSON object per line on standard input, and writes one
JSON answer per line on standard output. Part 6-4 offers the same
commands as a local tool server (MCP) with a schema for each one ([phase-6-4.md](phase-6-4.md)).

## What's new

- **`dgd.exe`** (`crates/docugrid-cli`), shipped next to `docugrid.exe` in
  the portable zip.
  - `dgd run [--read DIR]... [--edit DIR]... [--export DIR]...` starts a
    session with a new untitled document and reads requests until input
    ends.
  - `dgd commands` lists every command as JSON: its name, what it does
    (`read`, `change`, `open`, `save`, `export`), whether it takes a
    `"file"`, whether it is logged, and, for the ten people-only ones, why
    not.
  - `dgd --help`, `dgd --version`.
- **Requests are the window's own** (`{"cmd":"state"}`,
  `{"cmd":"edit","label":"…","commands":[…]}` and so on), checked the same
  way: unknown commands and unknown fields are refused. A command that
  would open a dialog in the app names the file instead:
  `{"cmd":"open_document","file":"reports/q4.dgd"}`,
  `{"cmd":"export_pdf","preset":"digital","file":"out/q4.pdf"}`.
- **Folders, with levels.** Files are opened and written only inside the
  folders given on the command line. Paths are resolved first (links and
  `..` followed), so they can't step outside.
  - `--read DIR`: open documents, data files, pictures, PDFs and scans.
  - `--edit DIR`: also save documents (`.dgd`) there.
  - `--export DIR`: also write PDF and Word files there.
  - A plain `save` over a file from a read-only folder is refused; the
    agent must `save_as` into an `--edit` folder.
- **People-only commands are refused** (10 of 112): trusting linked
  files or saved SQL views (`trust_approve`, `trust_approve_all`);
  anything with passphrases or keyfiles (`unlock`, `protect`,
  `unprotect`, `passphrase_strength`, `generate_passphrase`); clearing
  the SQL change log; opening pop-out windows; opening links. So an agent
  can't open a protected file, and can't use linked files or saved SQL
  views from someone's file until a person approves them.
- **Agent log in the file** (`agent_log.json`, new part in the `.dgd`).
  Every command that changes, opens or writes something is noted: time
  (UTC), `dgd` version, command name, done / refused / failed, and a short
  note (an edit's label, or why it was refused). Never paths, cell values
  or document text. A save is noted before it writes, so the save itself
  is in the file. The newest 2,000 entries are kept, older ones counted.
- **The shield shows it**: "! An agent used dgd on this file: N commands
  (last …)", or "– No agent has changed this file". A new `agent_log`
  command returns the whole log.
- **Nothing written anywhere new**: `dgd` writes only the files it is told
  to, in the folders it was given. Layout and data still run in the same
  sandboxed workers as the app.
- **Parity test** (`crates/docugrid-cli/tests/parity.rs`) fails if:
  - a request has no `dgd` entry, or `dgd` lists one that doesn't exist;
  - the window sends a command `dgd` doesn't know;
  - the app gains a second way in besides its two Tauri commands.
  `policy()` matches every request with no catch-all, so a new request
  doesn't build until someone decides what agents may do with it.
- **Windows CI gate**: `dgd.exe` saves into its `--edit` folder, exports a
  PDF through the sandboxed render worker into its `--export` folder, is
  refused an export elsewhere and a trust approval, and logs 4 commands.

## Limits, written down honestly

- **Linked files and saved SQL views from a file stay blocked for agents.**
  Approval in the app lasts only for that app session, and agents can't
  approve. An agent can add its own data files (inside its folders) and
  paste data. A way for a person to approve them for agents is a 6-4
  question.
- **No protected files.** An agent can't unlock, protect or unprotect.
- **Files an agent saved don't open in builds before this part** (the new
  `agent_log.json` part is refused by older builds, as with column lines).
- **Exports and opens are logged only if the document is saved later**: the
  log lives in the file.
- **The log can't prove who ran a command.** Anyone who can run `dgd`
  writes `dgd` entries. It records what happened, it is not a signature.
- **Long jobs block**: `dgd` answers one request at a time.
- **Saved SQL views an agent makes wait in the Trust Banner** when you open
  the file in the app (agents have no "saved here" key). That's on
  purpose: you review agent-written SQL.

## Windows test steps (on your PC)

Download **`docugrid-phase6-3-portable-unsigned`** from the pull request's
checks and unzip it. Open PowerShell in the unzipped folder.

1. **Help and command list:**
   `.\dgd.exe --help` then `.\dgd.exe commands`. The list ends with
   `agent_log`; `trust_approve_all` shows `"agents": false`.
2. **Make folders:**
   `mkdir $HOME\dgd-test\work, $HOME\dgd-test\out`
3. **An agent's session** (copy all four lines at once):

   ```powershell
   @('{"cmd":"trust_approve_all"}',
     '{"cmd":"save_as","file":"' + "$HOME\dgd-test\work\agent.dgd".Replace('\','\\') + '"}',
     '{"cmd":"export_pdf","preset":"digital","file":"' + "$HOME\dgd-test\out\agent.pdf".Replace('\','\\') + '"}',
     '{"cmd":"export_pdf","preset":"digital","file":"' + "$HOME\Desktop\agent.pdf".Replace('\','\\') + '"}') |
     .\dgd.exe run --edit $HOME\dgd-test\work --export $HOME\dgd-test\out
   ```

   Expect four answers: the first an error ("for people only"), then two
   that are not errors, then an error saying the Desktop is outside the
   folders. `agent.dgd` and `agent.pdf` exist; nothing appears on the
   Desktop.
4. **See it in the app:** open `docugrid.exe`, open
   `dgd-test\work\agent.dgd`, click the shield. It shows "! An agent used
   dgd on this file: 2 commands" (the refused trust approval and the
   save).
5. The earlier gates still pass (test tools artifact
   `docugrid-phase6-3-windows-unsigned`): `hostilecheck.exe`,
   `rendercheck.exe`, `datacheck.exe`, `benchcheck.exe`.
