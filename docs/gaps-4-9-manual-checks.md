# Gaps 4 to 9: checks on the owner's PC

Run these on the Windows build. Nothing in the window has changed so far, so these
use `dgd`, beside DocuGrid in its folder.

## The outline (session 1)

1. Make a folder such as `C:\dgtest`, copy `docs/samples/gaps-4-9-outline.jsonl` into it,
   open a command prompt there and run
   `"C:\path\to\DocuGrid\dgd.exe" run --edit C:\dgtest < gaps-4-9-outline.jsonl`.
   The last four lines are the outlines. The first of them names the headings Loans,
   Dhaka and Deposits, and the tables Loans and Deposit_Summary with the type of each
   column.
2. The last line but one is refused: "No table called Deposits. Tables here:
   Deposit_Summary, Loans."
3. Open `outline-test.dgd` in DocuGrid: headings, table names, columns and values are
   those that the outline gave.
4. If you use an AI app with DocuGrid (**Let an AI agent use DocuGrid** in the guide): open
   a long report of yours with it and ask "What is in this report?". It answers from the
   outline, without reading all of the text.
