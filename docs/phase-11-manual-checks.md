# Phase 11 manual checks (Windows PC)

The checks for Phase 11 that only the owner's Windows PC can do. They run
after the phase's last session, with every CI check. Each session adds its
items here.

Get the test build: open the `main` branch's latest CI run on GitHub,
download the `docugrid-windows-unsigned` artifact, unzip it and run
`DocuGrid.exe`.

## Calc copy, cut and paste (11-1)

In Tables & Calc, type `2` in A1 and `=A1*10` in B1.

1. **Copy keeps formulas:** select A1:B1, press `Ctrl+C` (a dashed line
   should go round the cells), click A3 and press `Ctrl+V`. B3 should
   show `20`, and the formula bar should show `=A3*10` for B3.
2. **To other apps:** after the copy in item 1, paste into Notepad. It
   should show `2` and `20` with a tab between them.
3. **Cut:** select B1, press `Ctrl+X`. B1 should keep its value until you
   paste. Click D1 and press `Ctrl+V`: D1 should hold `=A1*10` (unchanged)
   and B1 should be empty. `Ctrl+Z` should put it back.
4. **Paste button:** make B1 bold, copy A1:B1 again, click A5, then
   **Home > Paste > Values only**: B5 should show `20` with no formula and
   not bold. At A6 choose **Formatting only**: B6 should turn bold and stay
   empty. At A7 choose **Transpose**: A7 and A8 should hold `2` and
   `=A7*10`. `Ctrl+Alt+V` should open the same menu.
5. **From Excel:** copy a few cells in Excel and press `Ctrl+V` in Calc.
   They should come in as text, as before.
6. **Escape:** after a copy, press `Escape`: the dashed line should go.
