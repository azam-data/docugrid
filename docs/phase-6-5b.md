# Phase 6 part 5b: the guide for numbers, charts and data

The second of three parts of the beginner's guide (see
[phase-6-5a.md](phase-6-5a.md) for the Help panel itself).

## What's new

- **7 more pages** (docs/guide), 18 in all:
  - *Numbers and tables:* working with cells and formulas, making tables
    and putting them in the report, live values in sentences.
  - *Charts:* making a chart, which kind to pick, the Charts panel.
  - *Data:* bringing in data (paste, files, Calc tables, the Trust Banner,
    Send to Calc), Applied Steps, pivot tables and relationships.
- **F1 in every panel.** Tables & Calc, Charts and the Data Panel now open
  their own page.
- **Pictures.** Seven new ones, taken by the guide's own steps in
  `tests/e2e/guide.spec.mjs` (paste data, sort, pivot builder, Send to
  Calc, a SUM over the table, a named cell, the table in the report, a live
  value, the chart maker). The three 6-5a pictures that were off are taken
  again: the languages picture now shows the Arabic line, and the outline
  and preview pictures show the page from its top.

## Known limits

- The SQL Editor and the Steps Editor get one paragraph each; they are for
  people who already know SQL.
- Sheet colours, hiding rows and columns, and the Name manager are named
  but not walked through.
- The other 6-5a limits still hold (English only, light theme pictures).

## Test on Windows (about 10 minutes)

1. Unzip the portable build (artifact `docugrid-phase6-5b-portable-unsigned`)
   and start `docugrid.exe`.
2. Open **Data Panel** and press `F1`: *Bring in data* opens. Follow
   *Paste rows* with a few rows copied from Excel, then *Send the data to
   Calc*.
3. Open **Tables & Calc** and press `F1`: *Work with cells in Tables &
   Calc*. Follow *Live numbers*: name a cell, then type `=` and the name in
   a sentence.
4. Follow *Make a chart* from the table you sent.
5. In Help, search for `pivot` and follow *Summarise with a pivot table*.
6. Check the languages picture on *Fonts, Bangla and Arabic* shows all
   three lines.
7. The earlier gates still pass.
