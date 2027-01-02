//! The typed IPC contract between the desktop UI and Rust.
//!
//! The UI sends one JSON object with a `cmd` field; Rust answers with one
//! JSON object with a `kind` field. Unknown commands and unknown fields are
//! refused. No answer ever carries a file-system path: files are shown by
//! file name only, and the user picks files in native dialogs.

use docugrid_ast::{
    Align, Block, BlockId, ChartWidth, Color, Command, ContentsList, Crop, Direction, Document,
    DocumentLook, Fate, FormatPart, Frame, FrameId, FrameLine, OwnStyle, Placement, Rect,
    SavedText, SectionId, Setting, Shape, Sidebar, SidebarText, Sparkline, StyleId, Styles,
    TextKind,
};
use docugrid_calc::{CellLook, CellRange, FormatChange, MergeChange, NamedRange, PasteMode};
use docugrid_charts::{ChartBinding, ChartKind, ChartSpec};
use docugrid_pipeline::Step as PipelineStep;
use docugrid_pipeline::Value as PipelineValue;
use docugrid_pipeline::{Cardinality, GroupTotals, PivotFilter, PivotForm, PivotLayout};
use docugrid_spell::English;
use docugrid_typeset::theme::{
    Binding, Generated, HeadingSizes, LineNumbers, Margins, MasterPage, Numbering, Orientation,
    PageBackground, PageBorder, Paper, Running, RunningPair, Typography, Watermark,
};
use serde::{Deserialize, Serialize};

use crate::sql_history::SqlRun;
use signback_core::{LineUp, LinedUpBy};
use std::collections::{BTreeMap, BTreeSet};

/// Largest request accepted, in bytes (a large clipboard paste fits).
pub const MAX_REQUEST_BYTES: usize = 96 * 1024 * 1024;

/// Most rows one data preview page may hold.
pub const MAX_PREVIEW_ROWS: u32 = 200;

/// The "Send to Calc Table" row guardrail (blueprint: 50,000 rows).
pub const SEND_TO_CALC_MAX_ROWS: u64 = docugrid_calc::MAX_CALC_ROWS as u64;

/// The editors that can open in a window of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum EditorWindow {
    /// The Data panel's SQL editor.
    Sql,
    /// The Steps Editor (Applied Steps as text).
    Steps,
}

/// Which running text of a Master Page (Phase 10 part 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum RunningPlace {
    Header,
    Footer,
}

/// Which pages of a Master Page a header or footer is for (Phase WP).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum RunningPages {
    /// Every page without one of its own.
    #[default]
    Other,
    /// The first page of each section.
    First,
    /// The report's even pages.
    Even,
}

/// What the app shows lengths in. The report keeps millimetres.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Units {
    /// Centimetres on the rulers and millimetres in windows.
    #[default]
    Auto,
    Mm,
    Cm,
    Inch,
}

/// What Page setup sets on a Master Page (Phase WP). In a request, what is
/// left out stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PageSetup {
    /// The Master Page's name in the app.
    pub label: Option<String>,
    pub paper: Option<Paper>,
    pub orientation: Option<Orientation>,
    /// All four, in millimetres (5 to 80), without the binding margin.
    pub margins: Option<Margins>,
    /// Room for the binding on one side, added to that margin; width 0 for
    /// none.
    pub binding: Option<Binding>,
    pub numbering: Option<Numbering>,
    /// Start page numbers at 1 in each section on this page.
    pub restart_numbering: Option<bool>,
    /// The first page of each section has a header and footer of its own,
    /// empty to begin with.
    pub different_first: Option<bool>,
    /// Even pages have a header and footer of their own: to begin with, the
    /// other pages' with start and end changed over.
    pub different_even: Option<bool>,
    /// Facing pages mirror each other's margins: `left` is the margin at
    /// the bound edge and `right` the one at the outer edge.
    pub mirror_margins: Option<bool>,
    /// Print the report's title large at the top.
    pub show_document_title: Option<bool>,
    /// Contents lists printed at the start of each section on this page.
    pub generated: Option<Vec<Generated>>,
    /// Faint words or a picture behind the text; none when it has neither.
    pub watermark: Option<Watermark>,
    /// A colour, a picture and a band behind the text; what is left out
    /// goes.
    pub background: Option<PageBackground>,
    /// A line round the page; none when it has no edges.
    pub border: Option<PageBorder>,
    /// Numbers beside the lines of the text; none when `every` is 0.
    pub line_numbers: Option<LineNumbers>,
}

impl PageSetup {
    /// Sets on `mp` what is given.
    pub fn apply_to(self, mp: &mut MasterPage) {
        fn put<T>(value: Option<T>, field: &mut T) {
            if let Some(value) = value {
                *field = value;
            }
        }
        put(self.label, &mut mp.label);
        put(self.paper, &mut mp.paper);
        put(self.orientation, &mut mp.orientation);
        put(self.margins, &mut mp.margins);
        put(self.binding, &mut mp.binding);
        put(self.numbering, &mut mp.numbering);
        put(self.restart_numbering, &mut mp.restart_numbering);
        put(self.mirror_margins, &mut mp.mirror_margins);
        match self.different_first {
            Some(true) => {
                mp.first_page.get_or_insert_default();
            }
            Some(false) => mp.first_page = None,
            None => {}
        }
        match self.different_even {
            Some(true) if mp.even_pages.is_none() => {
                mp.even_pages = Some(RunningPair {
                    header: mp.header.mirrored(),
                    footer: mp.footer.mirrored(),
                });
            }
            Some(false) => mp.even_pages = None,
            _ => {}
        }
        put(self.show_document_title, &mut mp.show_document_title);
        put(self.generated, &mut mp.generated);
        put(self.background, &mut mp.background);
        put(
            self.watermark.map(|w| (!w.is_none()).then_some(w)),
            &mut mp.watermark,
        );
        put(
            self.border.map(|b| (!b.is_none()).then_some(b)),
            &mut mp.border,
        );
        put(
            self.line_numbers.map(|l| (l.every > 0).then_some(l)),
            &mut mp.line_numbers,
        );
    }
}

impl From<&MasterPage> for PageSetup {
    fn from(mp: &MasterPage) -> Self {
        Self {
            label: Some(mp.label.clone()),
            paper: Some(mp.paper),
            orientation: Some(mp.orientation),
            margins: Some(mp.margins),
            binding: Some(mp.binding),
            numbering: Some(mp.numbering),
            restart_numbering: Some(mp.restart_numbering),
            different_first: Some(mp.first_page.is_some()),
            different_even: Some(mp.even_pages.is_some()),
            mirror_margins: Some(mp.mirror_margins),
            show_document_title: Some(mp.show_document_title),
            generated: Some(mp.generated.clone()),
            watermark: Some(mp.watermark.clone().unwrap_or_default()),
            background: Some(mp.background.clone()),
            border: Some(mp.border.clone().unwrap_or_else(|| PageBorder {
                edges: BTreeSet::new(),
                ..PageBorder::default()
            })),
            line_numbers: Some(mp.line_numbers.unwrap_or(LineNumbers {
                every: 0,
                ..LineNumbers::default()
            })),
        }
    }
}

/// A table pasted into the report (Phase 11): becomes a new Calc table on
/// the "Document tables" sheet. At most 10,000 cells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PastedTable {
    /// A free table name; the `table` blocks in the commands use it.
    pub name: String,
    /// Rows of cells; short rows are filled up with empty cells.
    pub cells: Vec<Vec<PastedCell>>,
    /// The first row holds the column names.
    #[serde(default)]
    pub header: bool,
    /// Its merged cells, counted from 1 in `cells`. One that can't be a
    /// merged cell of a table (names with data, say) is left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub merges: Vec<CellRange>,
}

/// One cell of a pasted table.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PastedCell {
    /// The text as shown where it was copied. A plain number ("1,250.00",
    /// "(300)", "12.5%") becomes a number with that format; anything else
    /// stays text, a leading `=` included: pasted text is never a formula.
    #[serde(default)]
    pub text: String,
    /// Bold, italic, colours, borders and alignment.
    #[serde(default)]
    pub look: CellLook,
}

/// A table row or column added or deleted from the pages (Phase 10 part 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TableEdit {
    /// A new data row above the cell's row.
    RowAbove,
    /// A new data row below the cell's row.
    RowBelow,
    /// The cell's data row goes.
    DeleteRow,
    /// A new column left of the cell's column.
    ColumnLeft,
    /// A new column right of the cell's column.
    ColumnRight,
    /// The cell's column goes.
    DeleteColumn,
}

/// What `insert` puts in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum InsertKind {
    PageBreak,
    /// Needs a section with page columns.
    ColumnBreak,
    /// A line across the column: an empty paragraph with a line below it.
    Divider,
    /// Needs `picture`.
    Picture,
    /// Needs `table`.
    Table,
    /// Needs `chart`.
    Chart,
    /// Needs `latex`.
    Equation,
    /// A contents list; `list` says of what.
    Contents,
    Bibliography,
    Index,
    /// A box beside the block `after`, with `text` in it.
    Sidebar,
    PullQuote,
    KeyFigure,
}

/// How a paste comes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum PasteLook {
    /// With its fonts, sizes, colours and alignment, tables and pictures.
    #[default]
    Keep,
    /// In the report's style: headings, lists, tables, pictures, bold and
    /// italic stay.
    Match,
    /// Only its text.
    Text,
    /// As the picture that the other app gave of it.
    Picture,
}

/// The kind of new text when `add_text` doesn't say.
const fn plain() -> TextKind {
    TextKind::Paragraph
}

/// UI → Rust.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Request {
    /// App name and version.
    AppInfo,
    /// Everything the chrome shows: title, file name, protection, Trust
    /// Banner, undo labels, broken references.
    State,
    /// What the file holds, in one short answer: read this first, not
    /// `document`. It gives the open document's sections, headings and
    /// figures, and what all documents share: tables with each column's type
    /// and some values, named cells, charts and Data views (by their SQL
    /// names), each with the name or ID that other commands take. `left_out`
    /// says what a long file has more, and how to ask for it. Values are those
    /// the open document shows; a live value in a text is shown as what it
    /// reads, such as {Loans[Amount]}. Changes nothing.
    Outline {
        /// The ID of another document of the file, from `other_documents`. It
        /// is not opened.
        #[serde(default)]
        document: Option<String>,
        /// The ID of a heading or section: lists every block in it, with its
        /// ID, kind and first words.
        #[serde(default)]
        part: Option<String>,
        /// A table's name: gives all its columns, with more values.
        #[serde(default)]
        table: Option<String>,
        /// With `part` the ID of a block, with `table` a column's name: goes
        /// on after it.
        #[serde(default)]
        after: Option<String>,
    },
    /// The whole document (after open, undo and redo).
    Document,
    /// Start a new untitled document. Refused while the open one has changes
    /// that aren't saved, unless `discard_unsaved` is true: they are lost
    /// then, and undo doesn't bring them back.
    NewDocument {
        #[serde(default)]
        discard_unsaved: bool,
    },
    /// The documents in the open file and their groups (Phase MD). They
    /// share its tables, charts and look.
    Documents,
    /// Open another of `documents`, by its `id`. Edits, previews and exports
    /// are of the open one. Answers like `document`.
    SwitchDocument { id: String },
    /// Add an empty document to the file and open it: to the group named
    /// `group` (made if there is none), else to that of the open document.
    /// Answers like `document`.
    AddDocument {
        title: String,
        #[serde(default)]
        group: Option<String>,
    },
    /// Add a copy of a document after it, and open the copy: its text,
    /// comments, settings and details. Answers like `document`.
    DuplicateDocument { id: String },
    /// Call a document `name` in the list; without one it goes by its title.
    /// This and the commands below answer like `documents`.
    RenameDocument {
        id: String,
        #[serde(default)]
        name: Option<String>,
    },
    /// Move a document to the group named `group` (made if there is none):
    /// to place `at` in it, 0 first and counted without the document, or
    /// to its end.
    MoveDocument {
        id: String,
        group: String,
        #[serde(default)]
        at: Option<usize>,
    },
    /// Delete a document, with its undo steps and versions.
    /// `restore_deleted` brings it back until the file is closed. When it
    /// was the open one, the next is opened and the answer is like
    /// `document`. The last document can't be deleted.
    DeleteDocument { id: String },
    /// Add an empty group of documents.
    AddGroup { name: String },
    /// Rename a group.
    RenameGroup { name: String, to: String },
    /// Move a group to place `at` in the list, 0 first and counted without
    /// it.
    MoveGroup { name: String, at: usize },
    /// Delete a group with the documents in it, as `delete_document` does
    /// one.
    DeleteGroup { name: String },
    /// Bring back what the last `delete_document` or `delete_group` deleted,
    /// where it was; the one before it with the next.
    RestoreDeleted,
    /// Set a setting of the open document, or take it away without a
    /// `value` (Phase MD). Settings are named values, such as the period,
    /// that give each document of the file its own numbers: a live value and
    /// a Calc formula read one as `Settings[Period]`, a step of a Data view
    /// as `{"kind": "setting", "name": "Period"}`. The tables and charts of
    /// those views follow at once. `state` has the settings. Answers like
    /// `document`.
    SetDocumentSetting {
        name: String,
        #[serde(default)]
        value: Option<docugrid_ast::SettingValue>,
    },
    /// Pick a `.dgd` file and open it. Refused while the open one has changes
    /// that aren't saved, unless `discard_unsaved` is true.
    OpenDocument {
        #[serde(default)]
        discard_unsaved: bool,
    },
    /// The reports opened or saved lately, newest first (Phase 11).
    RecentFiles,
    /// Open a report of `recent_files` by its `id`; answers like
    /// `open_document`.
    OpenRecent {
        id: String,
        #[serde(default)]
        discard_unsaved: bool,
    },
    /// Take a report off that list, or every one without an `id`. The
    /// files themselves stay.
    ForgetRecent {
        #[serde(default)]
        id: Option<String>,
    },
    /// Keep unsaved changes safe (Phase WP): saves the report to its file
    /// when autosave is on, else writes a recovery copy. The UI sends it
    /// every few minutes. Answers `kept_safe`.
    KeepSafe,
    /// The recovery copies a DocuGrid that stopped left behind.
    RecoveryCopies,
    /// Open one of `recovery_copies` by its `id`; answers like
    /// `open_document`.
    Recover {
        id: String,
        #[serde(default)]
        discard_unsaved: bool,
    },
    /// Delete one of `recovery_copies`; answers like it.
    DropRecovery { id: String },
    /// The versions kept in the report's file (Phase WP), newest first.
    Versions,
    /// Keep the report as it is now as a version; it is in the file from the
    /// next save. Answers like `versions`.
    KeepVersion { name: String },
    /// Make one of `versions` the open report. The report as it was is kept
    /// as a version first. Answers like `document`.
    RestoreVersion { id: String },
    /// Delete one of `versions`, or all of them without an `id`. Answers
    /// like `versions`.
    DropVersions {
        #[serde(default)]
        id: Option<String>,
    },
    /// What changed from the version `from` to the version `to`, or to the
    /// report as it is now. Answers `compared`.
    CompareVersions {
        from: String,
        #[serde(default)]
        to: Option<String>,
    },
    /// The templates to pick from: those in the folder `templates` beside
    /// the program, each with an `id` for the commands below.
    Templates,
    /// The first page of a listed template with its fields' examples filled
    /// in, as an SVG picture. Answers `preview`, or `template_problems`.
    TemplatePreview { id: String },
    /// Check a template: its fields when it is fine, or every problem when
    /// not. `id` is a listed one; without it, a template file is picked. The
    /// checked template waits for `template_create`.
    TemplateOpen {
        #[serde(default)]
        id: Option<String>,
    },
    /// Make a new, unsaved report from the template `template_open`
    /// checked, filling in its fields by name. A field with `multiline` takes
    /// several lines, with a line feed between them. With `add_to`, a
    /// group's name, it becomes a document of the open file in that group
    /// instead (made if there is none): its tables, key figures, charts and
    /// pages join the file's, or are shared where the file has the same;
    /// under another name where it has others by that name. Without it, the
    /// call is refused while the open report has changes that aren't saved,
    /// unless `discard_unsaved` is true.
    TemplateCreate {
        #[serde(default)]
        values: BTreeMap<String, String>,
        #[serde(default)]
        add_to: Option<String>,
        #[serde(default)]
        discard_unsaved: bool,
    },
    /// The figures in these tables, which came with a template as samples,
    /// are to stay: they are no longer in the state's
    /// `sample_tables` and `sample_pivots`.
    KeepSampleFigures { tables: Vec<String> },
    /// Unlock the protected file chosen by `open_document`.
    Unlock {
        passphrase: String,
        /// Ask for the keyfile in a dialog.
        #[serde(default)]
        keyfile: bool,
    },
    /// Forget a protected file waiting to be unlocked.
    CancelUnlock,
    /// Save (asks where the first time).
    Save,
    /// Save under a new name.
    SaveAs,
    /// Apply edits as one undo step.
    Edit {
        label: String,
        commands: Vec<Command>,
        /// Consecutive edits with the same key merge into one undo step.
        #[serde(default)]
        coalesce: Option<String>,
        /// New Calc tables that the commands show (a table pasted into the
        /// report), made on the "Document tables" sheet in the same undo
        /// step. With tables, `coalesce` is not used.
        #[serde(default)]
        tables: Vec<PastedTable>,
    },
    /// Put new text in the open document: a paragraph, a heading or a list.
    /// Give `after` or `under`, or neither for the end of the document. Each
    /// line of `text` is a paragraph or a list item of its own; a heading is
    /// one line. A cell in braces is a live value: `{Data!C2}`, or the name of
    /// a named cell, `{TotalLoans}`. Never type a figure that the app can work
    /// out. `{{` is a brace. Answers with the new `blocks` and their IDs.
    AddText {
        text: String,
        #[serde(default = "plain")]
        kind: TextKind,
        /// The ID of the block it comes after.
        #[serde(default)]
        after: Option<String>,
        /// The ID of a heading or section: at the end of that part, after the
        /// smaller headings in it and their text.
        #[serde(default)]
        under: Option<String>,
    },
    /// Put in what was copied in Word, Excel, a web page or a report: `html`,
    /// or plain `text`. Tables become Calc tables with names of their own, and
    /// pictures come in, in one undo step. It is cleaned first: no scripts, no
    /// unsafe links, and nothing is fetched. Give `after` or `under` (or
    /// neither: the end of the document). For text of your own use `add_text`.
    Paste {
        #[serde(default)]
        html: Option<String>,
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        look: PasteLook,
        /// The ID of the block it comes after.
        #[serde(default)]
        after: Option<String>,
        /// The ID of a heading or section: at the end of that part.
        #[serde(default)]
        under: Option<String>,
        /// The same copy as RTF: Word's pictures are only in there.
        #[serde(default)]
        rtf: Option<String>,
        /// A PNG or JPEG picture of it, or the picture that was copied.
        #[serde(default)]
        picture_base64: Option<String>,
        /// The editor: into the text here, in place of the words from `start`
        /// to `end`. Not with `after` or `under`.
        #[serde(default)]
        at: Option<FindPlace>,
        /// As in `edit`; not used when there are tables.
        #[serde(default)]
        coalesce: Option<String>,
    },
    /// Put in a page break, column break, divider line, picture, Calc table,
    /// chart, equation, contents list, bibliography, index, sidebar, pull
    /// quote or key figure, as the Insert tab does, in one undo step. Give
    /// `after` (a block's ID) or `under` (a heading's or section's ID: at the
    /// end of its part), or neither for the end of the document. Only the
    /// fields that `kind` takes: a picture needs `picture`, a table `table`,
    /// a chart `chart`, an equation `latex`; a sidebar, pull quote or key
    /// figure takes `text` (each line a paragraph). Answers with the new
    /// `blocks` and their IDs.
    Insert {
        kind: InsertKind,
        /// The ID of the block it comes after.
        #[serde(default)]
        after: Option<String>,
        /// The ID of a heading or section: at the end of that part.
        #[serde(default)]
        under: Option<String>,
        /// For a picture: its asset, from `add_image` or `insert_image`.
        #[serde(default)]
        picture: Option<String>,
        /// For a table: the Calc table's name.
        #[serde(default)]
        table: Option<String>,
        /// For a chart: its ID or name.
        #[serde(default)]
        chart: Option<String>,
        /// For an equation: LaTeX, such as `\frac{a}{b}`.
        #[serde(default)]
        latex: Option<String>,
        /// For a contents list: headings (the default), tables or figures.
        #[serde(default)]
        list: Option<ContentsList>,
        /// For a contents list: its title; left out, the report's own for
        /// that list, and empty for none.
        #[serde(default)]
        title: Option<String>,
        /// For a contents list of headings: the lowest level listed, 1 to 3.
        #[serde(default)]
        levels: Option<u8>,
        /// For a picture, table or chart: the words under it.
        #[serde(default)]
        caption: Option<String>,
        /// For a picture: what it shows, for readers who can't see it.
        #[serde(default)]
        alt: Option<String>,
        /// For a sidebar, pull quote or key figure: its words.
        #[serde(default)]
        text: Option<String>,
        /// For a pull quote or key figure: the colour of its line,
        /// `#RRGGBB`; left out, that of headings.
        #[serde(default)]
        color: Option<String>,
        /// The editor's IDs for the new blocks, in order; left out, the app
        /// makes them.
        #[serde(default)]
        ids: Vec<BlockId>,
        /// The editor's: an empty paragraph after it too, to type in.
        #[serde(default)]
        line_after: bool,
    },
    /// Make text a paragraph, callout, quote, heading or list; its words
    /// stay. Paragraphs that follow each other become one list together. A
    /// list becomes a paragraph for each item, never a heading at once.
    SetTextKind {
        /// The IDs of the blocks.
        blocks: Vec<String>,
        kind: TextKind,
        /// IDs, made up by you, for the paragraphs that a list becomes, from
        /// the second one on; left out, the app makes them.
        #[serde(default)]
        ids: Vec<BlockId>,
    },
    /// Change how words look; what is left out stays as it is. Name `blocks`
    /// for all their words, and `words` for only these in them. In a style of
    /// the report's own that is bold, `bold` true makes words not bold, as
    /// in Word; so do `italic`, `underline`, `strike` and `small_caps`.
    FormatText {
        /// The IDs of paragraphs, headings or lists.
        #[serde(default)]
        blocks: Vec<String>,
        /// The words, as they are written there. They must be there once.
        #[serde(default)]
        words: Option<String>,
        /// Every place where `words` are, not only one.
        #[serde(default)]
        every: bool,
        /// In place of `blocks`: exact places, as `find` gives them.
        #[serde(default)]
        places: Vec<FindPlace>,
        /// First takes all of what is below off the words, but a link.
        #[serde(default)]
        clear: bool,
        #[serde(default)]
        bold: Option<bool>,
        #[serde(default)]
        italic: Option<bool>,
        #[serde(default)]
        underline: Option<bool>,
        #[serde(default)]
        strike: Option<bool>,
        #[serde(default)]
        small_caps: Option<bool>,
        /// `#RRGGBB`, or `none`.
        #[serde(default)]
        color: Option<String>,
        /// The colour behind them: `#RRGGBB`, or `none`.
        #[serde(default)]
        highlight: Option<String>,
        /// A font's name, or `none`.
        #[serde(default)]
        font: Option<String>,
        /// In half points: 22 is 11 pt. 0 for the text's own size.
        #[serde(default)]
        size_half_pt: Option<u16>,
        /// `super`, `sub` or `none`.
        #[serde(default)]
        script: Option<String>,
        /// Room between the letters in tenths of a point, -50 to 200; 0 for
        /// none.
        #[serde(default)]
        letter_spacing_tenths_pt: Option<i16>,
        /// The name of a style for words of the report's own, or `none`.
        #[serde(default)]
        style: Option<String>,
        /// `https://`, `mailto:` or `#` and a block's ID, or `none`.
        #[serde(default)]
        link: Option<String>,
    },
    /// Change how paragraphs, headings and lists stand; what is left out
    /// stays as it is.
    FormatParagraphs {
        /// The IDs of the blocks.
        blocks: Vec<String>,
        /// The name of a paragraph style of the report's own, or `none`. A
        /// heading becomes a paragraph in it.
        #[serde(default)]
        style: Option<String>,
        /// Not for lists.
        #[serde(default)]
        align: Option<Align>,
        #[serde(default)]
        direction: Option<Direction>,
        /// `en`, `bn`, `ar` or `none`.
        #[serde(default)]
        language: Option<String>,
        /// Parts to make automatic again, or as the style has them.
        #[serde(default)]
        automatic: Vec<FormatPart>,
        /// 0 to 200.
        #[serde(default)]
        space_before_pt: Option<u16>,
        /// 0 to 200.
        #[serde(default)]
        space_after_pt: Option<u16>,
        /// Line spacing: 100 is single, 150 is 1.5 lines; 70 to 400.
        #[serde(default)]
        line_percent: Option<u16>,
        /// At the side the text starts at: 100 is 1 cm, 0 to 1000.
        #[serde(default)]
        indent_start_tenths_mm: Option<u16>,
        /// At the other side, 0 to 1000.
        #[serde(default)]
        indent_end_tenths_mm: Option<u16>,
        /// How much further in the first line starts, -500 to 500.
        #[serde(default)]
        first_line_tenths_mm: Option<i16>,
        /// On the same page as the block after it.
        #[serde(default)]
        keep_with_next: Option<bool>,
        /// All its lines on one page.
        #[serde(default)]
        keep_together: Option<bool>,
        /// Starts on a new page.
        #[serde(default)]
        page_break_before: Option<bool>,
        /// The colour behind it, `#RRGGBB`.
        #[serde(default)]
        shading: Option<String>,
    },
    /// Change the numbers or bullets of a list. A paragraph becomes a list
    /// first.
    FormatList {
        /// The list's ID.
        block: String,
        /// What the first item has before it: `1.`, `a)`, `(i)`, `1.1`, or
        /// one sign as a bullet, such as `–`.
        #[serde(default)]
        marker: Option<String>,
        /// Which items `marker` is for: 1 the list's own, 2 those under
        /// them, to 8.
        #[serde(default)]
        level: Option<usize>,
        /// The first number, 1 to 9999.
        #[serde(default)]
        start: Option<u16>,
        /// Goes on from the numbers of the list above.
        #[serde(default)]
        continues: Option<bool>,
    },
    /// Move an item of a list a level in, under the item above it, or out
    /// again, with the items under it. Name it by `words` or by `item`.
    MoveListItem {
        /// The list's ID.
        block: String,
        /// Words that only this item has.
        #[serde(default)]
        words: Option<String>,
        /// Its path, as in the `slot` of `find`.
        #[serde(default)]
        item: Vec<usize>,
        /// `true`: a level in. `false`: a level out.
        inwards: bool,
    },
    /// End the current typing step (the next edit starts a new one).
    SealStep,
    /// The texts saved with the report (standard paragraphs such as a
    /// disclaimer), to put in again. `edit` keeps one (`save_text`) and
    /// drops one (`remove_saved_text`).
    SavedTexts,
    /// The report's comments, resolved ones too (Phase TC). They are made and
    /// changed by edits (`add_comment`, `replace_comment`, `remove_comment`),
    /// and words name theirs in `marks.comments`.
    Comments,
    /// The works the report cites, how each is cited and the reference
    /// list (Phase 11). `edit` adds or changes one (`save_source`), drops
    /// one (`remove_source`) and sets `set_citation_style`; a citation is
    /// the inline `{ "type": "citation", "source": id, "pages": "12" }`, the
    /// list the block `{ "type": "bibliography" }`.
    Citations,
    /// The terms of the index, in its order, with how many places each is
    /// marked at (Phase 11). Words are marked by `marks.index` of their
    /// text, `{ "term": "Ratios", "sub": "LCR" }`; the block
    /// `{ "type": "index" }` lists the terms with their page numbers.
    IndexTerms,
    /// Put a copy of the saved text called `name` in the report, after the
    /// block `after` or at the end. One undo step.
    InsertSavedText {
        name: String,
        /// A block's id; without it, the end of the last section.
        #[serde(default)]
        after: Option<String>,
    },
    /// The free-layout sections with their pages, frames (from the back to the
    /// front, page by page), what each frame shows and when it is read
    /// (Phase 14).
    Frames,
    /// Add a section of one empty free-layout page, on the master page of the
    /// section it stands beside (Phase 14). `add_frame` then fills it.
    AddFreeLayout {
        /// The new section's id, made up by you.
        id: SectionId,
        #[serde(default)]
        title: Option<String>,
        /// The section it stands beside; without it, the last one, or with
        /// `before` the first one.
        #[serde(default)]
        section: Option<SectionId>,
        /// Before that section, as for a cover, and not after it.
        #[serde(default)]
        before: bool,
    },
    /// Put a frame on a free-layout page (Phase 14): a box with text, a
    /// picture, a chart, a table or an equation, or a drawn shape. What
    /// doesn't fit its height is cut off, or runs on to the frame that
    /// `continues` it, so look at it with `preview`.
    AddFrame { frame: Box<NewFrame> },
    /// Move, resize or restyle a frame, change its layer, its place in the
    /// reading order or what it holds (Phase 14). What is left out stays.
    ChangeFrame {
        frame: FrameId,
        change: Box<FrameChange>,
    },
    /// Let the text of one frame run on to another (Phase 15). What `to` holds
    /// is read after it. For a new, empty frame use `add_frame`'s `continues`.
    LinkFrames {
        /// A frame with blocks, or the last of the frames its text runs through.
        from: FrameId,
        /// On the same page or a later one.
        to: FrameId,
    },
    /// Take a frame out with what it shows (Phase 14). Text that runs through
    /// other frames too stays in those.
    DeleteFrame { frame: FrameId },
    /// Take a free-layout page out with all that is on it; its section goes
    /// with its last page (Phase 14).
    DeleteFramePage {
        section: SectionId,
        /// From 1.
        page: usize,
    },
    /// Crop, turn, border, size or place a picture, let the text go around a
    /// picture or chart, or size a chart (Phase 14). What is left out stays.
    SetFigure {
        block: BlockId,
        change: FigureChange,
    },
    /// Put a sidebar, pull quote or key figure beside the text of an ordinary
    /// page, level with the block `after`, and read after it (Phase 14).
    AddSidebar {
        /// The paragraph, heading or list it stands beside.
        after: BlockId,
        /// Paragraphs, headings and lists. Of a key figure, the first
        /// paragraph is the figure and the next ones say what it is.
        blocks: Vec<Block>,
        /// Which kind, with the look that the app's button gives it.
        #[serde(default)]
        text: SidebarText,
        /// A look of your own in place of that one, `text` included.
        #[serde(default)]
        look: Option<Sidebar>,
    },
    /// Change the look of a sidebar, or put blocks that stand together in one
    /// (Phase 14). For a block that is in a sidebar, all of it changes.
    SetSidebar {
        blocks: Vec<BlockId>,
        /// Its whole look; without it the blocks are ordinary text again.
        #[serde(default)]
        look: Option<Sidebar>,
    },
    /// Find `text` in the report: paragraphs, headings, lists, captions
    /// and footnotes, in reading order, whatever the formatting. Works for
    /// English, Bangla and Arabic. Live values, equations, table cells and
    /// titles are not searched, but `left` counts those that hold it.
    Find {
        text: String,
        /// Tell capital and small letters (and Arabic vowel marks) apart.
        #[serde(default)]
        match_case: bool,
        /// Not as part of a longer word.
        #[serde(default)]
        whole_words: bool,
    },
    /// The same search in `text`, which one of the app's own editors shows
    /// (the SQL Editor and the Steps Editor, Phase 13).
    FindInText {
        text: String,
        find: String,
        #[serde(default)]
        match_case: bool,
        #[serde(default)]
        whole_words: bool,
    },
    /// Replace what `find` finds with `with` (one line of plain text, may
    /// be empty): every match, or only the one at `at`. One undo step.
    /// The new text takes the formatting of the first letter it replaces.
    /// Table cells are changed with `calc_set_cell`.
    Replace {
        text: String,
        with: String,
        #[serde(default)]
        match_case: bool,
        #[serde(default)]
        whole_words: bool,
        /// A match's `at` from `find`; none when it is no longer there.
        #[serde(default)]
        at: Option<FindPlace>,
    },
    /// The tracked changes that wait to be accepted or rejected, in reading
    /// order. What stands together and was done by one person is one.
    Changes,
    /// Accept the tracked changes (or, with `accept` false, reject them):
    /// all of them, or only those whose `id` in `changes` is in `ids`. One
    /// undo step.
    SettleChanges {
        accept: bool,
        #[serde(default)]
        ids: Option<Vec<String>>,
    },
    /// Count the words and characters of the report (with its live values,
    /// captions and footnotes; not table cells, equations or titles), or of
    /// `text`.
    CountWords {
        #[serde(default)]
        text: Option<String>,
    },
    /// Check the spelling and the English grammar of the report's text
    /// (paragraphs, headings, lists, captions and footnotes), or only of
    /// these `blocks`. Spelling goes by the English (American and British),
    /// Bangla and Arabic dictionaries that come with DocuGrid, each word by
    /// its script; Bangla and Arabic grammar is not checked. Numbers,
    /// acronyms, addresses and the user's own words are left alone, and live
    /// values, table cells and titles are not checked. Fix an issue with
    /// `replace`: its `text`, `match_case` true, its `at`, and `with` one of
    /// its `fixes` (grammar) or of `spelling_suggestions` (spelling). A
    /// grammar rule can be wrong about a sentence: read it before a change.
    Proofread {
        #[serde(default)]
        blocks: Option<Vec<String>>,
        /// Leave the grammar out, which takes longer.
        #[serde(default)]
        spelling_only: bool,
    },
    /// Up to 8 spellings to use instead of `word`, the likeliest first.
    SpellingSuggestions { word: String },
    /// Accept a word as spelled: with `keep` it goes into the user's own
    /// dictionary, else only until the app closes. Answers like
    /// `writing_settings`.
    LearnWord { word: String, keep: bool },
    /// Leave `text` alone where the grammar `rule` finds it, until the app
    /// closes. Answers like `writing_settings`.
    IgnoreGrammar { rule: String, text: String },
    /// The user's writing settings: whether the text is checked while
    /// typing, for grammar too, which English is right, their own
    /// dictionary, AutoCorrect (Phase 11 part 5), the rulers and their
    /// units, the symbols used last, autosave and versions kept by saving
    /// (Phase WP), and which editor the window starts with (Phase 13).
    /// They belong to the user, not to the report. AutoCorrect works on
    /// typed letters only: text that a command puts in stays as given.
    WritingSettings,
    /// Change the writing settings given; `words` is the whole dictionary,
    /// `replacements` all of the user's own and `rules_off` every grammar
    /// rule that is off. Answers like `writing_settings`.
    SetWritingSettings {
        #[serde(default)]
        spelling: Option<bool>,
        #[serde(default)]
        grammar: Option<bool>,
        #[serde(default)]
        english: Option<English>,
        #[serde(default)]
        rules_off: Option<Vec<String>>,
        #[serde(default)]
        words: Option<Vec<String>>,
        #[serde(default)]
        quotes: Option<bool>,
        #[serde(default)]
        dashes: Option<bool>,
        #[serde(default)]
        replacements: Option<Vec<Replacement>>,
        #[serde(default)]
        ruler: Option<bool>,
        #[serde(default)]
        classic_editor: Option<bool>,
        #[serde(default)]
        units: Option<Units>,
        #[serde(default)]
        symbols: Option<Vec<String>>,
        #[serde(default)]
        autosave: Option<bool>,
        #[serde(default)]
        keep_versions: Option<bool>,
        #[serde(default)]
        name: Option<String>,
    },
    /// Undo the last change to the file, whatever it changed: the open
    /// document's text, Calc, charts, look, data or the list of documents.
    /// What was typed in another document is undone with that one open.
    /// Answers like `document`, with what was undone in `undone`.
    Undo,
    /// Redo the last undone change. A new change means that nothing can be
    /// redone.
    Redo,
    /// Live split preview: the first pages as SVG.
    Preview {
        #[serde(default = "default_preview_pages")]
        max_pages: u32,
        /// Layers to leave out of the preview (as a PDF viewer would).
        #[serde(default)]
        hidden_layers: Vec<PdfLayer>,
        /// Show the tracked changes, as `export_pdf` does with `changes`.
        #[serde(default)]
        changes: bool,
        /// Show the copy that a mail merge makes for one row of a table.
        #[serde(default)]
        merge_row: Option<MergeRow>,
    },
    /// Page view part 2: where each section and block lands in the PDF,
    /// and the page numbers it prints. Laid out like the PDF (no file).
    PageMap,
    /// The page editor (Phase 7): lay the document out on its pages again.
    /// Answers the pages' sizes and which pages changed since the last
    /// layout; their pictures come from `live_svgs`.
    LiveLayout {
        /// Lay out the text as it is with all tracked changes accepted,
        /// only to be looked at: places on these pages are not those in
        /// the report.
        #[serde(default)]
        accepted: bool,
    },
    /// The page editor, when typing pauses: start laying the document out
    /// again from nothing in the background. Answers `live_checking` while
    /// that runs (ask again); then like `live_layout` (with no warnings),
    /// with that layout shown if any page differed (`changed` is usually
    /// empty).
    LiveRecheck,
    /// The page editor: these pages (0-based, at most 20) as SVG.
    LiveSvgs { pages: Vec<usize> },
    /// The page editor: where a click at (`x`, `y`) points from the top
    /// left of `page` (0-based) puts the caret. With `blocks`, by the text of
    /// those alone: a click in a frame stays in the frame (Phase 14); with
    /// an `area`, what is in it: one of several linked frames (Phase 15).
    LiveCaret {
        page: usize,
        x: f64,
        y: f64,
        #[serde(default)]
        blocks: Vec<docugrid_ast::BlockId>,
        #[serde(default)]
        area: Option<docugrid_typeset::LiveArea>,
    },
    /// The page editor: the boxes to shade between two places that
    /// `live_caret` gave.
    LiveSelect { from: LivePos, to: LivePos },
    /// The page editor: where a key moves the caret from `pos` (a place
    /// `live_caret` or `live_move` gave), drawn at `at` (the box they
    /// gave). `goal` is the distance across the page that Up and Down aim
    /// for while pressed in a row.
    LiveMove {
        pos: LivePos,
        #[serde(default)]
        at: Option<docugrid_typeset::CaretBox>,
        step: docugrid_typeset::CaretMove,
        #[serde(default)]
        goal: Option<f64>,
    },
    /// The page editor: the document's text between two places, as plain
    /// text (to copy).
    LiveText { from: LivePos, to: LivePos },
    /// The page editor: the pictures and charts on these pages (0-based),
    /// to select and resize them (Phase 10 part 4).
    LiveFigures { pages: Vec<usize> },
    /// The page editor (Phase 11): the boxes of these matches of `find`
    /// on the pages, to mark them. At most 2,000.
    LiveMarks { places: Vec<FindPlace> },
    /// The page editor (Phase TC): where these blocks are on the pages, for
    /// the comments on a whole block. Answers `live_figures`, a box for each
    /// that is laid out: its picture, chart or equation, else its text on
    /// the first page it is on. With an `area`, what of them is in it.
    LiveBlocks {
        blocks: Vec<docugrid_ast::BlockId>,
        #[serde(default)]
        area: Option<docugrid_typeset::LiveArea>,
    },
    /// The page editor (Phase 11): what does not print on these pages
    /// (0-based): spaces, the ends of paragraphs and lines, breaks.
    LiveHidden { pages: Vec<usize> },
    /// The page editor (Phase TC): the tracked changes on these pages
    /// (0-based) that the text itself can't show: beside what something
    /// changed, blocks put in or taken out whole, ends of paragraphs and
    /// breaks.
    LiveChanges { pages: Vec<usize> },
    /// The page editor (Phase 11): check the text on these pages
    /// (0-based), as `proofread` does, and where to underline it.
    LiveProof {
        pages: Vec<usize>,
        #[serde(default)]
        spelling_only: bool,
    },
    /// The page editor: where a place on the pages is in the old editor
    /// (to carry on typing there).
    LiveEditPlace {
        block: String,
        slot: LiveSlot,
        inlines: Vec<usize>,
        offset: usize,
    },
    /// The page editor (Phase 9 part 1): where `offset` in a paragraph's
    /// or heading's text, counted as the old editor counts it (UTF-16
    /// units, each non-text inline 1), is on the pages. Answers like
    /// `live_caret`, with no caret when that text is not laid out. Part 3:
    /// `slot` picks a list item's text or a caption instead.
    LivePlace {
        block: String,
        #[serde(default)]
        slot: LiveSlot,
        offset: usize,
    },
    /// The page editor (Phase 10 part 1): the Calc cell behind a table
    /// cell on the pages (`row` 0 the header row, data rows from 1;
    /// `col` from 0), with what it holds as it would be typed.
    LiveCell {
        block: String,
        row: usize,
        col: usize,
    },
    /// The page editor was closed: give back its layout.
    LiveEnd,
    /// Export to PDF (asks where).
    ExportPdf {
        preset: Preset,
        /// Put content on switchable PDF layers (default on).
        #[serde(default = "default_true")]
        layers: bool,
        /// Layers that start switched off when the PDF is opened.
        #[serde(default)]
        hidden_layers: Vec<PdfLayer>,
        /// Draw the 1 mm sign-back corner marks (default on).
        #[serde(default = "default_true")]
        signback_marks: bool,
        /// Show the tracked changes, each in its author's colour (default:
        /// the final text, with all of them made).
        #[serde(default)]
        changes: bool,
        /// Export the documents of a group as one PDF, with one sign-back
        /// mark and one hash (default: the open document).
        #[serde(default)]
        group: Option<GroupExport>,
        /// Mail merge: export the open document once for each row of a
        /// table.
        #[serde(default)]
        merge: Option<MailMerge>,
    },
    /// Export an editable Word copy (asks where).
    ExportDocx {
        /// Keep the tracked changes, as Word's own (default: the final
        /// text, with all of them made).
        #[serde(default)]
        changes: bool,
        /// Export the documents of a group as one Word file (default: the
        /// open document).
        #[serde(default)]
        group: Option<GroupExport>,
        /// Mail merge: export the open document once for each row of a
        /// table.
        #[serde(default)]
        merge: Option<MailMerge>,
    },
    /// What a mail merge would take from a Calc table: its columns, which
    /// settings of the open document they fill, and a name for each row.
    MailMergeTable {
        table: String,
        /// The column that names the rows (default: the first).
        #[serde(default)]
        name_by: Option<String>,
    },
    /// Print the PDF the export would make, of the open document or of a
    /// group, from the Windows print dialog (asks for the printer, pages
    /// and copies). People only.
    Print {
        /// Draw the 1 mm sign-back corner marks (default on).
        #[serde(default = "default_true")]
        signback_marks: bool,
        /// Show the tracked changes (default: the final text).
        #[serde(default)]
        changes: bool,
        /// Print the documents of a group, as its one PDF would have them
        /// (default: the open document).
        #[serde(default)]
        group: Option<GroupExport>,
        /// Mail merge: print the open document once for each row of a
        /// table, as one job.
        #[serde(default)]
        merge: Option<MailMerge>,
    },
    /// Sign-back Review Studio, step 1: pick the exported PDF that was
    /// printed and signed, or a signed PDF that was printed and signed
    /// again: its next sign-back round. The scans of an earlier PDF leave the studio; in
    /// the app, a review of this PDF kept from before comes back.
    SignbackOpenPdf,
    /// The reviews kept on this PC, the last one worked on first.
    SignbackReviews,
    /// Go on with a review of `signback_reviews` by its `id`; answers like
    /// `signback_open_pdf`.
    SignbackOpenReview { id: String },
    /// Delete a kept review; answers with those left.
    SignbackDropReview { id: String },
    /// The PDF and the scans in the studio now, without their pictures.
    SignbackState,
    /// One scan in the studio with its pictures, as `signback_add_scan`
    /// gave it, and its ink as it is now.
    SignbackShowScan { scan: u32 },
    /// Step 1: pick a scan or photo of a signed page and check it against
    /// the PDF. `page` (1-based) skips the search for the page. The scan is
    /// lined up by the corner marks of a DocuGrid export, and by the print on
    /// the page for any other PDF, which is a weaker check (`lined_up_by`
    /// and `notes` say so). `line_up`: `marks` or `content` picks one. When
    /// the answer is an error with `alike_pages`, ask the person which of
    /// them it is; with `line_up`, the scan can be tried that way. `again`
    /// tries the scan that was refused last, with no file to pick. With
    /// `by_hand` in the error, the scan can be lined up by hand: `spots`
    /// gives 3 or 4 places found on both the page and the scan
    /// (`signback_refused_scan` shows them), with `page` and `again`; the
    /// print still has to agree with them, and it is a weaker check.
    SignbackAddScan {
        #[serde(default)]
        page: Option<u32>,
        #[serde(default)]
        line_up: Option<LineUpBy>,
        #[serde(default)]
        again: bool,
        #[serde(default)]
        spots: Vec<ScanSpot>,
    },
    /// The scan refused last and a page of the PDF, as pictures with their
    /// sizes, to find the same places on both for lining up by hand. `page`
    /// (1-based) is needed when the PDF has more than one.
    SignbackRefusedScan {
        #[serde(default)]
        page: Option<u32>,
    },
    /// Step 2: clear specks from a scan's ink with brush strokes.
    SignbackErase {
        scan: u32,
        strokes: Vec<BrushStroke>,
    },
    /// Step 2: take back the last brush stroke.
    SignbackUndoErase { scan: u32 },
    /// Drop a scan from the studio.
    SignbackRemoveScan { scan: u32 },
    /// Step 3: merge the ink and save the signed PDF (asks where). Say yes
    /// only for what a person looked at: `accept_findings` for pages with
    /// tamper warnings, `accept_weaker_check` for scans lined up by content,
    /// `accept_signature_break` for a PDF with `digital_signatures`. Without
    /// one that is needed, nothing is saved and the answer names it.
    SignbackSave {
        #[serde(default)]
        accept_findings: bool,
        #[serde(default)]
        accept_weaker_check: bool,
        #[serde(default)]
        accept_signature_break: bool,
    },
    /// Open the signed PDF that `signback_save` just wrote, for the next
    /// sign-back round; answers like `signback_open_pdf`.
    SignbackNextRound,
    /// Pick a signed PDF and check its sign-back record.
    SignbackVerify,
    /// Current values of Data Pill references.
    ResolvePills { references: Vec<String> },
    /// Inline sparklines drawn from what Calc holds now, as SVG.
    DrawSparklines { sparklines: Vec<Sparkline> },
    /// Check a LaTeX equation (and its `{{pill}}` placeholders). With
    /// `draw`, also draw it as it looks in that place of the report.
    CheckEquation {
        latex: String,
        #[serde(default)]
        draw: Option<docugrid_typeset::EquationPlace>,
    },
    /// Fonts the typesetter has: bundled, and installed on this PC; and how
    /// the file holds those that the report uses.
    Fonts,
    /// Keep the PC's fonts whole in the report's file (`true`), for others to
    /// go on writing with them on a PC that lacks them, or only the letters
    /// that the report uses (`false`, as for a new report), which makes a
    /// much smaller file. It is done at the next save, as far as this PC has
    /// the fonts: `notes` say what comes of it, font by font.
    SetWholeFonts { on: bool },
    /// Keep all the pixels of pictures added from now on (`true`), or only
    /// as many as the report's largest page can show at 300 dots an inch
    /// (`false`, as for a new report), which makes a much smaller file.
    /// Pictures already in the report stay as they are.
    SetFullPictures { on: bool },
    /// Set the document font for body text and headings (`None` or empty:
    /// Noto Sans).
    SetDocumentFont {
        font: Option<String>,
        #[serde(default)]
        scope: LookScope,
    },
    /// Break long English words at the end of a line with a hyphen, in the
    /// whole report (Phase WP), or only in justified text (`false`).
    SetHyphenation {
        on: bool,
        #[serde(default)]
        scope: LookScope,
    },
    /// Change the report's look: the font, sizes and colours of its text and
    /// headings, and whether headings are numbered (Phase 12). What is left
    /// out stays as it is. `type_look` in the state has them.
    SetReportLook {
        look: ReportLook,
        #[serde(default)]
        scope: LookScope,
    },
    /// Change the report's own style `id`, name included, or without `id`
    /// add a new one (Phase 12). The text that uses it follows. The styles
    /// are in the state, by the ids that the text names them by. For the
    /// open document alone, `style` is how the file's style `id` looks in
    /// it; its name and kind are the file's.
    SaveStyle {
        #[serde(default)]
        id: Option<StyleId>,
        style: Box<OwnStyle>,
        #[serde(default)]
        scope: LookScope,
    },
    /// Take a style away; text that uses it looks as without it.
    RemoveStyle { id: StyleId },
    /// Take back what the open document changes of the file's look (Phase
    /// MD): of the style `style`, or without it of the report's look.
    FollowFileLook {
        #[serde(default)]
        style: Option<StyleId>,
    },
    /// Replace a Master Page's running header or footer (Phase 10 part 3:
    /// edited in place on the pages). Every section on that Master Page
    /// shows it. `pages` says which of its pages (Phase WP): the first page
    /// and even pages take one only when page setup gives them their own.
    SetRunning {
        master_page: String,
        part: RunningPlace,
        #[serde(default)]
        pages: RunningPages,
        running: Running,
    },
    /// Page setup (Phase WP): change a Master Page, so every section on it,
    /// or make a copy of it called `new_name` with the changes. `section`
    /// puts that section on the page. `all_pages` changes the others too.
    /// One undo step.
    SetPageSetup {
        master_page: String,
        #[serde(default)]
        setup: Box<PageSetup>,
        #[serde(default)]
        new_name: Option<String>,
        #[serde(default)]
        section: Option<String>,
        /// What to set on every Master Page of the report as well, such as
        /// a watermark on all pages; without a `label`.
        #[serde(default)]
        all_pages: Option<Box<PageSetup>>,
    },
    /// Pick a picture, import it into the document and return it. One with
    /// more pixels than the page can show is made smaller (see
    /// `set_full_pictures`), and `note` says so. `as_shapes` redraws a simple
    /// logo as shapes, which stay sharp at any size.
    InsertImage {
        #[serde(default)]
        as_shapes: bool,
    },
    /// Import a picture given as bytes (one pasted into the report) into
    /// the document and return it: PNG, JPEG or SVG, as base64. An `image`
    /// block then shows it. It is made smaller as with `insert_image`, and
    /// `as_shapes` does the same.
    AddImage {
        data_base64: String,
        #[serde(default)]
        as_shapes: bool,
    },
    /// A picture already in the document.
    Asset { name: String },
    /// Open an `https:` or `mailto:` link in the system browser.
    OpenLink { url: String },
    /// Sheets and tables for the Calc navigator and the pill picker.
    CalcOverview,
    /// A window of cells.
    CalcCells {
        sheet: String,
        top: i32,
        left: i32,
        rows: i32,
        cols: i32,
    },
    /// Set one cell from what the user typed (`=` starts a formula).
    CalcSetCell {
        sheet: String,
        row: i32,
        col: i32,
        input: String,
    },
    /// Add a sheet.
    CalcAddSheet { name: String },
    /// Show or hide a sheet in the navigator.
    CalcSetSheetHidden { sheet: String, hidden: bool },
    /// Blocks and charts that use a table.
    CalcReferencedBy { table: String },
    /// Write a block of cells from what was typed or pasted (tab-separated
    /// text split by the UI; `=` starts a formula). At most 10,000 cells.
    CalcSetCells {
        sheet: String,
        top: i32,
        left: i32,
        rows: Vec<Vec<String>>,
    },
    /// Clear values and formulas in a range.
    CalcClear { sheet: String, range: CellRange },
    /// Copy (or, with `cut`, mark for moving) a range of cells for
    /// `calc_paste`: formulas, values and formatting. Nothing changes yet.
    /// Answers the shown text for the system clipboard. At most 10,000
    /// cells.
    CalcCopy {
        sheet: String,
        range: CellRange,
        #[serde(default)]
        cut: bool,
    },
    /// Paste the cells of the last `calc_copy` with their top-left corner
    /// at (`top`, `left`). Formulas' A1 references move as in Excel; a cut
    /// moves the cells and empties where they were, and can be pasted once.
    CalcPaste {
        sheet: String,
        top: i32,
        left: i32,
        #[serde(default)]
        mode: PasteMode,
        #[serde(default)]
        transpose: bool,
    },
    /// Undo the last change to Calc or a chart, with all else that it
    /// changed. Refused when a later step changed one of those things too;
    /// `undo` takes the steps in order.
    CalcUndo,
    /// Redo the last undone change to Calc or a chart.
    CalcRedo,
    /// Make a table from a range, or a blank one at the range's corner.
    CalcCreateTable {
        sheet: String,
        range: CellRange,
        name: String,
        /// The first row holds the column names.
        #[serde(default)]
        header: bool,
        /// Make a blank table of this size instead.
        #[serde(default)]
        blank: Option<BlankTable>,
    },
    /// Where a sheet, table or named cell is used.
    CalcImpact { target: CalcTarget },
    /// Rename a sheet (formulas that use it follow).
    CalcRenameSheet { sheet: String, name: String },
    /// Delete a sheet.
    CalcDeleteSheet { sheet: String },
    /// Copy a sheet, placed after it.
    CalcDuplicateSheet { sheet: String },
    /// Move one place left (`-1`) or right (`1`).
    CalcMoveSheet { sheet: String, by: i32 },
    /// Tab colour `#RRGGBB`, or none.
    CalcSetSheetColor {
        sheet: String,
        color: Option<String>,
    },
    /// Rename a table (formulas that use it follow).
    CalcRenameTable { table: String, name: String },
    /// Delete a table; `keep_cells` leaves its cells in the sheet.
    CalcDeleteTable {
        table: String,
        #[serde(default)]
        keep_cells: bool,
    },
    /// Keep the cells, drop the table (formulas are fixed to their cells).
    CalcConvertTable { table: String },
    /// Change a table's size: data rows and columns.
    CalcResizeTable {
        table: String,
        rows: i32,
        columns: i32,
    },
    /// Add or delete a table's data row or column from the pages, as one
    /// Calc step. `row` is the data row (1-based; 0, the column names, takes
    /// column edits and a row below them) and `col` the column (0-based)
    /// of the cell it is made from.
    CalcTableEdit {
        table: String,
        edit: TableEdit,
        row: i32,
        col: usize,
    },
    /// Name a cell or range (`scope` limits it to one sheet).
    CalcDefineName {
        name: String,
        #[serde(default)]
        scope: Option<String>,
        refers_to: String,
    },
    /// Rename a named cell and change what it points at.
    CalcUpdateName {
        name: String,
        new_name: String,
        refers_to: String,
    },
    /// Delete a named cell.
    CalcDeleteName { name: String },
    /// Find what was typed in the name box.
    CalcLocate { sheet: String, text: String },
    /// Insert (`count` > 0) rows above `at`.
    CalcInsertRows { sheet: String, at: i32, count: i32 },
    /// Delete `count` rows starting at `at`.
    CalcDeleteRows { sheet: String, at: i32, count: i32 },
    /// Insert (`count` > 0) columns left of `at`.
    CalcInsertColumns { sheet: String, at: i32, count: i32 },
    /// Delete `count` columns starting at `at`.
    CalcDeleteColumns { sheet: String, at: i32, count: i32 },
    /// Column width or row height in pixels.
    CalcSetSize {
        sheet: String,
        columns: bool,
        from: i32,
        to: i32,
        size: f64,
    },
    /// Hide or show columns (or rows when `columns` is false) `from` to `to`.
    CalcSetHidden {
        sheet: String,
        columns: bool,
        from: i32,
        to: i32,
        hidden: bool,
    },
    /// Freeze the top rows and left columns (0 to unfreeze).
    CalcFreeze {
        sheet: String,
        rows: i32,
        columns: i32,
    },
    /// Number format, bold, italic, colours, borders or alignment for a range.
    CalcFormat {
        sheet: String,
        range: CellRange,
        change: FormatChange,
    },
    /// Merge the cells of a range (all in one, or each row) or split them.
    /// The first content among them stays. A merge can't cross the edge of a
    /// table or its row of column names.
    CalcMerge {
        sheet: String,
        range: CellRange,
        change: MergeChange,
    },
    /// Functions used in formulas that the engine does not have.
    CalcUnsupported,
    /// Draw a chart spec (Chart Creator live preview).
    ChartRender { spec: ChartSpec },
    /// Draw a chart stored in the document.
    ChartSvg { id: String },
    /// A chart spec built from calculation table columns.
    ChartFromTable {
        table: String,
        kind: ChartKind,
        #[serde(default)]
        category_column: Option<String>,
        series_columns: Vec<SeriesColumn>,
        /// Leave out "Total" rows made by a Group step's totals.
        #[serde(default)]
        skip_totals: bool,
    },
    /// A stored chart's spec and binding (for Edit chart).
    ChartGet { id: String },
    /// A chart spec built from a Data Panel view's columns (the view is
    /// run, up to the chart's point limit).
    ChartFromView {
        view: String,
        kind: ChartKind,
        #[serde(default)]
        category_column: Option<String>,
        series_columns: Vec<SeriesColumn>,
        /// Leave out "Total" rows made by a Group step's totals.
        #[serde(default)]
        skip_totals: bool,
    },
    /// Store a chart (new when `id` is absent); returns its ID for a Chart
    /// block. With a binding the chart stays live.
    ChartSave {
        #[serde(default)]
        id: Option<String>,
        spec: ChartSpec,
        #[serde(default)]
        binding: Option<ChartBinding>,
    },
    /// Every chart in the file, for the Charts panel.
    ChartList,
    /// Give a chart a name (empty clears it).
    ChartRename { id: String, name: String },
    /// Copy a chart (spec and live link); answers with the new ID.
    ChartDuplicate { id: String },
    /// Delete a chart. A chart placed in the document is deleted only with
    /// `remove_from_document`, which removes its blocks in the same undo
    /// step.
    ChartDelete {
        id: String,
        #[serde(default)]
        remove_from_document: bool,
    },
    /// Make a Calc table for the document on the "Document tables" sheet:
    /// blank (`columns` x `rows`) or from pasted cells.
    DocNewTable {
        name: String,
        #[serde(default)]
        columns: i32,
        #[serde(default)]
        rows: i32,
        /// Pasted cells, tab-separated text already split by the UI.
        #[serde(default)]
        cells: Option<Vec<Vec<String>>>,
        /// The first pasted row holds the column names.
        #[serde(default)]
        header: bool,
    },
    /// Sources, pipelines and Trust Gate state.
    DataState,
    /// Pick a file and link it as a source (with a pipeline for it).
    DataAddFile { format: FileFormat },
    /// Add pasted text as a source (kept for this session only until it is
    /// sent to a Calc table).
    DataPaste { name: String, text: String },
    /// Remove a source and the pipelines reading it, or (given a view's
    /// pipeline ID) that view; views built on what goes are removed too.
    DataRemoveSource { source: String },
    /// A new view on another pipeline's output, with its own name and steps
    /// (the pivot table builder makes these).
    DataAddView {
        input: String,
        name: String,
        #[serde(default)]
        steps: Vec<PipelineStep>,
        /// The pivot table builder's layout, kept for Edit pivot.
        #[serde(default)]
        pivot: Option<PivotLayout>,
    },
    /// The columns that a pivot table on a table or view can use: its own,
    /// and those of the tables linked to it.
    PivotFields {
        /// A Calc table or Data view, by name.
        from: String,
        /// Also list the values in this column, 50 at most, to filter by.
        #[serde(default)]
        values_of: Option<String>,
        /// The pivot table on it that is to be changed: columns of linked
        /// tables keep the names that they have there.
        #[serde(default)]
        pivot: Option<String>,
    },
    /// The rows behind one figure of a pivot table: those that it was worked
    /// out from. Nothing changes. `row` has the figure's row labels, the
    /// outermost first: all of them for a row, fewer for a subtotal, none for
    /// the grand total. `column` is its column, as `add_pivot` names them.
    /// The answer's `value` counts all `total` rows, however few are given.
    PivotRows {
        /// The pivot table, by name.
        pivot: String,
        /// The labels of its row: `["East", "Jan"]`.
        #[serde(default)]
        row: Vec<String>,
        /// Its column: "Sum of Amount", or "Jan". It can be left out when
        /// there is only one.
        #[serde(default)]
        column: Option<String>,
        /// Which table's rows to show, when the figure sums up a linked
        /// table: one of `tables` in the answer.
        #[serde(default)]
        table: Option<String>,
        /// How many rows to pass over.
        #[serde(default)]
        offset: u64,
        /// How many to give: 100 unless this says otherwise, 200 at most.
        #[serde(default)]
        limit: Option<u32>,
    },
    /// Which figure of a pivot table a cell of Calc shows, by the names that
    /// `pivot_rows` takes: what a double-click asks.
    PivotFigure { sheet: String, row: i32, col: i32 },
    /// Make a pivot table: a Data view that sums up a table or view.
    /// `values` say what to work out: "Sum of Amount", "Count". Then
    /// `data_send_to_calc`, with its `view`, makes a table for the report.
    AddPivot {
        /// A table or view, by name.
        from: String,
        /// Its name.
        #[serde(default)]
        name: Option<String>,
        /// Columns whose values become the rows. Groups: "Date by month" (or
        /// year, quarter, month name, week, day), "Amount by 1000", "Amount
        /// by 0, 1000, 5000".
        #[serde(default)]
        rows: Vec<String>,
        /// The same, for columns.
        #[serde(default)]
        columns: Vec<String>,
        /// Sum, Average, Count, Distinct count, Min, Max, Median, Standard
        /// deviation, Variance, Product, First or Last, "of" and a column.
        /// After "as", how it is shown: share of grand total (or row, column,
        /// parent total), difference (or % difference) from Month = Jan, rank,
        /// rank smallest first, running total in Month.
        #[serde(default)]
        values: Vec<String>,
        /// Rows that count: a column and the values to `keep`, or the
        /// document `setting` whose value to keep.
        #[serde(default)]
        filters: Vec<PivotFilter>,
        /// Total rows: `grand` (at the end) or `subtotals` (in each group
        /// too).
        #[serde(default)]
        totals: GroupTotals,
        /// With `subtotals`: each stands above its group, not below it.
        #[serde(default)]
        subtotals_on_top: bool,
        /// With `columns`: a Total column too.
        #[serde(default)]
        total_column: bool,
        /// Number formats: "Count: thousands" (or number, percent, taka,
        /// accounting, #,##0.0).
        #[serde(default)]
        formats: Vec<String>,
        /// The look in the report: `tabular`, a column for each of `rows`;
        /// `outline`, with a row for each group's name too; or `compact`, all
        /// in one column. The Calc table always keeps every row and label.
        #[serde(default)]
        form: PivotForm,
        /// False: a group's label stands only in its first row.
        #[serde(default = "default_true")]
        repeat_labels: bool,
        /// A blank line after each group, in the report.
        #[serde(default)]
        blank_lines: bool,
        /// The order: "Branch by Sum of Amount" (largest first), "Branch by
        /// Count, smallest first", "Month descending".
        #[serde(default)]
        sort: Vec<String>,
        /// Keep: "Branch top 10 by Count" (or bottom), "Branch where
        /// Count > 5", "Branch contains Dhaka" (or begins with), "Date >=
        /// 2026-01-01", "Amount between 1 and 5".
        #[serde(default)]
        conditions: Vec<String>,
        /// Fields worked out from sums: "Profit = Sales - Cost". Then put
        /// "Profit" in `values`.
        #[serde(default)]
        calculated_fields: Vec<String>,
    },
    /// Change a pivot table; what is left out stays as it is. Charts that read
    /// it follow; a Calc table made from it does with `refresh_all`.
    ChangePivot {
        /// The pivot table's name.
        pivot: String,
        /// Another table or view to read.
        #[serde(default)]
        from: Option<String>,
        /// A new name.
        #[serde(default)]
        name: Option<String>,
        /// All its rows, columns, values, filters or formats, as in `add_pivot`.
        #[serde(default)]
        rows: Option<Vec<String>>,
        #[serde(default)]
        columns: Option<Vec<String>>,
        #[serde(default)]
        values: Option<Vec<String>>,
        #[serde(default)]
        filters: Option<Vec<PivotFilter>>,
        #[serde(default)]
        totals: Option<GroupTotals>,
        #[serde(default)]
        subtotals_on_top: Option<bool>,
        #[serde(default)]
        total_column: Option<bool>,
        #[serde(default)]
        formats: Option<Vec<String>>,
        #[serde(default)]
        form: Option<PivotForm>,
        #[serde(default)]
        repeat_labels: Option<bool>,
        #[serde(default)]
        blank_lines: Option<bool>,
        /// All the groups that are closed in the report, by name: `East`, or
        /// `East > Gulshan` for a group in a group. They show only their
        /// subtotal. An empty list opens all.
        #[serde(default)]
        closed: Option<Vec<String>>,
        /// The whole order or all conditions, as in `add_pivot`; an empty list
        /// takes them off.
        #[serde(default)]
        sort: Option<Vec<String>>,
        #[serde(default)]
        conditions: Option<Vec<String>>,
        /// All its calculated fields, as in `add_pivot`.
        #[serde(default)]
        calculated_fields: Option<Vec<String>>,
    },
    /// Replace a view's name, steps and pivot layout (Edit pivot). Charts
    /// that read the view are refreshed.
    DataUpdateView {
        view: String,
        name: String,
        #[serde(default)]
        steps: Vec<PipelineStep>,
        #[serde(default)]
        pivot: Option<PivotLayout>,
    },
    /// Replace a pipeline's Applied Steps.
    DataSetSteps {
        pipeline: String,
        steps: Vec<PipelineStep>,
        /// Steps switched off, by position.
        #[serde(default)]
        off: Vec<usize>,
    },
    /// A pipeline's Applied Steps as text, each step ending in `;`, for the
    /// Steps Editor (part 4b-7b).
    DataStepsText { pipeline: String },
    /// Replace a pipeline's Applied Steps with steps read from text. A line
    /// that cannot be read is refused with its number, and nothing changes.
    DataSetStepsText { pipeline: String, text: String },
    /// Close the app window after the person said unsaved changes may go
    /// (release 0.0.1). Only the desktop shell can do this; the app core
    /// refuses it.
    CloseWindow,
    /// Open the SQL editor or the Steps Editor in a window of its own (part
    /// 4b-7c). Only the desktop shell can do this: it builds the window with
    /// the same guards as the main one. The app core refuses it.
    OpenEditorWindow {
        editor: EditorWindow,
        /// The view whose steps the Steps Editor shows.
        #[serde(default)]
        pipeline: Option<String>,
    },
    /// The Steps Editor's Tidy button: reads the text and writes it back
    /// laid out tidily. Nothing is saved; text that cannot be read is refused
    /// with its line number.
    DataTidyStepsText { pipeline: String, text: String },
    /// One page of a pipeline's output.
    DataPreview {
        pipeline: String,
        #[serde(default)]
        offset: u64,
        #[serde(default = "default_preview_rows")]
        limit: u32,
        /// Run only the first `upto` steps (preview up to a step).
        #[serde(default)]
        upto: Option<usize>,
    },
    /// Use a Calc table as a data source.
    DataAddCalcSource { table: String },
    /// Distinct values of a column (for Pivot's Find values), after the
    /// first `upto` steps; at most 50.
    DataDistinct {
        pipeline: String,
        column: String,
        #[serde(default)]
        upto: Option<usize>,
        /// Steps run after those before listing (a joined pivot key, say).
        #[serde(default)]
        steps: Vec<PipelineStep>,
    },
    /// Link two tables (part 4b-7d): `many_column` of `many` matches
    /// `one_column` of `one`, whose values should each appear once.
    DataAddRelationship {
        many: String,
        many_column: String,
        one: String,
        one_column: String,
        #[serde(default)]
        kind: Cardinality,
    },
    /// Remove a link (refused while a table reads columns through it).
    DataRemoveRelationship { relationship: String },
    /// How well two columns match, before they are linked: rows of `many`,
    /// how many find a match, and how many values of `one` repeat.
    DataCheckRelationship {
        many: String,
        many_column: String,
        one: String,
        one_column: String,
    },
    /// How many rows a Join step matches: the join is step `step`.
    DataJoinSummary { pipeline: String, step: usize },
    /// The names Data views have in SQL (part 4b-6a).
    DataSqlTables,
    /// The function names SQL may call, for the SQL editor's completion
    /// list (part 4b-7).
    DataSqlFunctions,
    /// Undo the last SQL change to a SQL table (part 4b-6b). Refused when a
    /// later step changed the data too; `undo` takes the steps in order.
    DataSqlUndo,
    /// The SQL change log.
    DataSqlLog,
    /// Empty the SQL change log.
    DataSqlClearLog,
    /// The statements kept in the file's SQL history, newest first, without
    /// their results.
    DataSqlHistory,
    /// Empty the SQL history.
    DataSqlClearHistory,
    /// Check and run one SQL statement: a read of the Data views, or a
    /// change to a SQL table (part 4b-6b).
    DataSqlRun {
        sql: String,
        #[serde(default = "default_sql_rows")]
        limit: u32,
        /// Time limit in seconds (5 to 300; 30 when absent).
        #[serde(default)]
        timeout_secs: Option<u32>,
        /// Keep the statement in the file's SQL history, where people find
        /// it again. Anyone who gets the file can read it.
        #[serde(default)]
        keep: bool,
    },
    /// Summarise every column (filled, empty, distinct, lowest, highest)
    /// after the first `upto` steps.
    DataSummary {
        pipeline: String,
        #[serde(default)]
        upto: Option<usize>,
    },
    /// Rename a source (its display name).
    DataRenameSource { source: String, name: String },
    /// Copy a pipeline's output into a calculation table.
    DataSendToCalc {
        /// The Data view: its ID, name or SQL name.
        pipeline: String,
        table: String,
    },
    /// Approve one linked file for this session.
    TrustApprove { source: String },
    /// Approve every linked file for this session.
    TrustApproveAll,
    /// Re-run every pipeline that feeds a table (refused while any linked
    /// file waits for approval).
    RefreshAll,
    /// Strength of a candidate passphrase.
    PassphraseStrength { passphrase: String },
    /// A generated 8-word passphrase.
    GeneratePassphrase,
    /// Protect the document from the next save on.
    Protect {
        passphrase: String,
        /// Also create a keyfile (asks where to save it).
        #[serde(default)]
        keyfile: bool,
    },
    /// Remove protection from the next save on.
    Unprotect,
    /// Security posture for the rail's shield.
    Security,
    /// What agents did to the open file through `dgd` (part 6-3).
    AgentLog,
}

fn default_preview_pages() -> u32 {
    3
}

fn default_preview_rows() -> u32 {
    50
}

fn default_sql_rows() -> u32 {
    1000
}

/// Export presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Preset {
    /// 300 DPI, JPEG quality 85.
    Print,
    /// 150 DPI, JPEG quality 78.
    Digital,
    /// For a print shop: 300 DPI, JPEG quality 92, 3 mm of bleed round the
    /// page and crop marks. It has no sign-back marks.
    PrintShop,
}

/// How the documents of a group are put in one file (Phase MD).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct GroupExport {
    /// The group's name (default: the group of the open document).
    #[serde(default)]
    pub name: Option<String>,
    /// The title of the file and its cover (default: the group's name).
    #[serde(default)]
    pub title: Option<String>,
    /// Whether page, heading, table and figure numbers start again in each
    /// document.
    #[serde(default)]
    pub numbers: GroupNumbers,
    /// Put a cover with the title in front.
    #[serde(default)]
    pub cover: bool,
    /// Put a contents list of the documents in front; with numbers that run
    /// on, their headings are in it too.
    #[serde(default)]
    pub contents: bool,
}

/// The numbers of the pages, headings, tables and figures of a group.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum GroupNumbers {
    /// They start again in each document.
    #[default]
    Restart,
    /// They run on through the group.
    RunOn,
}

/// Mail merge (Phase MD): the open document once for each row of a Calc
/// table. A document setting with the name of a column has the row's value in
/// that copy; so has all that reads it. Empty rows are passed over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct MailMerge {
    /// The Calc table.
    pub table: String,
    /// The column that names the files, or the bookmarks in one file
    /// (default: the first).
    #[serde(default)]
    pub name_by: Option<String>,
    /// Put all the copies in one file, each with its own page numbers
    /// (default: a file for each row, beside the one asked for and called
    /// after it and the row).
    #[serde(default)]
    pub one_file: bool,
}

/// One row of a mail merge's table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct MergeRow {
    pub table: String,
    /// Which one, from 0, as `mail_merge_table` lists them.
    pub row: usize,
}

/// A place on the page editor's pages: the piece of text (`run`, in
/// reading order) and the byte offset in it. Valid until the next
/// `live_layout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LivePos {
    pub run: usize,
    pub offset: usize,
}

/// Which text of a block a place on the pages is in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum LiveSlot {
    /// A paragraph's or heading's text.
    #[default]
    Body,
    /// A list item's text, by its path.
    Item(Vec<usize>),
    /// A table's, chart's or picture's caption.
    Caption,
    /// A table cell (Phase 10 part 1): row 0 the header row, data rows
    /// from 1; columns from 0.
    Cell { row: usize, col: usize },
}

/// Where a match of `find` is. `start` and `end` count UTF-16 units, and
/// everything that is not text (a live value, a footnote) as one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FindPlace {
    pub block: String,
    #[serde(default)]
    pub slot: LiveSlot,
    /// In a footnote: where the footnote is in the slot's text, counted
    /// the same way; `start` and `end` are then in the footnote's text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footnote: Option<usize>,
    pub start: usize,
    pub end: usize,
}

/// A frame's background, outline and inner margin; what is left out it has
/// none of.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FrameStyle {
    #[serde(default)]
    pub fill: Option<Color>,
    #[serde(default)]
    pub line: Option<FrameLine>,
    /// In tenths of a millimetre, 0 to 200.
    #[serde(default)]
    pub inset: u16,
}

/// Where a frame goes among the layers of its page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum LayerMove {
    Front,
    Back,
    /// One step to the front.
    Forward,
    /// One step to the back.
    Backward,
}

/// A frame to add: `blocks` or a `shape`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct NewFrame {
    /// The new frame's id, made up by you.
    pub id: FrameId,
    /// A free-layout section.
    pub section: SectionId,
    /// From 1; the number after the last page adds a page.
    pub page: usize,
    /// In tenths of a millimetre from the paper's top left corner.
    pub rect: Rect,
    /// New blocks that it shows, with ids of their own.
    #[serde(default)]
    pub blocks: Vec<Block>,
    /// Decoration, which is not read aloud.
    #[serde(default)]
    pub shape: Option<Shape>,
    /// In place of blocks or a shape: the frame whose text runs on to this one
    /// where it doesn't fit, on this page or an earlier one.
    #[serde(default)]
    pub continues: Option<FrameId>,
    #[serde(default)]
    pub look: FrameStyle,
    /// Without it, in front of all others.
    #[serde(default)]
    pub layer: Option<LayerMove>,
    /// A frame of the page that is read after this one; without it, this one
    /// is read last on its page.
    #[serde(default)]
    pub read_before: Option<FrameId>,
}

/// What to change of a frame.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FrameChange {
    /// In tenths of a millimetre from the paper's top left corner.
    #[serde(default)]
    pub rect: Option<Rect>,
    /// Another page of its section, from 1; the number after the last adds one.
    #[serde(default)]
    pub page: Option<usize>,
    /// Its whole look: what this leaves out it no longer has.
    #[serde(default)]
    pub look: Option<FrameStyle>,
    /// A locked frame isn't moved, resized or deleted.
    #[serde(default)]
    pub locked: Option<bool>,
    #[serde(default)]
    pub layer: Option<LayerMove>,
    /// The frame of the page that is read right after it.
    #[serde(default)]
    pub read_before: Option<FrameId>,
    /// All that it shows from now on: a block with the id of one it has takes
    /// that one's place, and those not named go.
    #[serde(default)]
    pub blocks: Option<Vec<Block>>,
}

/// What to change of a picture or a chart.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FigureChange {
    #[serde(default)]
    pub place: Option<Placement>,
    /// The text after it goes around it. A centred one goes to the right, a
    /// chart gets half width, and a picture of its own size or wider than 60
    /// percent gets 50. `place: center` ends it.
    #[serde(default)]
    pub wrap: Option<bool>,
    /// A picture's width in percent of the column, 10 to 100; 0 is its own
    /// size.
    #[serde(default)]
    pub width: Option<u8>,
    #[serde(default)]
    pub chart_width: Option<ChartWidth>,
    /// What to hide at each edge of a picture, in thousandths of its size; all
    /// 0 shows the whole of it. The hidden part stays in the .dgd file.
    #[serde(default)]
    pub crop: Option<Crop>,
    /// A picture's turn in degrees, clockwise; 0 is upright.
    #[serde(default)]
    pub rotate: Option<i32>,
    /// A line round a picture, `width` in tenths of a millimetre; 0 takes it
    /// away.
    #[serde(default)]
    pub border: Option<FrameLine>,
}

/// A free-layout section, as agents see it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FrameSectionView {
    pub section: SectionId,
    pub title: Option<String>,
    /// The paper's width and height.
    pub paper_mm: Option<(f64, f64)>,
    /// How many pages it has.
    pub pages: usize,
    pub frames: Vec<FrameView>,
    /// Frames over each other whose layers say one thing and the reading order
    /// another: the first of each pair is drawn under the second.
    pub clashes: Vec<(FrameId, FrameId)>,
}

/// One frame of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FrameView {
    /// From 1.
    pub page: usize,
    /// When it is read on its page, from 1; nothing for a shape, or for a
    /// frame that goes on with another's text.
    pub read: Option<usize>,
    /// Its first words, or what kind of block it shows.
    pub shows: String,
    pub frame: Frame,
}

/// One term of the index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IndexTermView {
    pub term: String,
    /// How many places it is marked at itself.
    pub places: usize,
    /// The terms under it.
    pub subs: Vec<IndexTermView>,
}

/// One source, as the UI and agents see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CitedSourceView {
    pub source: docugrid_ast::Source,
    /// What a citation of it shows before the pages: "Bangladesh Bank,
    /// 2023a" or, numbered, "3".
    pub short: String,
    /// How many times the report cites it.
    pub uses: usize,
}

/// A match of `find_in_text`, counted in UTF-16 units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TextSpan {
    pub start: usize,
    pub end: usize,
}

/// A match of `find`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FoundView {
    pub at: FindPlace,
    /// The match with a few words round it.
    pub context: String,
}

/// What is wrong with a piece of text (Phase 11 part 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueKind {
    /// The word is in no dictionary.
    Spelling,
    /// A rule of English grammar, punctuation or usage.
    Grammar,
}

/// One of the user's own AutoCorrect replacements: `typed`, once it is a
/// word by itself, becomes `put`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Replacement {
    pub typed: String,
    pub put: String,
}

/// Something `proofread` found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IssueView {
    pub at: FindPlace,
    pub kind: IssueKind,
    /// The text it is about, as it stands in the report.
    pub text: String,
    /// More about a grammar issue.
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub grammar: Option<GrammarView>,
}

/// What the grammar check says about an issue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GrammarView {
    /// The rule that found it, such as `RepeatedWords`.
    pub rule: String,
    /// What is wrong, in a sentence or two.
    pub message: String,
    /// What to put in place of `text`; an empty one takes it out.
    pub fixes: Vec<String>,
}

/// What holds the text searched for but is left alone: change it where it
/// comes from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct FoundLeft {
    /// Live values that show it.
    pub live_values: usize,
    /// Equations with it in their LaTeX.
    pub equations: usize,
    /// Cells and column names of the tables the report shows.
    pub table_cells: usize,
    /// The report's title, section names, headers and footers.
    pub titles: usize,
}

/// Where a click put the caret in the page editor.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LiveCaretAt {
    pub pos: LivePos,
    pub block: String,
    pub slot: LiveSlot,
    /// The inline's index in the text (in a footnote: the footnote's,
    /// then the inline's in the footnote).
    pub inlines: Vec<usize>,
    /// Byte offset in the inline's text.
    pub offset: usize,
    /// Where to draw it: `page` (0-based) and points from its top left.
    pub at: Option<docugrid_typeset::CaretBox>,
}

/// Switchable layers in exported PDFs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum PdfLayer {
    Text,
    Tables,
    Charts,
    Images,
    /// Running headers, footers, the watermark, page background and border.
    MasterChrome,
}

fn default_true() -> bool {
    true
}

/// Linked file formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum FileFormat {
    Csv,
    Parquet,
    Excel,
}

/// A series column for [`Request::ChartFromTable`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SeriesColumn {
    pub column: String,
    #[serde(default)]
    pub right_axis: bool,
}

/// A report on the recent list: its name and when it was last opened or
/// saved (milliseconds since 1970, UTC). Where it is stays in Rust.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecentView {
    pub id: String,
    pub file_name: String,
    pub at: u64,
}

/// A recovery copy left behind: the name of its report's file, or the title
/// of one never saved, and when it was made (milliseconds since 1970, UTC).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecoveryView {
    pub id: String,
    pub name: String,
    pub at: u64,
    /// It asks for its report's passphrase.
    pub protected: bool,
}

/// Why a version was kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionKind {
    /// By hand, with a name.
    Named,
    /// By a save.
    Timed,
    /// Before going back to an earlier one.
    Before,
}

/// The outline of a file, or of the part or table asked for; lists that
/// have nothing are left out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Outline {
    /// The document it is of.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document: Option<OutlineDocument>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub other_documents: Vec<OutlineDocument>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<OutlineSection>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub headings: Vec<OutlineItem>,
    /// Tables, charts and pictures in the text.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub figures: Vec<OutlineItem>,
    /// Everything in the part asked for.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<OutlineItem>,
    /// The Calc tables.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tables: Vec<OutlineTable>,
    /// Names of tables beyond those in `tables`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub more_tables: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub named_cells: Vec<OutlineName>,
    /// The file's charts, in a text or not.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub charts: Vec<OutlineChart>,
    /// The Data views, by their names in SQL.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub data_views: Vec<String>,
    /// What there is more, and how to ask for it, a line for each.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<String>,
}

/// A document of the file in an [`Outline`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutlineDocument {
    pub id: String,
    pub name: String,
    pub group: String,
    pub open: bool,
}

/// A section in an [`Outline`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutlineSection {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Its blocks are in frames (`frames` lists them).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub free_layout: bool,
    /// How many it has.
    pub blocks: usize,
}

/// A block in an [`Outline`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutlineItem {
    pub id: String,
    /// Its content's `type`, as in `edit`.
    #[serde(rename = "type")]
    pub kind: &'static str,
    /// A heading's level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    /// Its first words, or its caption.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// The Calc table that it shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table: Option<String>,
    /// The ID of the chart that it shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chart: Option<String>,
    /// The section it is in, when there are several.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
}

/// A Calc table in an [`Outline`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutlineTable {
    pub name: String,
    pub sheet: String,
    pub rows: i32,
    pub columns: Vec<OutlineColumn>,
}

/// A column in an [`OutlineTable`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutlineColumn {
    pub name: String,
    /// `number`, `date`, `text`, `true_false`, `mixed`, `error` or `empty`.
    #[serde(rename = "type")]
    pub kind: &'static str,
    /// Different values from the first rows, as the table shows them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub samples: Vec<String>,
}

/// A named cell or range in an [`Outline`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutlineName {
    pub name: String,
    pub refers_to: String,
    /// What the cell shows; none for a range.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// A chart in an [`Outline`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutlineChart {
    pub id: String,
    /// Its name, or its title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// A group of the file's documents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GroupView {
    pub name: String,
    pub documents: Vec<DocumentView>,
}

/// One of the file's documents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DocumentView {
    pub id: String,
    /// The name the user gave it, or its title.
    pub name: String,
    pub open: bool,
}

/// A version kept in the report's file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VersionView {
    pub id: String,
    /// Milliseconds since 1970, UTC.
    pub at: u64,
    pub kind: VersionKind,
    /// Empty unless it is `named`.
    pub name: String,
}

/// What happened to a block between two versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Removed,
    /// Its text changed.
    Changed,
    /// It stands elsewhere; its text may have changed too.
    Moved,
    /// Only its look changed.
    Look,
}

/// A stretch of a compared text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TextPiece {
    #[serde(serialize_with = "fate_word")]
    pub fate: Fate,
    pub text: String,
}

fn fate_word<S: serde::Serializer>(fate: &Fate, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(match fate {
        Fate::Same => "same",
        Fate::Removed => "removed",
        Fate::Added => "added",
    })
}

/// A block that differs between two versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BlockChange {
    pub kind: ChangeKind,
    /// The kind of block, in words.
    pub what: &'static str,
    /// The heading it stands under; may be empty.
    pub under: String,
    pub text: Vec<TextPiece>,
}

/// A cell of Tables & Calc that differs between two versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CellChange {
    pub cell: String,
    pub before: String,
    pub after: String,
}

/// What `keep_safe` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeptHow {
    /// There was nothing new to keep.
    Nothing,
    Copied,
    Saved,
}

/// Rust → UI.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Response {
    /// Nothing to return.
    Ok,
    /// The user closed a dialog.
    Cancelled,
    /// A failure, in words for the user.
    Error {
        message: String,
        /// For a scan that was refused: what to try.
        #[serde(flatten, skip_serializing_if = "Option::is_none")]
        scan: Option<ScanHint>,
    },
    /// The answer to a dry run (rule 6): what the command would do. Nothing
    /// was changed or written.
    DryRun {
        /// One sentence for each thing, in plain words; never empty.
        would: Vec<String>,
        /// What to do next.
        note: &'static str,
    },
    AppInfo {
        name: String,
        version: String,
        build_phase: u8,
    },
    State(DocState),
    Outline(Outline),
    Document {
        document: Document,
        state: DocState,
        /// After `undo` and `redo`: the step that was undone or redone;
        /// nothing when there was none.
        #[serde(skip_serializing_if = "Option::is_none")]
        undone: Option<UndoneView>,
        /// What came of the command that the document doesn't show, in
        /// plain words.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        notes: Vec<String>,
    },
    /// The templates to pick from, by name.
    Templates {
        templates: Vec<TemplateView>,
    },
    /// A checked template's fields, to ask for (part 6-6).
    TemplateFields {
        name: String,
        description: String,
        fields: Vec<TemplateFieldView>,
        /// Things worth a look that don't stop it.
        warnings: Vec<String>,
    },
    /// Why a document can't be made from the template: every problem, in
    /// plain words with where it is.
    TemplateProblems {
        file_name: String,
        problems: Vec<String>,
    },
    /// The reports opened or saved lately, newest first.
    Recent {
        files: Vec<RecentView>,
    },
    /// What `keep_safe` did, and why autosave could not save, if it
    /// couldn't.
    KeptSafe {
        how: KeptHow,
        problem: Option<String>,
        state: DocState,
    },
    /// The recovery copies left behind, newest first.
    RecoveryCopies {
        copies: Vec<RecoveryView>,
    },
    /// The documents in the open file, group after group.
    Documents {
        groups: Vec<GroupView>,
        /// The document or group that `restore_deleted` would bring back.
        deleted: Option<String>,
        state: DocState,
    },
    /// The versions in the report's file, newest first.
    Versions {
        versions: Vec<VersionView>,
        state: DocState,
    },
    /// What differs between two versions.
    Compared {
        changes: Vec<BlockChange>,
        /// The design (page setup, headers, fonts) differs.
        theme: bool,
        cells: Vec<CellChange>,
        /// Changed cells beyond those in `cells`.
        more_cells: usize,
    },
    /// A protected file needs its passphrase (and maybe a keyfile).
    NeedsUnlock {
        file_name: String,
    },
    Saved {
        file_name: String,
        state: DocState,
    },
    Edited(DocState),
    /// The blocks that a command for text made or changed, in the order of
    /// the document.
    TextChanged {
        blocks: Vec<Block>,
        state: DocState,
    },
    /// What a paste put in: its blocks in the order of the document (the
    /// first and last joined to the words beside them, with `at`).
    Pasted {
        blocks: Vec<Block>,
        /// Where it ends, when that is in a text.
        end: Option<FindPlace>,
        /// What did not come in, and what to do about it, in words.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        left_out: Vec<String>,
        /// What was done to its pictures, in words.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        notes: Vec<String>,
        state: DocState,
    },
    Preview {
        pages: Vec<String>,
        page_count: usize,
        warnings: Vec<String>,
    },
    /// Where each section and block lands in the PDF.
    PageMap(docugrid_typeset::PageMap),
    /// The page editor's pages after a layout: each page's width and
    /// height in points, the page (1-based) each section starts on, and the
    /// pages (0-based) that changed.
    LivePages {
        sizes: Vec<(f64, f64)>,
        sections: Vec<docugrid_typeset::PagePlace>,
        changed: Vec<usize>,
        warnings: Vec<String>,
    },
    /// After `live_recheck`: the check is still running.
    LiveChecking,
    /// Page pictures for the page editor, in the order asked for (empty
    /// for a page that is not there).
    LiveSvgs {
        svgs: Vec<String>,
    },
    /// The caret under a click (none when the page has no text of the
    /// document), or where a key moved it (none when it can't move that
    /// way).
    LiveCaret {
        caret: Option<LiveCaretAt>,
    },
    /// The boxes to shade for a selection.
    LiveSelection {
        boxes: Vec<docugrid_typeset::SelectionBox>,
    },
    /// The text of a selection on the pages.
    LiveText {
        text: String,
    },
    /// The pictures and charts on the pages asked for: block id and box
    /// (points from the page's top left).
    LiveFigures {
        figures: Vec<docugrid_typeset::FigureBox>,
    },
    /// The boxes of the matches asked for: which match (its index in the
    /// request) and its box (points from the page's top left).
    LiveMarks {
        marks: Vec<docugrid_typeset::MarkBox>,
    },
    /// Where to draw the marks of what does not print (points from the
    /// page's top left).
    LiveHidden {
        marks: Vec<docugrid_typeset::HiddenMark>,
    },
    /// The tracked changes on the pages (Phase TC), in points from the
    /// page's top left. `blocks` has one for each page a block is on.
    LiveChanges {
        blocks: Vec<ChangedBlock>,
        signs: Vec<ChangeSign>,
    },
    /// The report's comments, in the order they were made (Phase TC).
    Comments {
        comments: Vec<docugrid_ast::Comment>,
    },
    /// The report's saved texts, in the order they were kept.
    SavedTexts {
        texts: Vec<SavedText>,
    },
    IndexTerms {
        terms: Vec<IndexTermView>,
    },
    Frames {
        sections: Vec<FrameSectionView>,
    },
    /// The sources in the order kept; the reference list as plain text,
    /// of the works cited and of them all.
    Citations {
        style: docugrid_ast::CitationStyle,
        sources: Vec<CitedSourceView>,
        list: Vec<String>,
        list_all: Vec<String>,
    },
    /// What `find` found: how many matches, the first 2,000 of them, and
    /// what else holds the text.
    Found {
        total: usize,
        matches: Vec<FoundView>,
        left: FoundLeft,
    },
    /// What `find_in_text` found, in order; none overlap.
    FoundInText {
        matches: Vec<TextSpan>,
    },
    /// How many matches were replaced (`document` gives the new text).
    Replaced {
        count: usize,
        state: DocState,
    },
    /// The tracked changes: how many there are, and the first 2,000.
    Changes {
        total: usize,
        changes: Vec<ReviewChangeView>,
    },
    /// How many changes were accepted or rejected (`document` gives the new
    /// text).
    ChangesSettled {
        count: usize,
        state: DocState,
    },
    /// Words and characters, with and without spaces.
    Words {
        words: usize,
        characters: usize,
        characters_no_spaces: usize,
    },
    /// What `proofread` found: how many issues, and the first 5,000 in
    /// reading order. `missing` is what could not be checked: the languages
    /// (`en`, `en-GB`, `bn`, `ar`) in the text whose dictionary is not there
    /// or damaged, and `grammar`.
    Proofread {
        total: usize,
        issues: Vec<IssueView>,
        missing: Vec<&'static str>,
    },
    /// The same for the pages asked for, with the boxes to underline
    /// (`mark`: which issue, by its index).
    LiveProof {
        issues: Vec<IssueView>,
        marks: Vec<docugrid_typeset::MarkBox>,
        missing: Vec<&'static str>,
    },
    /// Spellings to use instead of a word.
    Suggestions {
        words: Vec<String>,
    },
    /// The user's writing settings.
    WritingSettings {
        /// The text is checked while typing.
        spelling: bool,
        /// For grammar too, there and in `proofread`.
        grammar: bool,
        /// Which English is right.
        english: English,
        /// The grammar rules the user turned off.
        rules_off: Vec<String>,
        words: Vec<String>,
        /// AutoCorrect: curly quotes, dashes, the user's own replacements.
        quotes: bool,
        dashes: bool,
        replacements: Vec<Replacement>,
        /// Show the rulers of the page.
        ruler: bool,
        /// Start in the classic editor, as last picked under View.
        classic_editor: bool,
        /// What the rulers and windows measure lengths in.
        units: Units,
        /// The symbols put in last, newest first.
        symbols: Vec<String>,
        /// Save a report that has a file by itself, every few minutes.
        autosave: bool,
        /// Keep a version of the report in its file when it is saved.
        keep_versions: bool,
        /// The name on the user's comments; empty until they give one.
        name: String,
    },
    /// Where a place on the pages is in the old editor: the block, which
    /// text of it (`slot`) and, when that is text the pages can edit, the
    /// offset in it (in UTF-16 units, each non-text inline counting 1).
    LiveEditPlace {
        block: String,
        slot: LiveSlot,
        offset: Option<usize>,
    },
    /// The Calc cell behind a table cell on the pages: its sheet, row and
    /// column (1-based, as Calc counts), what it holds as typed (a formula
    /// with its `=`), whether it is a column name (renamed in Calc), and
    /// the pipeline that fills the table, if one does (Refresh All
    /// replaces typed values). `rows` (data rows) and `columns` give the
    /// table's size on the pages, for Tab and Enter to step through it.
    LiveCell {
        table: String,
        rows: usize,
        columns: usize,
        sheet: String,
        row: i32,
        col: i32,
        input: String,
        header: bool,
        source: Option<String>,
        /// The merged cells of the table, counted as `LiveCell` counts.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        merges: Vec<SpanView>,
        /// The groups of the pivot table that fills it, when they can be
        /// closed and opened.
        #[serde(skip_serializing_if = "Option::is_none")]
        pivot: Option<CellPivot>,
    },
    /// PDF export refused until these are fixed.
    ExportBlocked {
        problems: Vec<String>,
    },
    Exported {
        file_name: String,
        pages: usize,
        warnings: Vec<String>,
    },
    /// The pages went to the printer.
    Printed {
        /// The printer's name.
        printer: String,
        /// Sheets sent, copies included.
        sheets: u64,
        warnings: Vec<String>,
    },
    /// A Word copy was written.
    ExportedDocx {
        file_name: String,
        warnings: Vec<String>,
    },
    /// A mail merge wrote a file for each row.
    ExportedFiles {
        /// Their names, in the order of the rows.
        file_names: Vec<String>,
        warnings: Vec<String>,
    },
    /// What a mail merge would take from a table.
    MailMergeTable {
        columns: Vec<MergeColumn>,
        /// A name for each row that isn't empty.
        rows: Vec<String>,
    },
    /// The PDF opened in the sign-back studio.
    SignbackPdf {
        file_name: String,
        pages: usize,
        size_bytes: u64,
        sha256: String,
        /// The sign-back round its scans are for: 1 for an export.
        round: usize,
        /// The pages signed in the rounds before (1-based).
        signed_pages: Vec<usize>,
        /// Digital signatures in it: readers will say that the signed PDF
        /// was changed after them.
        digital_signatures: usize,
        /// That warning, in words.
        #[serde(skip_serializing_if = "Option::is_none")]
        warning: Option<String>,
        /// Its scans, by page.
        scans: Vec<ScanInfo>,
        /// A signed PDF was saved since the last change.
        saved: bool,
        /// The review is kept on this PC.
        kept: bool,
        /// Scans of a kept review that could not be brought back.
        lost: usize,
    },
    /// The sign-back reviews kept on this PC.
    SignbackReviews {
        reviews: Vec<ReviewView>,
    },
    /// A checked scan.
    SignbackScan(ScanView),
    /// The scan refused last and the page it is to be lined up with.
    SignbackRefused {
        file_name: String,
        /// The scan as it is shown upright, PNG as base64, made smaller.
        scan_png: String,
        /// Its size before it was made smaller: what `scan_x` and `scan_y`
        /// count in.
        scan_width_px: u32,
        scan_height_px: u32,
        /// 1-based.
        page: usize,
        page_png: String,
        page_width_mm: f64,
        page_height_mm: f64,
    },
    /// A scan's ink after brush strokes.
    SignbackInk {
        scan: u32,
        ink: Option<InkView>,
        edits: usize,
        /// The review is kept on this PC.
        kept: bool,
    },
    /// The signed PDF was written.
    SignbackSaved {
        file_name: String,
        /// Size of the PDF before this round.
        original_bytes: u64,
        signed_bytes: u64,
        record: SignbackRecord,
    },
    /// A signed PDF's record was read.
    SignbackVerified {
        file_name: String,
        record: SignbackRecord,
    },
    Pills {
        values: Vec<Option<String>>,
    },
    Sparklines {
        /// One for each asked for; `None` when its reference is not one row
        /// or column with at least two numbers.
        svgs: Vec<Option<String>>,
    },
    Equation {
        ok: bool,
        message: Option<String>,
        /// The drawing, where one was asked for.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        svg: Option<String>,
    },
    Fonts {
        /// Bundled families.
        families: Vec<String>,
        /// Families installed on this PC: name, licence, Bangla letters.
        installed: Vec<docugrid_typeset::pcfonts::InstalledFamily>,
        /// Whether the report keeps whole fonts (`set_whole_fonts`).
        keep_whole: bool,
        /// The fonts that the report uses beyond the bundled ones.
        in_file: Vec<FontInFile>,
    },
    Image(ImageView),
    CalcOverview {
        sheets: Vec<SheetView>,
        tables: Vec<TableView>,
        /// Named cells and ranges.
        names: Vec<NamedRange>,
        /// The name the New table dialog suggests.
        next_table_name: String,
    },
    CalcCells {
        sheet: String,
        top: i32,
        left: i32,
        /// Row numbers of `cells`, frozen rows first; hidden rows left out.
        row_numbers: Vec<i32>,
        /// Column numbers of each row of `cells`, frozen columns first.
        col_numbers: Vec<i32>,
        /// Width of each column in pixels.
        widths: Vec<f64>,
        frozen_rows: i32,
        frozen_columns: i32,
        cells: Vec<Vec<CellView>>,
        /// The merged cells that reach into the window. The first cell of
        /// each in the window has its content.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        merges: Vec<CellRange>,
    },
    /// Cells copied in Calc: the shown text for the system clipboard and
    /// where they came from.
    CalcClip {
        text: String,
        sheet: String,
        range: CellRange,
        cut: bool,
    },
    /// After a Calc change: the chrome state, and whether the document
    /// changed too (a rename or an undo of one).
    CalcChanged {
        state: DocState,
        document: Option<Document>,
        /// Extra words for the user, e.g. tables deleted with a sheet.
        message: Option<String>,
    },
    Impact(ImpactView),
    Location {
        sheet: String,
        range: CellRange,
    },
    Functions {
        names: Vec<String>,
    },
    ReferencedBy {
        uses: Vec<String>,
    },
    Chart {
        svg: String,
        points: usize,
    },
    ChartSpec {
        spec: ChartSpec,
        points: usize,
        /// Rows of the table that read "Total" (left out or not).
        #[serde(default)]
        total_rows: usize,
    },
    ChartSaved {
        id: String,
        /// The Data view that was made to bring in columns of linked tables.
        #[serde(skip_serializing_if = "Option::is_none")]
        view: Option<String>,
    },
    ChartInfo {
        id: String,
        spec: ChartSpec,
        #[serde(skip_serializing_if = "Option::is_none")]
        binding: Option<ChartBinding>,
    },
    ChartList {
        charts: Vec<ChartEntry>,
    },
    /// A Calc table made for the document.
    DocTable {
        table: String,
        state: DocState,
    },
    Data(DataView),
    Rows(RowsView),
    /// Send to Calc refused by the row guardrail.
    TooManyRows {
        rows: u64,
        limit: u64,
    },
    SentToCalc {
        table: String,
        rows: u64,
    },
    PivotFields {
        fields: Vec<PivotField>,
        /// Those in `values_of`, and whether it has more.
        #[serde(skip_serializing_if = "Option::is_none")]
        values: Option<Vec<docugrid_pipeline::Value>>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        more: bool,
    },
    /// The rows behind a figure of a pivot table.
    PivotRows(PivotRowsView),
    /// The figure that a Calc cell shows; `None` when it is no value of a
    /// pivot table.
    PivotFigure {
        figure: Option<PivotFigureName>,
    },
    /// A pivot table made or changed.
    PivotTable {
        /// The view's ID.
        view: String,
        name: String,
        /// Its name in SQL.
        sql_name: String,
        /// Its columns: the rows' first.
        columns: Vec<String>,
        /// Those of them that are Total columns.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        total_columns: Vec<String>,
        /// What to know about it, in words.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        notes: Vec<String>,
    },
    /// Distinct values of a column, typed as pipeline values.
    Values {
        values: Vec<PipelineValue>,
        /// More than 50 values exist.
        more: bool,
    },
    /// The Data views SQL can read, by their SQL names.
    SqlTables {
        tables: Vec<SqlTableView>,
        timeout_secs: u32,
        /// Whether a SQL change can be undone.
        can_undo: bool,
        /// Entries in the change log.
        log_entries: usize,
        /// Statements in the SQL history.
        history_entries: usize,
    },
    /// The function names SQL may call, sorted.
    SqlFunctions {
        names: Vec<String>,
    },
    /// A pipeline's Applied Steps as text (Steps Editor).
    StepsText {
        text: String,
        /// The views' names that Join and Append lines use.
        views: Vec<String>,
    },
    /// A SQL change to a SQL table, or its undo: what happened, and the
    /// Data panel afterwards.
    SqlChanged {
        message: String,
        data: DataView,
    },
    /// The SQL change log, newest first.
    SqlLog {
        entries: Vec<SqlLogEntry>,
    },
    /// The SQL history, newest first.
    SqlHistory {
        entries: Vec<SqlRun>,
    },
    /// A SQL result: the first rows, the full count and the time taken.
    SqlResult {
        columns: Vec<String>,
        types: Vec<String>,
        rows: Vec<Vec<Option<String>>>,
        total: u64,
        millis: u64,
    },
    /// Summarise columns.
    Summary {
        rows: u64,
        columns: Vec<ColumnSummary>,
    },
    /// How well two columns match (part 4b-7d).
    RelationshipCheck {
        /// Rows of the "many" table.
        many_rows: u64,
        /// Of them, rows whose key is found in the "one" table.
        matched_rows: u64,
        /// Different keys in the "one" table.
        one_keys: u64,
        /// Keys that appear more than once in the "one" table.
        repeated_keys: u64,
    },
    /// A Join step's match count.
    JoinSummary {
        left_rows: u64,
        matched_rows: u64,
    },
    Strength {
        bits: u32,
        acceptable: bool,
        feedback: Vec<String>,
    },
    Passphrase {
        passphrase: String,
    },
    Security(SecurityView),
    /// The open file's agent log.
    AgentLog(crate::agent_log::AgentLog),
}

impl Response {
    /// An error answer.
    pub fn error(message: impl Into<String>) -> Self {
        Self::Error {
            message: message.into(),
            scan: None,
        }
    }
}

/// A font that the report uses, not one of DocuGrid's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FontInFile {
    pub family: String,
    /// Every style of it in the file is whole. False too when none is there.
    pub whole: bool,
    /// How the file holds it, or what becomes of it, in plain words.
    pub note: String,
}

/// A step that was undone or redone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UndoneView {
    /// What it was called, as in `undo_label`.
    pub label: String,
    /// What it changed: `text` (of the open document), `calc` (charts too),
    /// `data`, `look`, `documents` (which there are and how they are
    /// arranged) or `sample_figures`.
    pub changed: Vec<String>,
}

/// Document chrome state.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DocState {
    /// The `id` of the open document (Phase MD).
    pub document: String,
    /// Its name in the list of documents: its title, unless it was given
    /// another.
    pub document_name: String,
    /// How many documents the file has.
    pub documents: usize,
    pub title: String,
    /// File name only; `None` until first saved.
    pub file_name: Option<String>,
    pub dirty: bool,
    /// Brought back from a recovery copy, and not saved since.
    pub recovered: bool,
    pub protected: bool,
    pub keyfile: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_label: Option<String>,
    pub redo_label: Option<String>,
    /// Calc's own undo (the top bar's Undo acts on Calc in the Calc panel).
    pub calc_undo_label: Option<String>,
    pub calc_redo_label: Option<String>,
    /// Linked files waiting for the Trust Banner.
    pub trust_pending: Vec<LinkedFileView>,
    /// Pills, tables, charts, images, cross-references and Master Pages
    /// that do not resolve (export is blocked while any remain).
    pub broken: Vec<String>,
    /// Master Pages from the theme, as key and label.
    pub master_pages: Vec<(String, String)>,
    /// How each Master Page's sheet looks in the editor (page view), by key.
    pub page_looks: BTreeMap<String, PageLook>,
    /// The theme's text sizes and colours, so the editor's sheets use the
    /// PDF's type.
    pub type_look: TypeLook,
    /// The report's own styles (Phase 12), by the ids the text names.
    pub styles: Styles,
    /// What the open document changes of the look that the file's documents
    /// share (Phase MD); `type_look` and `styles` have it on top.
    #[serde(skip_serializing_if = "DocumentLook::is_empty")]
    pub own_look: DocumentLook,
    /// The file's look without those changes, when there are any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_look: Option<FileLook>,
    /// Where the endnotes are printed (Phase WP).
    pub endnotes_at: docugrid_ast::EndnotePlace,
    /// Author, subject and keywords (Phase WP).
    pub details: docugrid_ast::DocumentDetails,
    /// The open document's settings (Phase MD).
    pub settings: Vec<docugrid_ast::Setting>,
    /// Settings that a Data view, a Calc formula or another document of the
    /// file has and this one hasn't.
    pub missing_settings: Vec<String>,
    /// How many comments it has, resolved ones too (Phase TC).
    pub comments: usize,
    /// Changes to its text are tracked (Phase TC).
    pub track_changes: bool,
    /// Whose changes wait to be accepted or rejected, and the colour of
    /// each (Phase TC).
    pub change_authors: Vec<ChangeAuthor>,
    /// A protected file is waiting for its passphrase.
    pub locked_file: Option<String>,
    /// Calc tables that still have the sample figures of the template the
    /// report was made from (Phase 12).
    pub sample_tables: Vec<String>,
    /// Tables with a pivot table's result that is still that of the sample
    /// figures: `refresh_all` works them out again.
    pub sample_pivots: Vec<String>,
    /// Pictures keep all their pixels when they are added
    /// (`set_full_pictures`).
    pub keep_full_pictures: bool,
}

/// Someone whose tracked changes a report has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ChangeAuthor {
    pub name: String,
    /// `#RRGGBB`.
    pub color: String,
}

/// A block with tracked changes, on one page.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ChangedBlock {
    pub block: String,
    pub page: usize,
    pub left: f64,
    pub top: f64,
    /// `left` when the layout doesn't know how wide it is.
    pub right: f64,
    pub bottom: f64,
    /// The left edge of its column.
    pub edge: f64,
    /// It has no text of its own, and was put in or taken out whole.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whole: Option<ChangeNote>,
    /// Who did what in it, the last time each did.
    pub changes: Vec<ChangeNote>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ChangeNote {
    pub kind: docugrid_ast::ChangeKind,
    pub author: String,
    pub at: String,
}

/// A tracked change to accept or reject.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ReviewChangeView {
    /// Names it for `settle_changes`, until the text before it in its
    /// paragraph changes.
    pub id: String,
    pub kind: docugrid_ast::ChangeKind,
    pub author: String,
    pub at: String,
    /// The words put in, taken out or made to look different, at most 200
    /// letters: `¶` is the end of a paragraph, a name in brackets something
    /// that is not text (`[table]`).
    pub text: String,
    /// What is different in its look (`bold`, `heading 2`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub looks: Vec<String>,
    pub block: String,
    /// Where its words are; none for a whole block.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<FindPlace>,
}

/// The end of a paragraph or a break that was put in or taken out.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ChangeSign {
    /// Where, and what (its own `kind`).
    pub at: docugrid_typeset::HiddenMark,
    pub change: ChangeNote,
}

/// One Master Page as the editor draws it: paper size after turning for
/// landscape, margins, running header and footer, page number style,
/// watermark, and what the PDF prints at the top of the section.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PageLook {
    pub label: String,
    pub width_mm: f64,
    pub height_mm: f64,
    /// As laid out: with the binding margin on its side, and of odd pages
    /// when the margins mirror.
    pub margins: Margins,
    /// Even pages have the left and right margins changed over.
    pub mirror_margins: bool,
    pub header: Running,
    pub footer: Running,
    /// The first page's, and even pages', when they have their own.
    pub first_page: Option<RunningPair>,
    pub even_pages: Option<RunningPair>,
    pub numbering: Numbering,
    /// Page columns set by the Master Page itself (1 or 2).
    pub columns: u8,
    pub watermark: Option<Watermark>,
    pub background: PageBackground,
    pub border: Option<PageBorder>,
    pub show_document_title: bool,
    pub generated: Vec<Generated>,
    /// What the Page setup window shows and sets.
    pub setup: PageSetup,
}

impl From<&MasterPage> for PageLook {
    fn from(mp: &MasterPage) -> Self {
        let (width_mm, height_mm) = mp.page_size_mm();
        Self {
            label: mp.label.clone(),
            width_mm,
            height_mm,
            margins: mp.page_margins(),
            header: mp.header.clone(),
            footer: mp.footer.clone(),
            mirror_margins: mp.mirror_margins,
            first_page: mp.first_page.clone(),
            even_pages: mp.even_pages.clone(),
            numbering: mp.numbering,
            columns: mp.columns,
            watermark: mp.watermark.clone(),
            background: mp.background.clone(),
            border: mp.border.clone(),
            show_document_title: mp.show_document_title,
            generated: mp.generated.clone(),
            setup: PageSetup::from(mp),
        }
    }
}

/// What a change to the look is for (Phase MD).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum LookScope {
    /// All documents of the file, but for what each changes itself.
    #[default]
    File,
    /// The open document alone.
    Document,
}

/// The look that the documents of a file share.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileLook {
    pub type_look: TypeLook,
    pub styles: Styles,
}

/// What the Report look window sets of the theme's type; `None` leaves a
/// part as it is.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ReportLook {
    /// 6 to 24.
    pub body_size_pt: Option<f64>,
    /// Heading 1 to 3, with 4 to 6 following, or all six; each 6 to 48.
    pub heading_size_pt: Option<HeadingSizes>,
    /// Colours are `#RRGGBB`.
    pub text_color: Option<String>,
    pub heading_color: Option<String>,
    pub link_color: Option<String>,
    /// Behind callouts.
    pub callout_fill: Option<String>,
    pub number_headings: Option<bool>,
    /// The document font; empty for Noto Sans.
    pub font: Option<String>,
    /// Breaks long English words with a hyphen.
    pub hyphenate: Option<bool>,
}

impl ReportLook {
    pub(crate) fn apply_to(self, t: &mut Typography) {
        fn set<T>(part: &mut T, value: Option<T>) {
            if let Some(value) = value {
                *part = value;
            }
        }
        set(&mut t.body_size_pt, self.body_size_pt);
        set(&mut t.heading_size_pt, self.heading_size_pt);
        set(&mut t.text_color, self.text_color);
        set(&mut t.heading_color, self.heading_color);
        set(&mut t.link_color, self.link_color);
        set(&mut t.callout_fill, self.callout_fill);
        set(&mut t.number_headings, self.number_headings);
        set(&mut t.hyphenate, self.hyphenate);
        if let Some(font) = self.font {
            t.font = (!font.is_empty()).then_some(font);
        }
    }
}

/// The theme's type, for the editor's sheets.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TypeLook {
    pub body_size_pt: f64,
    pub heading_size_pt: [f64; 6],
    pub text_color: String,
    pub heading_color: String,
    pub link_color: String,
    pub callout_fill: String,
    pub leading_em: f64,
    pub number_headings: bool,
    pub contents_title: String,
    pub tables_title: String,
    pub figures_title: String,
    /// What a cross-reference calls a table and a figure, and whether
    /// equations have numbers (Phase WP).
    pub table_supplement: String,
    pub figure_supplement: String,
    pub number_equations: bool,
    /// Document font, if not Noto Sans.
    pub font: Option<String>,
    /// Long English words are hyphenated (Phase WP).
    pub hyphenate: bool,
}

impl From<&Typography> for TypeLook {
    fn from(t: &Typography) -> Self {
        Self {
            body_size_pt: t.body_size_pt,
            heading_size_pt: *t.heading_size_pt.all(),
            text_color: t.text_color.clone(),
            heading_color: t.heading_color.clone(),
            link_color: t.link_color.clone(),
            callout_fill: t.callout_fill.clone(),
            leading_em: t.leading_em,
            number_headings: t.number_headings,
            contents_title: t.contents_title.clone(),
            tables_title: t.tables_title.clone(),
            figures_title: t.figures_title.clone(),
            table_supplement: t.table_supplement.clone(),
            figure_supplement: t.figure_supplement.clone(),
            number_equations: t.number_equations,
            font: t.font.clone(),
            hyphenate: t.hyphenate,
        }
    }
}

/// A linked file or a saved SQL view, for the Trust Banner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LinkedFileView {
    pub source: String,
    pub display_name: String,
    /// The file's name only; `None` for a saved SQL view.
    pub file_name: Option<String>,
    /// A saved SQL view's SQL, shown in full before it is approved.
    pub sql: Option<String>,
    pub approved: bool,
}

/// One brush stroke in the sign-back studio, in mm from the page's
/// top-left corner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct BrushStroke {
    pub points: Vec<[f64; 2]>,
    pub radius_mm: f64,
}

/// A place found on both the page and the scan, to line it up by hand.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ScanSpot {
    /// On the page, mm from its left edge.
    pub page_x_mm: f64,
    /// On the page, mm from its top edge.
    pub page_y_mm: f64,
    /// On the scan, pixels from the left of the picture as shown upright.
    pub scan_x: f64,
    /// On the scan, pixels from its top.
    pub scan_y: f64,
}

impl From<ScanSpot> for signback_core::Spot {
    fn from(s: ScanSpot) -> Self {
        Self {
            page_x_mm: s.page_x_mm,
            page_y_mm: s.page_y_mm,
            scan_x: s.scan_x,
            scan_y: s.scan_y,
        }
    }
}

/// A sign-back review kept on this PC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewView {
    pub id: String,
    /// The name of the PDF: an export, or a signed one.
    pub file_name: String,
    /// When it last changed (milliseconds since 1970, UTC).
    pub at: u64,
    /// How many scans it has.
    pub scans: usize,
    /// A signed PDF was saved since the last change.
    pub saved: bool,
}

/// How a scan that was refused may still be added, with `again`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScanHint {
    /// It fits these pages (1-based) equally well: say which `page` it is.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub alike_pages: Vec<usize>,
    /// The way to line it up that may work.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_up: Option<LineUpBy>,
    /// It can be lined up by hand, with `spots`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub by_hand: bool,
}

/// A scan checked against the PDF.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScanInfo {
    pub scan: u32,
    pub file_name: String,
    /// 1-based.
    pub page: usize,
    pub page_width_mm: f64,
    pub page_height_mm: f64,
    /// How far the picture was turned, in quarter turns clockwise.
    pub quarter_turns: u8,
    /// `content` is a weaker check than `marks`.
    pub lined_up_by: LineUpBy,
    /// 0 when it was lined up by content.
    pub marks_found: usize,
    /// Spots matched by hand to line it up; 0 when it lined itself up.
    pub spots_by_hand: usize,
    /// How well the straightened scan matches the page (0 to 1).
    pub match_score: f64,
    /// Share of the page outside the picture.
    pub outside_share: f64,
    pub notes: Vec<String>,
    pub findings: Vec<FindingView>,
    /// Some findings point to a change in the printed content.
    pub tamper: bool,
    /// There is ink left to merge.
    pub has_ink: bool,
    /// Brush strokes.
    pub edits: usize,
}

/// A scan with its pictures.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScanView {
    #[serde(flatten)]
    pub info: ScanInfo,
    /// The review is kept on this PC.
    pub kept: bool,
    pub ink: Option<InkView>,
    /// The straightened scan, PNG as base64.
    pub aligned_png: String,
    /// The PDF page, PNG as base64.
    pub page_png: String,
}

/// A possible change to the printed content, in mm from the page's
/// top-left corner.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FindingView {
    pub kind: String,
    pub text: String,
    pub x_mm: f64,
    pub y_mm: f64,
    pub w_mm: f64,
    pub h_mm: f64,
    pub area_mm2: f64,
}

/// What a scan is lined up with its page by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum LineUpBy {
    /// The four corner marks of a DocuGrid export.
    Marks,
    /// What is printed on the page.
    Content,
}

impl From<LineUpBy> for LineUp {
    fn from(by: LineUpBy) -> Self {
        match by {
            LineUpBy::Marks => Self::Marks,
            LineUpBy::Content => Self::Content,
        }
    }
}

impl From<LinedUpBy> for LineUpBy {
    fn from(by: LinedUpBy) -> Self {
        match by {
            LinedUpBy::Marks => Self::Marks,
            LinedUpBy::Content => Self::Content,
        }
    }
}

/// The ink kept from a scan, placed on the page (mm from the top-left).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InkView {
    pub x_mm: f64,
    pub y_mm: f64,
    pub w_mm: f64,
    pub h_mm: f64,
    pub page_share: f64,
    /// PNG with transparency, as base64.
    pub png: String,
}

/// A signed PDF's sign-back record, as checked.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SignbackRecord {
    /// Everything below checks out.
    pub ok: bool,
    pub original_intact: bool,
    pub original_readable: bool,
    /// How often the PDF was signed back.
    pub rounds: usize,
    /// One for each round; more means that it was saved again afterwards.
    pub updates_after_original: usize,
    pub overlay_locked: bool,
    pub original_sha256: String,
    pub original_length: usize,
    pub signed_sha256: String,
    pub tool: String,
    pub pages: Vec<SignbackPageRecord>,
}

/// One page's entry in the record.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SignbackPageRecord {
    /// The round it was signed in: 1 is the first.
    pub round: usize,
    /// 1-based.
    pub page: usize,
    pub scan_sha256: String,
    pub ink_sha256: String,
    pub match_score: f64,
    pub findings: usize,
    pub ink_edits: usize,
    /// `content` is a weaker check than `marks`.
    pub lined_up_by: LineUpBy,
    /// Spots matched by hand to line it up; 0 when it lined itself up.
    pub spots_by_hand: usize,
}

/// A picture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImageView {
    pub asset: String,
    pub mime: String,
    pub data_base64: String,
    pub width: u32,
    pub height: u32,
    /// What was done to it when it was added, in plain words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A sheet in the navigator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SheetView {
    pub name: String,
    pub hidden: bool,
    /// Tab colour `#RRGGBB`.
    pub color: Option<String>,
}

/// One chart in the Charts panel.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChartEntry {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub kind: ChartKind,
    /// Where the data comes from, in words ("Calc table Loans", "Data view
    /// Q1 by branch", "Fixed values").
    pub source: String,
    /// Follows its Calc table or Data view.
    pub live: bool,
    /// Document blocks that show it, in document order.
    pub blocks: Vec<String>,
}

/// A blank table's size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct BlankTable {
    pub columns: i32,
    pub rows: i32,
}

/// What an impact check is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "name", rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum CalcTarget {
    Sheet(String),
    Table(String),
    Name(String),
}

/// Where something is used, before a rename or delete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImpactView {
    /// One sentence, e.g. "Loans is used in 4 sentences, 1 chart and 2 formulas."
    pub summary: String,
    /// Paragraphs, headings, lists and captions with a Data Pill or equation that uses it.
    pub sentences: usize,
    pub table_blocks: usize,
    pub charts: usize,
    pub formulas: usize,
    /// Data pipelines that fill the table(s).
    pub pipelines: usize,
    /// Tables that go with a sheet.
    pub tables: Vec<String>,
    /// Formulas by address, at most 50.
    pub formula_cells: Vec<String>,
}

/// A calculation table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TableView {
    pub name: String,
    pub sheet: String,
    pub header_row: i32,
    pub left_col: i32,
    pub columns: Vec<String>,
    pub rows: i32,
    /// Pipeline that fills it, if any.
    pub source: Option<String>,
}

/// One cell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CellView {
    /// Formatted value.
    pub text: String,
    /// Source formula, if any.
    pub formula: Option<String>,
    /// `number`, `text`, `bool`, `error` or `empty`.
    pub kind: &'static str,
    /// Bold, italic, colours, borders and alignment, when set.
    #[serde(skip_serializing_if = "CellLook::is_plain")]
    pub look: CellLook,
}

/// A column of a mail merge's table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MergeColumn {
    pub name: String,
    /// The setting of the open document that it fills.
    pub fills: Option<String>,
    /// A setting that would hold it, with the first row's value; none when
    /// its name can't be made one.
    pub setting: Option<Setting>,
}

/// A merged cell of a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SpanView {
    /// 0 is the column names.
    pub row: usize,
    pub col: usize,
    pub rows: usize,
    pub cols: usize,
}

/// Sources and pipelines.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DataView {
    pub sources: Vec<SourceView>,
    pub pipelines: Vec<PipelineView>,
    pub trust_pending: Vec<LinkedFileView>,
    /// Links between tables (part 4b-7d).
    pub relationships: Vec<RelationshipView>,
}

/// A link between two Data panel tables.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RelationshipView {
    pub id: String,
    /// The table whose key may repeat (its pipeline ID).
    pub many: String,
    pub many_column: String,
    /// The table whose key should appear once.
    pub one: String,
    pub one_column: String,
    pub kind: Cardinality,
    /// Tables (by name) with a Related columns step on this link.
    pub used_by: Vec<String>,
}

/// A data source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceView {
    pub id: String,
    pub display_name: String,
    /// `csv`, `parquet`, `excel`, `clipboard` or `snapshot`.
    pub kind: &'static str,
    /// File name of a linked file.
    pub file_name: Option<String>,
    /// Whether it may be read now.
    pub readable: bool,
}

/// A pipeline.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PipelineView {
    pub id: String,
    /// A view's own name; absent for a pipeline on a source.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub input: String,
    pub steps: Vec<PipelineStep>,
    /// Steps switched off, by position.
    pub off: Vec<usize>,
    /// Calc tables it fills.
    pub tables: Vec<String>,
    /// The pivot table builder's layout, for a view it made.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pivot: Option<PivotLayout>,
}

/// One column in Summarise columns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ColumnSummary {
    pub name: String,
    /// DuckDB type name.
    #[serde(rename = "type")]
    pub kind: String,
    pub filled: u64,
    pub empty: u64,
    pub distinct: u64,
    pub lowest: Option<String>,
    pub highest: Option<String>,
}

/// A Data view's name in SQL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SqlTableView {
    /// The name to type in SQL.
    pub name: String,
    /// The pipeline it reads.
    pub pipeline: String,
    /// The name shown in the Data panel.
    pub shown: String,
    /// Whether SQL can change it (a SQL table).
    pub owned: bool,
    /// Whether it is a saved SQL view (SQL can replace or drop it).
    pub view: bool,
}

/// One SQL change log entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SqlLogEntry {
    pub at: String,
    pub statement: String,
    pub table: String,
    pub rows: u64,
    /// First 12 hex digits of the table's BLAKE3 before and after.
    pub before: Option<String>,
    pub after: Option<String>,
}

/// A page of rows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RowsView {
    pub columns: Vec<String>,
    pub types: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
    pub offset: u64,
    pub total: u64,
}

/// A figure of a pivot table, as `pivot_rows` takes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PivotFigureName {
    pub pivot: String,
    pub row: Vec<String>,
    pub column: String,
}

/// A page of the rows behind a figure of a pivot table.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PivotRowsView {
    pub pivot: String,
    /// What the figure is: "Sum of Amount for Region = East".
    pub figure: String,
    /// The figure as the rows give it, before it is shown as a share, a rank
    /// or the like.
    pub value: Option<String>,
    /// The figure as the pivot table shows it.
    pub shown: Option<String>,
    /// The table that the rows are from, and all that can be asked for.
    pub table: String,
    pub tables: Vec<String>,
    #[serde(flatten)]
    pub rows: RowsView,
    /// What to know about it, in words.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// The pivot table behind a table cell on the pages.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CellPivot {
    /// Its view.
    pub view: String,
    /// The groups that the cell is in, the innermost last, by name.
    pub groups: Vec<String>,
    /// All its outermost groups.
    pub outer: Vec<String>,
    /// The groups that are closed.
    pub closed: Vec<String>,
}

/// A column that a pivot table can use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PivotField {
    pub name: String,
    /// Its type in the data engine, and whether that is a number.
    pub kind: String,
    pub number: bool,
    /// The linked table that it comes from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table: Option<String>,
    /// What the way to that table goes through, when it has more than one
    /// link or isn't the only way.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub way: Option<String>,
    /// Each row here has many rows there: it goes in values only, summed up.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub summed: bool,
}

/// The shield popover.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SecurityView {
    pub protected: bool,
    pub keyfile: bool,
    pub crash_dumps_blocked: bool,
    pub memory_locked: bool,
    pub data_worker_sandboxed: Option<bool>,
    /// Which sandbox the data worker runs in: `app_container`,
    /// `low_integrity` (Windows fallback) or `none` (development build);
    /// `None` until the worker starts.
    pub data_worker_isolation: Option<String>,
    /// Sandbox settings this Windows version refused for the data worker
    /// and that were left out (older Windows 10, part 6-1).
    pub data_worker_relaxed: Vec<String>,
    /// Which sandbox the render worker runs in (part 6-1): as for the data
    /// worker, or `in_app` when layout runs inside the app, or
    /// `not_started` when the worker could not start.
    pub render_worker_isolation: String,
    /// Sandbox settings left out for the render worker.
    pub render_worker_relaxed: Vec<String>,
    pub trust_pending: usize,
    /// How many commands agents have run on this file through `dgd`.
    pub agent_actions: u64,
    /// When the last one ran (UTC), if any.
    pub agent_last: Option<String>,
}

/// One template to pick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TemplateView {
    pub id: String,
    pub name: String,
    pub description: String,
}

/// One field of a template, to ask for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TemplateFieldView {
    pub name: String,
    pub label: String,
    pub example: String,
    pub required: bool,
    /// It takes several lines.
    pub multiline: bool,
    /// Longest value, in characters.
    pub max_chars: usize,
}
