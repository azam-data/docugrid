# Phase 6 part 5a: the Help panel and the first guide pages

Part 6-5 is the guide for complete beginners, one of the three must-haves
for v1.0 (see [roadmap.md](roadmap.md)). It comes in three parts; this is
the first.

## What's new

- **Help panel.** The user guide opens inside the app, offline, in a
  panel on the right that stays open beside the work, so the steps can be
  followed as they are read.
  - `F1` opens it at the page for the panel in use (Document: typing;
    Publish: exporting a PDF; other panels: the contents until 6-5b).
  - The **?** button at the bottom of the left strip, and **Help** on every
    View tab, open it too.
  - A search box finds pages that hold every word typed.
  - Links between pages, **Back**, **Contents**, and **Next** at the foot
    of each page. Click a picture to see it bigger; `Esc` closes it, and
    then the panel.
- **The first 11 pages** (docs/guide), in plain words, one task per page:
  - *Start here:* welcome and words you will meet, the screen, your first
    report start to finish, opening and saving, protecting with a
    passphrase.
  - *Writing:* typing and formatting, fonts and Bangla/Arabic, the
    outline, sections and master pages, pictures/equations/page breaks,
    the page preview.
  - *Sharing:* exporting a PDF.
- **Pictures from the real app.** `tests/e2e/guide.spec.mjs` follows the
  guide's own steps and takes the pictures; CI keeps them as the
  `guide-screenshots` artifact. If a button is renamed or a shortcut
  changes, that test fails, so the guide cannot quietly go out of date.
- **Checks.** The guide is built into the app by
  `scripts/build-guide.mjs`: every link must reach a page, every picture
  must exist, be used, have words saying what it shows, and stay under
  250 KB (3 MB in all). The guide is drawn with DOM calls only, like the
  rest of the UI (no HTML from strings), and the source check keeps web
  addresses out of it.
- The pages are also readable on GitHub: docs/guide/README.md.

## Known limits

- Pictures are of the light theme at 1280×800; they do not follow the dark
  theme.
- The guide is in English only.
- Search matches whole words as typed (no spelling help).
- F1 in Tables & Calc, Charts and the Data Panel opens the contents until
  their pages arrive in 6-5b.
- Spelling: the app ships the Hunspell dictionaries, but the editor uses
  WebView2's own spell check, so the guide does not describe spelling yet.

## Test on Windows (about 10 minutes)

1. Unzip the portable build (artifact `docugrid-phase6-5a-portable-unsigned`)
   and start `docugrid.exe`.
2. Press `F1`. The Help panel opens on the right at *Type and format text*.
   Type in the page on the left while it is open: both work.
3. Click **Contents**, then *Your first report, start to finish*. Follow
   its six steps in the app. Each one should match what you see.
4. Type `bangla` in the search box. *Fonts, Bangla and Arabic* is listed.
   Open it and click the picture: it opens bigger. `Esc` closes it.
5. Open **Publish** and press `F1`: *Export a PDF* opens.
6. On the Document panel's **View** tab, click **Help**.
7. Click **?** on the left strip twice: the panel closes and opens.
8. Pull the network cable or turn Wi-Fi off and repeat step 2: Help works
   offline.
9. The earlier gates still pass (see phase-6-4.md).
