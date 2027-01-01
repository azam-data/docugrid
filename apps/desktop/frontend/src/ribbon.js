// The ribbon: one strip of tabs and command groups above every workspace.
//
// Each panel's ribbon is built once from a command list. A command either
// adopts an existing control (the element moves into the ribbon and keeps
// its id and listeners) or is a new button that runs a function or clicks
// an existing control. Nothing here talks to Rust directly: every command
// ends in the same code path the rest of the UI already uses.
//
// A tab with `context` shows only while something of that kind is selected
// (`blocktabs.js`): the event 'context-tab' says which kinds.
//
// The ribbon never scrolls. When a tab is too wide, groups give way in
// order of priority (lowest first): large buttons → small buttons with
// labels → icons only → the whole group folds into one drop-down button.
import { newComment } from './comments.js';
import { reviewStep, settle, settleCurrent } from './review.js';
import { h, $, show, placeNear, popMenu } from './dom.js';
import { on, emit, store } from './store.js';
import { editorCommands } from './editor.js';
import { calcCommands } from './calc.js';
import { pasteMenu } from './pasting.js';
import { openFind } from './find.js';
import { openGoTo } from './goto.js';
import { focusDocument, pagesRunning } from './pageedit.js';
import { editChecking, editWords, nextIssue } from './proofing.js';
import { editAutoCorrect } from './autocorrect.js';
import { savedTextMenu } from './savedtext.js';
import { openSources } from './citations.js';
import { openFontsInFile } from './fontsinfile.js';
import { openPicturesInFile } from './pictures.js';
import { openPageDesign } from './pagedesign.js';
import { openPageSetup, toggleHyphenation } from './pagesetup.js';
import { openReportLook } from './reportlook.js';
import { openSymbols } from './symbols.js';
import { openHelp, contextPage } from './help.js';
import { blockTabs } from './blocktabs.js';
import { frameTab, freePageMenu } from './frametab.js';
import { sidebarInserts, sidebarTab } from './sidebartab.js';
import { SEARCHED } from './equationmodel.js';

/** Clicks an existing control (by id, or by a CSS selector). */
function press(target) {
  const run = () => {
    const el = find(target);
    if (el && !el.disabled) el.click();
  };
  run.target = target;
  return run;
}

/** Opens a Data Panel step form, as the "+ Add a step" list does. */
function addStep(kind) {
  return () => {
    const sel = $('step-add');
    sel.value = kind;
    sel.dispatchEvent(new Event('change'));
  };
}

function focusFormula() {
  const input = $('calc-formula-display');
  input.focus();
  input.select();
}

/** The parts of an equation, for the search: each opens the equation box
 * and starts with that part. */
const equationParts = SEARCHED.map(([name, also, piece]) => ({
  label: `${name} (equation)`,
  also,
  tip: `Open the equation box and start with: ${name.toLowerCase()}`,
  start: () => editorCommands.equation(piece),
}));

/** The Header and footer button's menu, under the button. */
function headerMenu(e) {
  const r = e.currentTarget.getBoundingClientRect();
  popMenu(
    [
      ['Header of this page', () => pagesRunning.open('header'), 'Text, page number, date or a logo in the top margin. Every section on the same master page shows it.'],
      ['Footer of this page', () => pagesRunning.open('footer'), 'The same in the bottom margin'],
      null,
      ['Page setup…', () => openPageSetup(), 'How page numbers look and where they start, and another header on the first or on even pages'],
    ],
    r.left,
    r.bottom + 4,
    'Header and footer',
  );
}

// The function library's drop-downs, in Excel's order.
const FUNCTION_MENUS = [
  ['Financial', '$'],
  ['Logical', '?'],
  ['Text', 'A'],
  ['Date & Time', '◷'],
  ['Lookup & Reference', '⌕'],
  ['Math & Trig', 'θ'],
  ['More functions', '⋯'],
];

// Shared tail for every panel.
const viewTab = (extra = []) => ({
  id: 'view',
  label: 'View',
  key: 'W',
  groups: [
    ...extra,
    {
      name: 'Appearance',
      pri: 1,
      items: [
        { label: 'Light / dark', icon: '◐', also: 'theme mode', tip: 'Switch light or dark chrome (the paper stays white)', run: press('btn-theme') },
        { label: 'Fold ribbon', icon: '⌃', tip: 'Show only the tab names (Ctrl+F1)', run: () => toggleFolded() },
      ],
    },
    {
      name: 'Help',
      pri: 1,
      items: [{ label: 'Help', icon: '?', tip: 'The user guide, at the page for this panel (F1)', run: () => openHelp(contextPage()) }],
    },
  ],
});

const PANELS = {
  document: [
    {
      id: 'home',
      label: 'Home',
      key: 'H',
      groups: [
        {
          name: 'Edit',
          pri: 1,
          items: [
            { label: 'Undo', icon: '↶', tip: 'Undo (Ctrl+Z)', run: press('btn-undo'), mirror: 'btn-undo' },
            { label: 'Redo', icon: '↷', tip: 'Redo (Ctrl+Y)', run: press('btn-redo'), mirror: 'btn-redo' },
            { label: 'Paste', icon: '⎘', tip: "Choose how the next Ctrl+V comes in: with its formatting, in the report's style, text only, or as a picture (Ctrl+Alt+V)", run: (e) => pasteMenu(e && e.currentTarget) },
            { label: 'Find', icon: '⌕', tip: 'Find and replace in the whole report (Ctrl+F; Ctrl+H to replace; F3 for the next match)', run: () => openFind() },
            { label: 'Go to', icon: '➜', tip: 'Go to a page or a heading (Ctrl+G)', run: () => openGoTo() },
            { adopt: 'fmt-painter', label: 'Format painter', icon: '🖌', tip: 'Copy a look: put the cursor in text that has it, press this, then select the words to give it to, or click a paragraph. Double-click to go on until Escape.' },
          ],
        },
        {
          name: 'Font',
          pri: 3,
          rows: [
            ['fmt-style', 'fmt-styles', 'fmt-font', 'fmt-size'],
            ['fmt-bold', 'fmt-italic', 'fmt-underline', 'fmt-strike', 'fmt-superscript', 'fmt-subscript', 'fmt-color', 'fmt-highlight', 'fmt-case', 'fmt-characters', 'fmt-clear'],
          ],
        },
        {
          name: 'Paragraph',
          pri: 2,
          rows: [
            ['[data-align="start"]', '[data-align="center"]', '[data-align="end"]', '[data-align="justify"]', '[data-list="bullet"]', '[data-list="ordered"]', 'fmt-list', 'fmt-indent-less', 'fmt-indent-more', 'fmt-spacing'],
            ['fmt-dir', 'fmt-lang', 'fmt-hidden'],
          ],
        },
      ],
    },
    {
      id: 'insert',
      label: 'Insert',
      key: 'N',
      groups: [
        {
          name: 'Live content',
          pri: 4,
          items: [
            { adopt: 'ins-value', label: 'Value', icon: '=', tip: 'Insert a live value from Calc (type = in text)' },
            { adopt: 'ins-table', label: 'Table', icon: '▦', tip: 'Insert a Calc table' },
            { adopt: 'ins-new-table', label: 'New table', icon: '⊞', tip: 'Make a new table here (kept in Tables & Calc)' },
            { adopt: 'ins-chart', label: 'Chart', icon: '▥', tip: 'Insert a chart' },
            { label: 'Sparkline', icon: '∿', tip: 'Insert a small chart in the line of text, from a row or column in Calc', run: () => editorCommands.sparkline() },
          ],
        },
        {
          name: 'Equations',
          pri: 2,
          items: [
            { adopt: 'ins-eq', label: 'Equation', icon: '∑', also: 'formula maths latex', tip: 'Insert an equation on its own line: press buttons for its parts, or type LaTeX', parts: equationParts },
            { label: 'Inline eq.', icon: '$', also: 'equation formula maths latex', tip: 'Insert an equation inside the line (type $$)', run: () => editorCommands.inlineMath(), keepFocus: true },
          ],
        },
        {
          name: 'Text',
          pri: 2,
          items: [
            { label: 'Symbol', icon: 'Ω', also: 'special character', popup: true, tip: 'Put in a symbol: ৳ and other currencies, ©, arrows, Bangla and Arabic digits, spaces that never break', run: (e) => openSymbols(e) },
            {
              label: 'Saved text',
              icon: '❡',
              popup: true,
              tip: 'Put in a standard paragraph kept with this report, such as a disclaimer, or save the selected text as one',
              run: (e) => savedTextMenu(e.currentTarget),
            },
          ],
        },
        { name: 'Beside the text', pri: 2, items: sidebarInserts },
        {
          name: 'Media',
          pri: 1,
          items: [
            { adopt: 'ins-image', label: 'Image', icon: '▣', also: 'picture photo logo', tip: 'Insert an image' },
            { label: 'Logo as shapes', icon: '◈', also: 'vector svg picture image', tip: 'Insert a simple logo and redraw it as shapes, which stay sharp at any size', run: () => editorCommands.image(true) },
            { adopt: 'fmt-link', label: 'Link', icon: '🔗', tip: 'Link (Ctrl+K)' },
          ],
        },
        {
          name: 'Pages',
          pri: 3,
          items: [
            { adopt: 'ins-break', label: 'Page break', icon: '⤓', also: 'new page', tip: 'Page break (Ctrl+Enter)' },
            { label: 'Divider', icon: '―', also: 'horizontal line rule', tip: 'A line across the column, after this paragraph', run: () => editorCommands.divider(), keepFocus: true },
            { adopt: 'ins-section', label: 'Section', icon: '§', tip: 'Start a new section' },
            { label: 'Free-layout page', icon: '◫', popup: true, also: 'cover brochure canvas frame text box shape', tip: 'A page where text, pictures, charts and shapes stand where you put them: a cover, a brochure page', run: freePageMenu },
            { label: 'Header and footer', icon: '⬒', popup: true, also: 'page number logo top bottom margin', tip: 'Write what stands at the top or foot of the pages: text, page number, date or a logo (or double-click a page’s margin)', run: headerMenu },
          ],
        },
      ],
    },
    {
      id: 'layout',
      label: 'Layout',
      key: 'P',
      groups: [
        {
          name: 'Sections',
          pri: 2,
          items: [
            { adopt: 'fmt-outline', label: 'Outline', icon: '☰', tip: 'Show or hide the outline of sections and blocks' },
            { label: 'New section', icon: '§', tip: 'Add a section at the end', run: press('btn-add-section') },
          ],
        },
        {
          name: 'Blocks',
          pri: 1,
          items: [
            { label: 'Move up', icon: '↑', tip: 'Move this block up; a heading takes its content (Alt+Shift+Up)', run: () => editorCommands.moveBlock(-1), keepFocus: true },
            { label: 'Move down', icon: '↓', tip: 'Move this block down; a heading takes its content (Alt+Shift+Down)', run: () => editorCommands.moveBlock(1), keepFocus: true },
          ],
        },
        {
          name: 'Pages',
          pri: 3,
          items: [
            { label: 'Page setup', icon: '▭', also: 'margins orientation landscape portrait size a4 letter', tip: 'Paper, margins, binding, page numbers and contents lists for this section’s master page, or a new master page made from it', run: () => openPageSetup() },
            { label: 'Page design', icon: '▨', tip: 'Watermark, page background and page border for this section’s master page, or for every page of the report', run: () => openPageDesign() },
            { label: 'Page break', icon: '⤓', tip: 'Page break (Ctrl+Enter)', run: press('ins-break'), keepFocus: true },
            { label: 'Hyphenation', icon: 'a-', tip: 'Break long English words at the end of a line with a hyphen, in the whole report, or not', run: (e) => toggleHyphenation(e.currentTarget) },
          ],
        },
        {
          name: 'Look',
          pri: 3,
          items: [
            { label: 'Report look', icon: '🎨', also: 'theme design style', tip: 'Font, sizes and colours of the text and headings, and heading numbers, for the whole file or for this document alone, with ready-made looks', run: () => openReportLook() },
            { label: 'Fonts in the file', icon: 'F', also: 'keep whole fonts embed size', tip: 'How the file holds the fonts of this PC that the report uses, and whether it keeps them whole for others to write with', run: () => openFontsInFile() },
            { label: 'Pictures in the file', icon: '▣', also: 'photo image original full size compress shrink', tip: 'Whether pictures that you add are made smaller, to what the page can show, or kept in full', run: () => openPicturesInFile() },
          ],
        },
        {
          name: 'Document font',
          pri: 2,
          rows: [['doc-font']],
        },
        {
          name: 'Columns',
          pri: 1,
          items: [
            { label: 'Columns', icon: '▥', tip: 'Set 1 to 4 page columns for this section, and the gap between them', run: (e) => editorCommands.columnsMenu(e) },
            { label: 'Span columns', icon: '⇔', tip: 'Make this block run across all the columns, or flow in them', run: () => editorCommands.toggleSpan(), keepFocus: true },
            { label: 'Column break', icon: '⤳', tip: 'Start the next column here (Ctrl+Shift+Enter)', run: () => editorCommands.columnBreak(), keepFocus: true },
          ],
        },
      ],
    },
    {
      id: 'references',
      label: 'References',
      key: 'S',
      groups: [
        {
          name: 'Contents',
          pri: 2,
          items: [{ label: 'Contents list', icon: '≣', also: 'toc', tip: 'Insert a table of contents, a list of tables or a list of figures after this paragraph', run: () => editorCommands.contents() }],
        },
        {
          name: 'Notes',
          pri: 3,
          items: [
            { label: 'Footnote', icon: '†', tip: 'A note at the foot of the page, numbered at the cursor', run: () => editorCommands.note(false) },
            { label: 'Endnote', icon: '‡', tip: 'A note printed at the end of the section or of the report', run: () => editorCommands.note(true) },
          ],
        },
        {
          name: 'Links in the report',
          pri: 2,
          items: [{ label: 'Cross-reference', icon: '↗', tip: 'Refer to a heading, table, figure or equation by its number, which follows when it changes', run: () => editorCommands.crossRef() }],
        },
        {
          name: 'Citations',
          pri: 3,
          items: [
            { label: 'Citation', icon: '❝', tip: 'Cite a work from the report’s sources, with the pages', run: () => editorCommands.citation() },
            { label: 'Sources', icon: '📚', tip: 'Add and change the works the report cites, and the citation style', run: () => openSources() },
            { label: 'Reference list', icon: '☰', also: 'bibliography', tip: 'Insert the list of works cited, made from the sources', run: () => editorCommands.bibliography() },
          ],
        },
        {
          name: 'Index',
          pri: 1,
          items: [
            { label: 'Mark for index', icon: '🔖', tip: 'List the selected words in the index, or change how they are listed', run: () => editorCommands.markIndex() },
            { label: 'Index', icon: '🔤', tip: 'Insert the index: the marked words with their page numbers', run: () => editorCommands.index() },
          ],
        },
      ],
    },
    {
      id: 'review',
      label: 'Review',
      key: 'R',
      groups: [
        {
          name: 'Spelling and grammar',
          pri: 3,
          items: [
            { label: 'Next mistake', icon: '✓', also: 'spell check', tip: 'Go to the next spelling or grammar mistake, with changes to choose from (F7)', run: () => nextIssue() },
            { adopt: 'btn-spelling', label: 'Check typing', icon: '﹏', tip: 'Underline mistakes while you type: spelling in English, Bangla and Arabic, and English grammar. Right-click one to fix it.' },
            { label: 'Checking options', icon: '⚙', tip: 'British or American spelling, the grammar check, and the checks you turned off', run: () => editChecking() },
            { label: 'My dictionary', icon: '☰', also: 'spelling', tip: 'See and change the words you added: names and terms DocuGrid accepts in all your reports', run: () => editWords() },
            { label: 'AutoCorrect', icon: '“”', tip: 'Curly quotes, dashes and your own replacements, made while you type. Ctrl+Z right after one takes it back.', run: () => editAutoCorrect() },
          ],
        },
        {
          name: 'Comments and changes',
          pri: 3,
          items: [
            { adopt: 'btn-track', label: 'Track changes', icon: '±', tip: 'Keep what you type and delete as changes with your name, to be accepted or rejected later (Ctrl+Shift+E)' },
            { label: 'New comment', icon: '🗨', tip: 'Write a comment on the selected words, or on a table, chart or picture (Ctrl+Alt+M)', run: () => newComment() },
            { adopt: 'btn-comments', label: 'Show comments', icon: '☰', tip: 'Show or hide the comments beside the report' },
          ],
        },
        {
          name: 'Review changes',
          pri: 3,
          items: [
            { adopt: 'btn-review', label: 'Review pane', icon: '☷', tip: 'List the tracked changes and comments beside the report, to accept or reject each change' },
            { label: 'Previous change', icon: '◂', tip: 'Go to the tracked change or comment before', run: () => reviewStep(true) },
            { label: 'Next change', icon: '▸', tip: 'Go to the next tracked change or comment', run: () => reviewStep(false) },
            { label: 'Accept', icon: '✓', tip: 'Accept the change shown in the review pane, and go to the next', run: () => settleCurrent(true) },
            { label: 'Reject', icon: '✗', tip: 'Undo the change shown in the review pane, and go to the next', run: () => settleCurrent(false) },
            { label: 'Accept all', icon: '✓✓', tip: 'Accept every tracked change in the report', run: () => settle(true) },
            { label: 'Reject all', icon: '✗✗', tip: 'Undo every tracked change in the report', run: () => settle(false) },
            { adopt: 'btn-final', label: 'Final text', icon: '▤', tip: 'Show the pages without the marks, as if every change were accepted, only to read' },
          ],
        },
        {
          name: 'Data',
          pri: 2,
          items: [
            { label: 'Refresh all', icon: '⟳', tip: 'Read every linked source again', run: press('btn-refresh-data') },
            { label: 'Linked files', icon: '⛓', tip: 'See and allow the files this report reads', run: press('btn-trust-review') },
          ],
        },
        {
          name: 'Protection',
          pri: 1,
          items: [{ label: 'Security', icon: '🔒', also: 'password passphrase encrypt lock', tip: 'Protect or unprotect this file', run: press('btn-security') }],
        },
      ],
    },
    viewTab([
      {
        name: 'Editor',
        pri: 2,
        items: [
          { adopt: 'btn-view-pages', label: 'Pages', icon: '▤', tip: 'Work on the real pages, laid out as in the PDF' },
          { adopt: 'btn-two-pages', label: 'Two pages', icon: '▯▯', tip: 'Show the pages two side by side, or one below the other' },
          { adopt: 'btn-view-classic', label: 'Classic editor', icon: '✎', tip: 'The editor of earlier versions, for typing' },
          { adopt: 'btn-view-ruler', label: 'Ruler', icon: '📏', tip: 'Show or hide the rulers: the page’s margins, and the paragraph’s indents and tab stops' },
        ],
      },
      {
        name: 'Zoom',
        pri: 3,
        rows: [['page-zoom']],
      },
      {
        name: 'Units',
        pri: 3,
        rows: [['view-units']],
      },
      {
        name: 'Panes',
        pri: 2,
        items: [
          { adopt: 'btn-split-preview', label: 'Page preview', icon: '◫', tip: 'Show the real pages beside the editor (Ctrl+P)' },
          { adopt: 'btn-documents', label: 'Documents', icon: '❏', tip: 'Show or hide the documents of this file: add, open, rename, move or delete them' },
          { label: 'Outline', icon: '☰', tip: 'Show or hide the outline of sections and blocks', run: press('fmt-outline') },
          { adopt: 'btn-thumbs', label: 'Thumbnails', icon: '☷', tip: 'Show or hide every page small, to see the whole layout and jump to a page' },
        ],
      },
    ]),
    ...blockTabs,
    sidebarTab,
    frameTab,
  ],

  calc: [
    {
      id: 'home',
      label: 'Home',
      key: 'H',
      groups: [
        {
          name: 'Edit',
          pri: 5,
          items: [
            { label: 'Undo', icon: '↶', tip: 'Undo the last Calc change (Ctrl+Z)', run: press('btn-undo'), mirror: 'btn-undo' },
            { label: 'Redo', icon: '↷', tip: 'Redo (Ctrl+Y)', run: press('btn-redo'), mirror: 'btn-redo' },
            { label: 'Paste', icon: '⎘', tip: 'Paste the cells copied in Calc: everything, formulas, values only, formatting only, or turned (Ctrl+Alt+V)', run: calcCommands.paste },
            { label: 'Clear', icon: '⌫', tip: 'Clear the selected cells (Delete)', run: calcCommands.clear },
          ],
        },
        {
          name: 'Font',
          pri: 4,
          items: [
            { label: 'Bold', icon: 'B', tip: 'Bold (Ctrl+B)', run: calcCommands.bold },
            { label: 'Italic', icon: 'I', tip: 'Italic (Ctrl+I)', run: calcCommands.italic },
            { label: 'Fill', icon: '▧', tip: 'Fill colour', run: calcCommands.fill },
            { label: 'No fill', icon: '□', tip: 'Remove the fill', run: calcCommands.noFill },
            { label: 'Text colour', icon: 'A', tip: 'Text colour', run: calcCommands.textColor },
            { label: 'Borders', icon: '⊞', tip: 'Lines round the selected cells: thin, thick, dashed, double…', run: calcCommands.borders },
          ],
        },
        {
          name: 'Align',
          pri: 2,
          items: [
            { label: 'Left', icon: '⇤', tip: 'Align left', run: calcCommands.align('left') },
            { label: 'Centre', icon: '↔', tip: 'Centre', run: calcCommands.align('center') },
            { label: 'Right', icon: '⇥', tip: 'Align right', run: calcCommands.align('right') },
            { label: 'Auto', icon: '≡', tip: 'Numbers right, text left', run: calcCommands.align('general') },
            { label: 'Top', icon: '⤒', tip: 'Text at the top of the cell', run: calcCommands.vertical('top') },
            { label: 'Middle', icon: '⇕', tip: 'Text in the middle of the cell, up and down', run: calcCommands.vertical('middle') },
            { label: 'Bottom', icon: '⤓', tip: 'Text at the bottom of the cell', run: calcCommands.vertical('bottom') },
            { label: 'Merge', icon: '⇹', tip: 'Merge the selected cells, or split merged ones', run: calcCommands.merge },
          ],
        },
        {
          name: 'Number',
          pri: 3,
          items: [
            { label: 'General', icon: '#', tip: 'As typed', run: calcCommands.numberFormat('general') },
            { label: '1,234.56', icon: '.00', tip: 'Number with two decimals', run: calcCommands.numberFormat('number') },
            { label: '1,235', icon: ',', tip: 'Whole thousands', run: calcCommands.numberFormat('thousands') },
            { label: 'Percent', icon: '%', tip: 'Percent', run: calcCommands.numberFormat('percent') },
            { label: 'Taka', icon: '৳', tip: 'Taka', run: calcCommands.numberFormat('taka') },
            { label: 'Accounting', icon: '( )', tip: 'Negatives in brackets, zero as a dash', run: calcCommands.numberFormat('accounting') },
            { label: 'Date', icon: '◷', tip: 'dd-mmm-yyyy', run: calcCommands.numberFormat('date') },
            { label: 'More decimals', icon: '+.0', tip: 'One more decimal place', run: calcCommands.decimals(1) },
            { label: 'Fewer decimals', icon: '-.0', tip: 'One decimal place fewer', run: calcCommands.decimals(-1) },
          ],
        },
        {
          name: 'Data',
          pri: 1,
          items: [{ label: 'Refresh all', icon: '⟳', tip: 'Read every linked source again', run: press('btn-refresh-data') }],
        },
      ],
    },
    {
      id: 'insert',
      label: 'Insert',
      key: 'N',
      groups: [
        {
          name: 'Tables',
          pri: 4,
          items: [
            { label: 'Table', icon: '▦', tip: 'Make the selected cells a table', run: calcCommands.newTable },
            { label: 'Blank table', icon: '⊞', tip: 'A new empty table at the selection', run: calcCommands.blankTable },
          ],
        },
        {
          name: 'Cells',
          pri: 3,
          items: [
            { label: 'Rows', icon: '⇣', tip: 'Insert rows above the selection', run: calcCommands.insertRows },
            { label: 'Columns', icon: '⇢', tip: 'Insert columns left of the selection', run: calcCommands.insertColumns },
          ],
        },
        {
          name: 'More',
          pri: 2,
          items: [
            { label: 'Sheet', icon: '⊕', tip: 'Add a sheet', run: calcCommands.newSheet },
            { label: 'Chart', icon: '▥', tip: 'Chart the selected table columns', run: calcCommands.chart },
          ],
        },
      ],
    },
    {
      id: 'formulas',
      label: 'Formulas',
      key: 'M',
      groups: [
        {
          name: 'Function library',
          pri: 4,
          items: [
            { label: 'Insert function', icon: 'fx', tip: 'Find a function by name or group and see its syntax (Shift+F3)', run: calcCommands.insertFunction },
            { label: 'AutoSum', icon: 'Σ', tip: 'Add up the numbers above or left of the cell', run: calcCommands.autoSum },
            ...FUNCTION_MENUS.map(([label, icon]) => ({
              label,
              icon,
              popup: true,
              tip: `${label} functions`,
              run: calcCommands.functionMenu(label),
            })),
          ],
        },
        {
          name: 'Formula bar',
          pri: 3,
          items: [{ label: 'Edit cell', icon: 'fx', tip: 'Edit the selected cell in the formula bar', run: focusFormula }],
        },
        {
          name: 'Names',
          pri: 2,
          items: [
            { label: 'Name cells', icon: '≔', tip: 'Name the selected cells for use in the report', run: calcCommands.defineName },
            { label: 'Name manager', icon: '☰', tip: 'See, rename or delete named cells', run: calcCommands.nameManager },
            { label: 'Go to', icon: '➜', tip: 'Go to a cell, table or name (name box)', run: calcCommands.goToNameBox },
          ],
        },
        {
          name: 'Auditing',
          pri: 1,
          items: [{ label: 'Unsupported', icon: '⚠', tip: 'Functions this workbook uses that Calc cannot work out', run: calcCommands.unsupported }],
        },
      ],
    },
    {
      id: 'table',
      label: 'Table',
      key: 'T',
      groups: [
        {
          name: 'Table',
          pri: 2,
          items: [
            { label: 'Rename', icon: '✎', tip: 'Rename the table; the report follows', run: calcCommands.renameTable },
            { label: 'Resize', icon: '⤡', tip: 'Change its rows and columns', run: calcCommands.resizeTable },
            { label: 'To range', icon: '⊟', tip: 'Keep the cells, drop the table', run: calcCommands.convertTable },
            { label: 'Delete', icon: '✕', tip: 'Delete the table', run: calcCommands.deleteTable },
          ],
        },
        {
          name: 'Use',
          pri: 1,
          items: [{ label: 'Chart', icon: '▥', tip: 'Chart the selected table columns', run: calcCommands.chart }],
        },
      ],
    },
    {
      id: 'sheet',
      label: 'Sheet',
      key: 'S',
      groups: [
        {
          name: 'Sheet',
          pri: 4,
          items: [
            { label: 'Rename', icon: '✎', tip: 'Rename this sheet; the report follows', run: calcCommands.renameSheet },
            { label: 'Duplicate', icon: '⧉', tip: 'Copy this sheet', run: calcCommands.duplicateSheet },
            { label: 'Move up', icon: '↑', tip: 'Move this sheet up the list', run: calcCommands.moveSheetUp },
            { label: 'Move down', icon: '↓', tip: 'Move this sheet down the list', run: calcCommands.moveSheetDown },
            { label: 'Tab colour', icon: '◧', tip: 'Colour this sheet in the navigator', run: calcCommands.sheetColor },
            { label: 'Delete', icon: '✕', tip: 'Delete this sheet', run: calcCommands.deleteSheet },
          ],
        },
        {
          name: 'Rows & columns',
          pri: 3,
          items: [
            { label: 'Delete rows', icon: '⊖', tip: 'Delete the selected rows', run: calcCommands.deleteRows },
            { label: 'Delete columns', icon: '⊖', tip: 'Delete the selected columns', run: calcCommands.deleteColumns },
            { label: 'Width', icon: '↔', tip: 'Column width', run: calcCommands.columnWidth },
            { label: 'Height', icon: '↕', tip: 'Row height', run: calcCommands.rowHeight },
          ],
        },
        {
          name: 'Hide',
          pri: 2,
          items: [
            { label: 'Hide rows', icon: '⊘', tip: 'Hide the selected rows', run: calcCommands.hideRows },
            { label: 'Show rows', icon: '◎', tip: 'Show hidden rows in the selection', run: calcCommands.showRows },
            { label: 'Hide columns', icon: '⊘', tip: 'Hide the selected columns', run: calcCommands.hideColumns },
            { label: 'Show columns', icon: '◎', tip: 'Show hidden columns in the selection', run: calcCommands.showColumns },
          ],
        },
      ],
    },
    viewTab([
      {
        name: 'Freeze',
        pri: 2,
        items: [
          { label: 'Top row', icon: '⬒', tip: 'Keep row 1 in view', run: calcCommands.freezeRow },
          { label: 'First column', icon: '◧', tip: 'Keep column A in view', run: calcCommands.freezeColumn },
          { label: 'At selection', icon: '⊞', tip: 'Keep the rows above and columns left of the selection in view', run: calcCommands.freezeHere },
          { label: 'Unfreeze', icon: '⊡', tip: 'Scroll everything', run: calcCommands.unfreeze },
        ],
      },
    ]),
  ],

  data: [
    {
      id: 'home',
      label: 'Home',
      key: 'H',
      groups: [
        {
          name: 'Get data',
          pri: 3,
          items: [
            { label: 'CSV', icon: '⇣', tip: 'Link a CSV file', run: press('[data-add-source="csv"]') },
            { label: 'Parquet', icon: '⇣', tip: 'Link a Parquet file', run: press('[data-add-source="parquet"]') },
            { label: 'Excel', icon: '⇣', tip: 'Link an Excel workbook', run: press('[data-add-source="excel"]') },
            { label: 'Paste', icon: '⎘', tip: 'Paste a table', run: press('btn-paste-data') },
            { label: 'Calc table', icon: '▦', tip: 'Use a Calc table as a source', run: press('btn-add-calc-source') },
          ],
        },
        {
          name: 'Use',
          pri: 2,
          items: [
            { label: 'Chart', icon: '▥', tip: 'Chart this data', run: press('btn-chart-from-data') },
            { label: 'To Calc', icon: '→', tip: 'Send to a Calc table', run: press('btn-send-to-calc') },
          ],
        },
        {
          name: 'Refresh',
          pri: 1,
          items: [{ label: 'Refresh all', icon: '⟳', tip: 'Read every linked source again', run: press('btn-refresh-data') }],
        },
      ],
    },
    {
      id: 'transform',
      label: 'Transform',
      key: 'T',
      groups: [
        {
          name: 'Rows',
          pri: 3,
          items: [
            { label: 'Filter', icon: '▽', tip: 'Filter rows', run: addStep('filter') },
            { label: 'Sort', icon: '⇅', tip: 'Sort', run: addStep('sort') },
            { label: 'First rows', icon: '⤒', tip: 'Keep the first rows', run: addStep('limit') },
            { label: 'Unique', icon: '≠', tip: 'Remove duplicate rows', run: addStep('distinct') },
            { label: 'Fill down', icon: '⤓', tip: 'Fill empty cells from the row above', run: addStep('fill_down') },
            { label: 'Replace', icon: '⇄', tip: 'Replace values', run: addStep('replace_values') },
          ],
        },
        {
          name: 'Columns',
          pri: 2,
          items: [
            { label: 'Keep', icon: '▥', tip: 'Keep columns', run: addStep('select') },
            { label: 'Remove', icon: '✕', tip: 'Remove columns', run: addStep('drop') },
            { label: 'Rename', icon: '✎', tip: 'Rename a column', run: addStep('rename') },
            { label: 'Calculated', icon: 'ƒ', tip: 'Add a calculated column', run: addStep('calculated_column') },
            { label: 'Type', icon: '#', tip: 'Change type', run: addStep('change_type') },
            { label: 'Split', icon: '⫶', tip: 'Split a column', run: addStep('split_column') },
          ],
        },
        {
          name: 'Summarise',
          pri: 1,
          items: [
            { label: 'Group', icon: 'Σ', tip: 'Group and summarise', run: addStep('group') },
            { label: 'Running', icon: '∑', tip: 'Running total, rank, share of total', run: addStep('window') },
            { label: 'Profile', icon: 'ⓘ', tip: 'Summarise columns', run: press('btn-data-summary') },
          ],
        },
      ],
    },
    {
      id: 'combine',
      label: 'Combine',
      key: 'C',
      groups: [
        {
          name: 'Combine',
          pri: 3,
          items: [
            { label: 'Merge', icon: '⋈', tip: 'Merge with another source (join)', run: addStep('join') },
            { label: 'Append', icon: '⊕', tip: 'Append rows from another source', run: addStep('append') },
          ],
        },
        {
          name: 'Model',
          pri: 3,
          items: [
            { label: 'Relationships', icon: '⇄', tip: 'Link two tables once, so pivots and charts read both', run: () => emit('relationships') },
            { label: 'Related', icon: '⇢', tip: 'Bring in columns from a linked table', run: addStep('related') },
          ],
        },
        {
          name: 'Pivot',
          pri: 2,
          items: [
            { label: 'Pivot table', icon: '▦', tip: 'Build a pivot table or a pivot chart', run: press('btn-pivot-builder') },
            { label: 'Edit pivot', icon: '✎', tip: 'Change the fields of the pivot shown', run: press('btn-edit-pivot') },
            { label: 'Pivot', icon: '⤨', tip: 'Turn values into columns', run: addStep('pivot') },
            { label: 'Unpivot', icon: '⤧', tip: 'Turn columns into rows', run: addStep('unpivot') },
          ],
        },
      ],
    },
    {
      id: 'editors',
      label: 'Editors',
      key: 'E',
      groups: [
        {
          name: 'Editors',
          pri: 1,
          items: [
            { label: 'SQL Editor', icon: '⌨', tip: 'Read views, or make and change your own SQL tables', run: () => emit('sql-query') },
            { label: 'Steps Editor', icon: '☰', tip: 'See and change all Applied Steps of the view as text', run: press('btn-steps-editor') },
          ],
        },
      ],
    },
    viewTab([
      {
        name: 'Panes',
        pri: 2,
        items: [
          { label: 'Sources', icon: '◧', tip: 'Fold or show the Sources list', run: () => document.querySelector('#data-sources-panel .panel-fold').click() },
          { label: 'Steps', icon: '◨', tip: 'Fold or show the Applied Steps list', run: () => document.querySelector('#data-steps-panel .panel-fold').click() },
        ],
      },
    ]),
  ],

  charts: [
    {
      id: 'home',
      label: 'Home',
      key: 'H',
      groups: [
        {
          name: 'New',
          pri: 3,
          items: [
            { label: 'New chart', icon: '▥', tip: 'Make a chart (it is not placed in the document until you insert it)', run: press('btn-charts-new') },
            { label: 'Pivot chart', icon: '⊞', tip: 'Build a pivot table in the Data Panel and chart it', run: press('btn-charts-new-pivot') },
          ],
        },
        {
          name: 'Chart',
          pri: 2,
          items: [
            { label: 'Edit', icon: '✎', tip: 'Change the chart: data, type, title', run: press('btn-chart-edit') },
            { label: 'Rename', icon: 'A', tip: 'Rename the chart', run: press('btn-chart-rename') },
            { label: 'Duplicate', icon: '⧉', tip: 'Copy the chart', run: press('btn-chart-duplicate') },
            { label: 'Delete', icon: '✕', tip: 'Delete the chart (Undo brings it back)', run: press('btn-chart-delete') },
          ],
        },
        {
          name: 'Document',
          pri: 1,
          items: [
            { label: 'Insert', icon: '↧', tip: 'Insert the chart where the cursor is in the document', run: press('btn-chart-insert') },
            { label: 'Go to', icon: '→', tip: 'Show the chart in the document (again for the next place)', run: press('btn-chart-goto') },
          ],
        },
      ],
    },
  ],
  publish: [
    {
      id: 'home',
      label: 'Home',
      key: 'H',
      groups: [
        {
          name: 'Export',
          pri: 3,
          items: [
            { label: 'Export PDF', icon: '⇩', tip: 'Export PDF/A-2a', run: press('btn-export') },
            { label: 'Word copy', icon: 'W', also: 'docx save as', tip: 'Export a Word copy (.docx) for editing', run: press('btn-export-docx') },
          ],
        },
        {
          name: 'Pages',
          pri: 2,
          items: [
            { label: 'Redraw', icon: '⟳', tip: 'Draw the pages again', run: press('btn-publish-refresh') },
            { label: 'To document', icon: '↩', tip: 'Go to the document', run: press('btn-fix-first') },
          ],
        },
        {
          name: 'Studio',
          pri: 1,
          items: [
            { label: 'PDF export', icon: '▤', tip: 'Export PDF settings', run: press('subtab-pdf') },
            { label: 'Sign-back', icon: '✍', tip: 'Smart Sign-Back Studio', run: press('subtab-signback') },
          ],
        },
        {
          name: 'Protect',
          pri: 1,
          items: [{ label: 'Security', icon: '🔒', also: 'password passphrase encrypt lock', tip: 'Protect or unprotect this file', run: press('btn-security') }],
        },
      ],
    },
  ],
};

/** `before`: per panel, the tab to go back to when a tab with `context` goes.
 * `commands`: every button, box and list, for the search (`ribbonCommands`). */
const ribbon = { root: null, panels: {}, active: {}, before: {}, folded: false, tips: null, commands: [] };

// ------------------------------------------------------------- building

function find(target) {
  return target.startsWith('[') ? document.querySelector(target) : $(target);
}

function buttonFace(icon, label) {
  return [h('span', { class: 'rb-icon', 'aria-hidden': 'true' }, icon), h('span', { class: 'rb-label' }, label)];
}

function makeItem(item) {
  let el;
  if (item.adopt) {
    el = find(item.adopt);
    if (!el) return null;
    el.className = 'rb';
    el.replaceChildren(...buttonFace(item.icon, item.label));
  } else {
    el = h('button', { class: 'rb', type: 'button', onclick: item.run }, buttonFace(item.icon, item.label));
    if (item.mirror) mirrorDisabled(el, $(item.mirror));
  }
  el.title = item.tip || item.label;
  el.setAttribute('aria-label', item.label);
  if (item.popup) {
    el.setAttribute('aria-haspopup', 'menu');
    el.setAttribute('aria-expanded', 'false');
  }
  el.dataset.label = item.label;
  if (item.id) el.id = item.id;
  // Keep the editor's selection: a ribbon press must not steal focus.
  el.addEventListener('mousedown', (e) => e.preventDefault());
  return el;
}

function mirrorDisabled(el, source) {
  if (!source) return;
  const sync = () => {
    el.disabled = source.disabled;
  };
  sync();
  new MutationObserver(sync).observe(source, { attributes: true, attributeFilter: ['disabled'] });
}

/** `add(el, item)` takes each control into the list of commands. */
function makeGroup(group, add) {
  const body = h('div', { class: group.rows ? 'rg-body rg-rows' : 'rg-body' });
  if (group.rows) {
    for (const row of group.rows) {
      const line = h('div', { class: 'rg-row' });
      for (const target of row) {
        const el = find(target);
        if (!el) continue;
        line.appendChild(el);
        add(el.matches('label') ? el.querySelector('input') : el, {});
      }
      body.appendChild(line);
    }
  } else {
    for (const item of group.items) {
      const el = makeItem(item);
      if (!el) continue;
      body.appendChild(el);
      add(el, item);
    }
  }
  const fold = h(
    'button',
    { class: 'rg-fold', type: 'button', title: group.name, 'aria-haspopup': 'true', dataset: { label: group.name } },
    h('span', { class: 'rb-icon', 'aria-hidden': 'true' }, '▾'),
    h('span', { class: 'rb-label' }, group.name),
  );
  fold.addEventListener('mousedown', (e) => e.preventDefault());
  const el = h(
    'div',
    { class: 'rg', role: 'group', 'aria-label': group.name, dataset: { pri: group.pri || 1, rows: group.rows ? '1' : '0' } },
    body,
    fold,
    h('div', { class: 'rg-name' }, group.name),
  );
  fold.addEventListener('click', () => openFolded(el));
  body.addEventListener('click', (e) => {
    if (body.classList.contains('rg-pop') && e.target.closest('button')) window.setTimeout(closeFolded, 0);
  });
  return el;
}

function buildPanel(name, tabs) {
  const tabRow = h('div', { class: 'rtabs', role: 'tablist', 'aria-label': 'Ribbon tabs' });
  const panes = h('div', { class: 'rpanes' });
  for (const tab of tabs) {
    const tabBtn = h(
      'button',
      {
        id: `rtab-${name}-${tab.id}`,
        class: tab.context ? 'rtab rtab-context hidden' : 'rtab',
        type: 'button',
        role: 'tab',
        'aria-controls': `rpane-${name}-${tab.id}`,
        dataset: { tab: tab.id, keytip: tab.key, ...(tab.context ? { context: tab.context } : {}) },
      },
      tab.label,
    );
    // As the ribbon's buttons: typing goes on in the report after a press.
    tabBtn.addEventListener('mousedown', (e) => e.preventDefault());
    tabBtn.addEventListener('click', () => {
      if (ribbon.folded) setFolded(false);
      selectTab(name, tab.id);
    });
    tabBtn.addEventListener('dblclick', () => toggleFolded());
    tabRow.appendChild(tabBtn);
    const pane = h('div', { id: `rpane-${name}-${tab.id}`, class: 'rpane hidden', role: 'tabpanel' });
    for (const group of tab.groups) {
      const add = (el, item) => {
        const command = { panel: name, tab: tab.id, where: `${tab.label} › ${group.name}`, el, run: item.run, label: item.label || nameOf(el), tip: item.tip || el.title, also: item.also || '' };
        ribbon.commands.push(command, ...(item.parts || []).map((part) => ({ ...command, ...part })));
      };
      pane.appendChild(makeGroup(group, add));
    }
    panes.appendChild(pane);
  }
  const panel = h('div', { id: `rpanel-${name}`, class: 'rpanel hidden', dataset: { panel: name } }, tabRow, panes);
  ribbon.root.appendChild(panel);
  ribbon.panels[name] = panel;
  ribbon.active[name] = tabs[0].id;
  ribbon.before[name] = tabs[0].id;
}

// ------------------------------------------------------------- showing

function activePane() {
  const name = store.workspace || 'document';
  return $(`rpane-${name}-${ribbon.active[name]}`);
}

function selectTab(name, tabId) {
  ribbon.active[name] = tabId;
  const panel = ribbon.panels[name];
  if (!$(`rtab-${name}-${tabId}`).dataset.context) ribbon.before[name] = tabId;
  for (const t of panel.querySelectorAll('.rtab')) {
    const on = t.dataset.tab === tabId;
    t.classList.toggle('active', on);
    t.setAttribute('aria-selected', on ? 'true' : 'false');
  }
  for (const p of panel.querySelectorAll('.rpane')) show(p, p.id === `rpane-${name}-${tabId}`);
  fit();
}

function showPanel(name) {
  for (const [n, p] of Object.entries(ribbon.panels)) show(p, n === name);
  if (ribbon.panels[name]) selectTab(name, ribbon.active[name]);
}

/** Shows the tabs for the `kinds` of thing that are selected. A tab
 * that goes while it is open gives way to the one for what is selected
 * now, else to the tab open before it. */
function showContextTab(name, kinds) {
  let next = null;
  let gone = false;
  for (const t of ribbon.panels[name].querySelectorAll('.rtab-context')) {
    const on = kinds.includes(t.dataset.context);
    show(t, on);
    if (on) next ??= t.dataset.tab;
    else if (t.dataset.tab === ribbon.active[name]) gone = true;
  }
  if (gone) selectTab(name, next || ribbon.before[name]);
}

function setLevel(group, level) {
  group.classList.remove('lv1', 'lv2', 'folded');
  if (level === 1) group.classList.add('lv1');
  else if (level === 2) group.classList.add('lv2');
  else if (level === 3) group.classList.add('folded');
}

/** Makes the shown tab fit its width: groups give way, lowest priority first. */
export function fit() {
  if (ribbon.folded) return;
  const pane = activePane();
  if (!pane || pane.classList.contains('hidden')) return;
  closeFolded();
  const groups = [...pane.querySelectorAll('.rg')];
  for (const g of groups) setLevel(g, 0);
  const order = groups.slice().sort((a, b) => Number(a.dataset.pri) - Number(b.dataset.pri));
  const over = () => pane.scrollWidth > pane.clientWidth + 1;
  for (const level of [1, 2, 3]) {
    for (const g of order) {
      if (!over()) return;
      // Groups of small controls in rows are already compact: they only fold.
      if (level < 3 && g.dataset.rows === '1') continue;
      setLevel(g, level);
    }
  }
}

// ------------------------------------------------------------- folded groups

let openGroup = null;
let outsideHandler = null;

function openFolded(group) {
  if (openGroup === group) {
    closeFolded();
    return;
  }
  closeFolded();
  const body = group.querySelector('.rg-body');
  const fold = group.querySelector('.rg-fold');
  openGroup = group;
  body.classList.add('rg-pop');
  placeNear(body, fold.getBoundingClientRect());
  outsideHandler = (e) => {
    if (!body.contains(e.target) && !fold.contains(e.target)) closeFolded();
  };
  document.addEventListener('mousedown', outsideHandler, true);
}

function closeFolded() {
  if (outsideHandler) document.removeEventListener('mousedown', outsideHandler, true);
  outsideHandler = null;
  if (!openGroup) return;
  const body = openGroup.querySelector('.rg-body');
  body.classList.remove('rg-pop', 'hidden');
  body.style.left = '';
  body.style.top = '';
  openGroup = null;
}

// ------------------------------------------------------------- folding the ribbon

function setFolded(folded) {
  ribbon.folded = folded;
  ribbon.root.classList.toggle('minimized', folded);
  ribbon.root.setAttribute('aria-expanded', folded ? 'false' : 'true');
  clearTips();
  closeFolded();
  if (!folded) fit();
}

export function toggleFolded() {
  setFolded(!ribbon.folded);
}

// ------------------------------------------------------------- for the search box

/** What a control without a label in the lists above is called: "Text
 * direction" for the tip "Text direction: automatic, left to right…". */
const nameOf = (el) => el.getAttribute('aria-label') || el.title.split(/[:(]/)[0].trim() || el.textContent;

const SELECT_FIRST = { table: 'Click in a table on the pages first', image: 'Click a picture first', chart: 'Click a chart first', frame: 'Go to a free-layout page first (Insert › Free-layout page)' };

/** Every command of the ribbon, of all panels and tabs: `{ panel, tab, where,
 * label, tip, also, el, run }`. One with `start` is a part of its button's
 * (an item's `parts`), and is used by that instead of a click. */
export const ribbonCommands = () => ribbon.commands;

/** Why a command can't be used now, in words, or null when it can. Of
 * another panel's only its tab is looked at: it isn't run from here. */
export function whyNot({ panel, tab, el, run, tip }) {
  const button = $(`rtab-${panel}-${tab}`);
  if (button.classList.contains('hidden')) return SELECT_FIRST[button.dataset.context];
  if (panel !== store.workspace) return null;
  if (el.disabled) return el.title && el.title !== tip ? el.title : 'Not possible right now';
  return run?.target && find(run.target)?.disabled ? 'Not possible right now' : null;
}

/** Opens a command's tab and uses it there, so its menu comes up under its
 * button. A box or a list gets the keyboard. A command of another panel is
 * only shown: what is selected in that panel isn't on screen yet. */
export function useCommand({ panel, tab, el, start }) {
  const here = panel === store.workspace;
  if (!here) emit('show-workspace', panel);
  if (ribbon.folded) setFolded(false);
  selectTab(panel, tab);
  const group = el.closest('.rg');
  if (group.classList.contains('folded')) openFolded(group);
  if (here && panel === 'document') focusDocument();
  if (here && el.matches('button')) {
    if (start) start();
    else el.click();
    return;
  }
  el.focus();
  el.classList.add('rb-here');
  window.setTimeout(() => el.classList.remove('rb-here'), 2500);
}

// ------------------------------------------------------------- key tips

function clearTips() {
  ribbon.tips = null;
  ribbon.root.classList.remove('tips-tabs', 'tips-cmds');
  for (const el of ribbon.root.querySelectorAll('[data-tip]')) delete el.dataset.tip;
}

function tipsForTabs() {
  clearTips();
  const panel = ribbon.panels[store.workspace || 'document'];
  if (!panel) return;
  for (const t of panel.querySelectorAll('.rtab:not(.hidden)')) t.dataset.tip = t.dataset.keytip;
  ribbon.tips = 'tabs';
  ribbon.root.classList.add('tips-tabs');
}

function visibleCommands(pane) {
  const out = [];
  for (const g of pane.querySelectorAll('.rg')) {
    if (g.classList.contains('folded')) out.push(g.querySelector('.rg-fold'));
    else for (const el of g.querySelectorAll('.rg-body button')) out.push(el);
  }
  return out;
}

function labelOf(el) {
  return (el.dataset.label || el.getAttribute('aria-label') || el.title || el.textContent || '').trim();
}

function tipsForCommands() {
  const pane = activePane();
  clearTips();
  if (!pane) return;
  const used = new Set();
  const pool = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ123456789';
  for (const el of visibleCommands(pane)) {
    const letters = labelOf(el).toUpperCase().replace(/[^A-Z]/g, '');
    let key = [...letters].find((c) => !used.has(c));
    if (!key) key = [...pool].find((c) => !used.has(c));
    if (!key) break;
    used.add(key);
    el.dataset.tip = key;
  }
  ribbon.tips = 'cmds';
  ribbon.root.classList.add('tips-cmds');
}

function runTip(el) {
  clearTips();
  el.click();
}

let altAlone = false;

function onKeyDown(e) {
  if (e.isComposing) return;
  if (e.key === 'F1' && (e.ctrlKey || e.metaKey)) {
    e.preventDefault();
    toggleFolded();
    return;
  }
  if (e.key === 'Alt') {
    altAlone = !e.ctrlKey && !e.metaKey && !e.shiftKey;
    return;
  }
  altAlone = false;
  if (e.key === 'Escape' && openGroup) {
    closeFolded();
    return;
  }
  if (!ribbon.tips) return;
  if (e.key === 'Escape') {
    e.preventDefault();
    if (ribbon.tips === 'cmds') tipsForTabs();
    else clearTips();
    return;
  }
  if (e.ctrlKey || e.metaKey || e.altKey || e.key.length !== 1) {
    clearTips();
    return;
  }
  e.preventDefault();
  e.stopPropagation();
  const k = e.key.toUpperCase();
  const name = store.workspace || 'document';
  if (ribbon.tips === 'tabs') {
    const tab = ribbon.panels[name]?.querySelector(`.rtab[data-tip="${k}"]`);
    if (!tab) {
      clearTips();
      return;
    }
    if (ribbon.folded) setFolded(false);
    selectTab(name, tab.dataset.tab);
    tipsForCommands();
    return;
  }
  const pane = activePane();
  const target = pane && [...pane.querySelectorAll('[data-tip]')].find((el) => el.dataset.tip === k);
  if (target) runTip(target);
  else clearTips();
}

function onKeyUp(e) {
  if (e.key !== 'Alt') return;
  const alone = altAlone;
  altAlone = false;
  if (!alone) return;
  e.preventDefault();
  if (ribbon.tips) clearTips();
  else tipsForTabs();
}

// ------------------------------------------------------------- start

export function initRibbon() {
  ribbon.root = $('ribbon');
  for (const [name, tabs] of Object.entries(PANELS)) buildPanel(name, tabs);
  const parts = $('ribbon-parts');
  if (parts) parts.remove();
  on('workspace', (name) => {
    clearTips();
    showPanel(name);
  });
  on('context-tab', (kinds) => showContextTab('document', kinds));
  // A context tab opened for the user: a new free-layout page's.
  on('open-tab', (tab) => {
    showContextTab('document', [tab]);
    selectTab('document', tab);
  });
  window.addEventListener('resize', () => fit());
  document.addEventListener('keydown', onKeyDown, true);
  document.addEventListener('keyup', onKeyUp, true);
  document.addEventListener('mousedown', () => {
    if (ribbon.tips) clearTips();
  });
  showPanel(store.workspace || 'document');
}

