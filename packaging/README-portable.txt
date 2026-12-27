DocuGrid - portable Windows version
===================================

No installation needed. Unzip this folder anywhere you can write to (your
Desktop, Documents or a USB stick) and double-click docugrid.exe. It runs
as a normal user; it does not need administrator rights.

Keep every file in this folder together: docugrid.exe starts its helper
programs (docugrid-dataworker.exe and docugrid-renderworker.exe) from here,
and the data helper loads duckdb.dll from here.

New to DocuGrid? Press F1 in the app, or click the ? at the bottom of the
left strip. The user guide opens beside your work, offline. The same guide
is in this folder as "DocuGrid User Guide.pdf", to print or read on its own.

Needs Windows 10 or 11 (64-bit) with Microsoft Edge WebView2, which Windows
already includes.

This build is not code-signed yet. Windows SmartScreen may say "Windows
protected your PC" the first time: click "More info", then "Run anyway",
only if you got this zip from a source you trust. To check the download,
compare its SHA-256 (PowerShell: Get-FileHash <zip>) with the .sha256 file
published next to it.

signback.exe is the command-line tool for merging signed paper scans back
into an exported PDF (see the DocuGrid user guide).

dgd.exe lets AI agents and scripts use DocuGrid without a window: one JSON
request per line in, one JSON answer per line out. It works only in the
folders you give it (--read, --edit, --export), can't unlock protected
files, trust linked files or use passphrases, and notes what it did in each
file's agent log, shown under the shield in the app. "dgd mcp" offers the
same commands as tools to AI apps that use the Model Context Protocol
(MCP), with the same limits; it opens no network port. Run "dgd --help".

Templates: the "templates" folder holds four examples (letterhead, letter,
memo, quarterly report) and TEMPLATE-GUIDE.md, which explains how to write
one, by hand or with an AI model. In the app, "From template" shows them all
and makes a new report from one; add your own by putting its folder there
(and keep a copy for the next version of DocuGrid). "dgd template check FILE" checks a template and explains
each problem; "dgd template new FILE --out REPORT.dgd" makes a report from
it. Run "dgd template --help".

Licences: DocuGrid is under the MIT licence (LICENSE.txt). The software it
is built with is listed in THIRD-PARTY-NOTICES.txt. The spellcheck
dictionaries have their own licences: dictionaries\LICENSES.txt.
