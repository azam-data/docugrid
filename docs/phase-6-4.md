# Phase 6, part 4: `dgd mcp`, the local tool server

The second half of release must-have 1 ("agents can use the whole app").
Part 6-3 gave agents the app's commands as JSON lines. This part offers
the same commands as **tools** to AI apps that speak the Model Context
Protocol (MCP), such as Claude Desktop and Claude Code, with a JSON Schema
for every command. It runs over standard input and output: **no network
port is opened**.

## What's new

- **`dgd mcp [--read DIR]... [--edit DIR]... [--export DIR]...`** starts the
  tool server. The AI app starts it and talks to it; nothing listens on the
  network.
  - Speaks MCP protocol versions 2025-11-25, 2025-06-18, 2025-03-26 and
    2024-11-05 (JSON-RPC, one message per line).
  - **102 tools**: every command agents may use, named as in `dgd commands`
    (`state`, `edit`, `save_as`, `export_pdf`, `data_add_file`, …). The 10
    people-only commands are not offered; calling one by name is refused
    with the reason.
  - Each tool has the command's own description and an **input schema**,
    plus `"file"` for tools that open or write a file. Tools are marked
    read-only (`state`, `document`, `preview`, …) or not, and those that
    save, export or replace the open document are marked destructive, so
    AI apps can ask you before running them.
  - The server's opening message tells the agent which folders it has and
    what each allows, and the limits below.
  - A tool call runs exactly like a `dgd run` line: same folder checks,
    same refusals, same agent log. A tool call can't sneak in a different
    command (`"cmd"` in the arguments is refused).
- **`dgd schema`** prints the JSON Schema (draft 2020-12) of all 112
  commands, people-only ones included and marked. It is generated from the
  app's own `Request` type at build time (`schemars`, MIT/Apache), so it
  can't drift from what the window sends. Each command's schema carries
  only the definitions it uses.
- **Descriptions for 11 Calc commands** that had none (rename/delete sheet,
  table and name, insert/delete rows and columns, hide).
- **Tests**: every command has a schema whose references all resolve; the
  tool list matches the agent commands exactly; people-only tools,
  unknown fields, a smuggled `"cmd"`, and saving outside the folder are
  refused; the real program writes nothing to standard output but
  protocol messages.
- **Windows CI gate**: `dgd.exe mcp` completes the handshake, offers as
  many tools as there are agent commands, refuses `trust_approve_all`,
  exports a PDF through the sandboxed render worker into its `--export`
  folder, refuses a save there, and logs 2 commands.

## Limits, written down honestly

- **The tool list is large**: about 150 KB of schemas (the data-pipeline
  tools carry the full Applied Steps format). Some AI apps load every tool
  into the model's context or cap the number of tools (some at 40 or
  100). Claude Desktop and Claude Code take all 102. A way to offer only
  some tools can come later if needed.
- **One call at a time**, and a long export holds the server until it
  ends. Cancelling a call from the AI app doesn't stop it.
- **Answers are JSON as text** (the same answer `dgd run` gives). A
  preview is SVG text and can be large.
- **Use full paths** for `"file"`. A relative path is taken from wherever
  the AI app starts `dgd`, which you may not know.
- Everything in part 6-3's limits still holds: linked files and saved SQL
  views from a file stay blocked for agents; no protected files; files an
  agent saved don't open in builds before 6-3; the log can't prove who ran
  a command; SQL views an agent saves wait in the Trust Banner.

## Windows test steps (on your PC)

Download **`docugrid-phase6-4-portable-unsigned`** from the pull request's
checks and unzip it, for example to `C:\DocuGrid`. Open PowerShell in that
folder.

1. **Make folders:** `mkdir $HOME\dgd-test\work, $HOME\dgd-test\out`
2. **Talk to the server by hand** (copy all lines at once):

   ```powershell
   $out = "$HOME\dgd-test\out\tool.pdf".Replace('\','\\')
   @('{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}',
     '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"trust_approve_all"}}',
     '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"export_pdf","arguments":{"preset":"digital","file":"' + $out + '"}}}') |
     .\dgd.exe mcp --edit $HOME\dgd-test\work --export $HOME\dgd-test\out
   ```

   Expect three lines: the first lists your two folders in its
   `instructions`; the second is an error ("not offered to agents"); the
   third says `"isError":false` and `tool.pdf` appears in `dgd-test\out`.
3. **Schema:** `.\dgd.exe schema > schema.json`, then open `schema.json`.
   It lists 112 commands; `trust_approve_all` has `"agents": false`.
4. **Optional, with an AI app.** Only if you want to try it: add DocuGrid
   to the app's MCP settings. For Claude Desktop that is
   `%APPDATA%\Claude\claude_desktop_config.json`:

   ```json
   {
     "mcpServers": {
       "docugrid": {
         "command": "C:\\DocuGrid\\dgd.exe",
         "args": ["mcp", "--edit", "C:\\Users\\YOU\\dgd-test\\work",
                  "--export", "C:\\Users\\YOU\\dgd-test\\out"]
       }
     }
   }
   ```

   Restart the app and ask it to "make a one-page DocuGrid report and
   export it as a PDF". Then open the `.dgd` it saved in DocuGrid and click
   the shield: it shows the agent's commands.
5. The earlier gates still pass (test tools artifact
   `docugrid-phase6-4-windows-unsigned`), including part 6-3's `dgd run`
   steps.
