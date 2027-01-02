//! `dgd mcp`: the local tool server (part 6-4).
//!
//! A Model Context Protocol server over standard input and output: one
//! JSON-RPC message per line, no network port. Each command agents may use
//! is one tool, with the command's own JSON Schema. A tool call runs the
//! same way as a line given to `dgd run`, so the folder grants, the
//! people-only refusals and the agent log all apply unchanged.
//!
//! Some AI apps take only so many tools. For them, [`ToolSet::Few`] offers
//! the main commands as tools, and two more tools that list and run all the
//! others (Phase 13). [`ToolSet::Small`] is fewer still, with short texts and
//! flat inputs only, for a small AI model on the PC (gap 6, rule 7).

use serde_json::{Map, Value, json};

use crate::agent::Agent;
use crate::grants::Grants;
use crate::policy::Policy;
use crate::schema::{CommandSchema, command_schemas};

/// Protocol versions this server speaks, newest first.
pub const PROTOCOL_VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

/// Which tools the server offers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ToolSet {
    /// Every command agents may use.
    #[default]
    All,
    /// [`MAIN_COMMANDS`], with [`MORE_COMMANDS`] and [`RUN_COMMAND`] for the
    /// rest.
    Few,
    /// [`SMALL_COMMANDS`], each with a short description and only flat
    /// inputs, and the two tools for the rest: for a small local AI model.
    Small,
}

impl std::str::FromStr for ToolSet {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "all" => Ok(Self::All),
            "few" => Ok(Self::Few),
            "small" => Ok(Self::Small),
            other => Err(format!("--tools is all, few or small, not {other}")),
        }
    }
}

/// The commands that are tools of their own in [`ToolSet::Few`]: enough to
/// make a report from data or a template, check it, and export it.
pub const MAIN_COMMANDS: [&str; 36] = [
    "state",
    "outline",
    "document",
    "new_document",
    "open_document",
    "templates",
    "template_open",
    "template_create",
    "add_text",
    "paste",
    "insert",
    "set_text_kind",
    "format_text",
    "format_paragraphs",
    "edit",
    "replace",
    "undo",
    "insert_image",
    "set_report_look",
    "calc_overview",
    "calc_cells",
    "calc_set_cells",
    "calc_create_table",
    "data_add_file",
    "data_state",
    "data_sql_run",
    "add_pivot",
    "data_send_to_calc",
    "refresh_all",
    "chart_from_table",
    "proofread",
    "preview",
    "save",
    "save_as",
    "export_pdf",
    "export_docx",
];

/// The commands that are tools of their own in [`ToolSet::Small`]: look,
/// write, put in, format, fill a cell, sum up, undo, save and export. Every
/// input of these is a plain value or a list of plain values.
pub const SMALL_COMMANDS: [&str; 13] = [
    "outline",
    "open_document",
    "add_text",
    "insert",
    "set_text_kind",
    "format_text",
    "replace",
    "undo",
    "calc_set_cell",
    "add_pivot",
    "refresh_all",
    "save",
    "export_pdf",
];

/// Fields that only the app's window sends, and how a pivot table and its
/// numbers look in the report, left out of the tools of [`ToolSet::Small`]: the commands
/// still take them.
const WINDOW_FIELDS: [&str; 13] = [
    "ids",
    "line_after",
    "places",
    "at",
    "coalesce",
    "rtf",
    "picture_base64",
    "form",
    "repeat_labels",
    "blank_lines",
    "subtotals_on_top",
    "total_column",
    "formats",
];

/// How the instructions go with [`ToolSet::Small`], before the folders.
const SMALL_TEXT: &str = "DocuGrid makes reports. Work in small steps, one command at a time.\n\
     1. Look first: outline lists the headings, figures, tables and charts, by the IDs and names that the \
     other tools take. outline {part: <heading ID>} lists the blocks under a heading, outline {table: <name>} \
     a table's columns.\n\
     2. Write: add_text puts in text after a block (after: its ID) or at the end of a heading's part (under: \
     its ID); insert puts in a page break, picture, table, chart and more; set_text_kind and format_text \
     change text; replace changes words.\n\
     3. Never type or work out a figure yourself. Put it, or its formula, in a cell with calc_set_cell and \
     write that cell in the text as a live value: {Sheet1!B2}, or {Name} for a named cell. An answer with a \
     warning did what you asked, and says which figure you typed: undo it and do it this way, or keep it if \
     your user gave it to you.\n\
     4. When a command is refused, nothing changed. Read the message: it says what was wrong and lists the \
     names you can use.\n\
     5. To check a command first, send it with dry_run: true: the answer says what it would do, and nothing \
     changes. undo takes back the last command.\n\
     6. save, then export_pdf.\n\
     Every other command works too: more_commands lists them, run_command {command, arguments} runs one. \
     Tools that open or write a file take \"file\": a full path inside these folders:\n";

/// The tool of [`ToolSet::Few`] that lists the other commands.
pub const MORE_COMMANDS: &str = "more_commands";
/// The tool of [`ToolSet::Few`] that runs any command.
pub const RUN_COMMAND: &str = "run_command";

/// How the instructions begin with [`ToolSet::Few`].
const FEW_TOOLS: &str = "Only the main commands are tools of their own here. Every other command named \
     below works too: run_command {command, arguments} runs it, more_commands lists them all, and \
     more_commands {names} gives the fields they take. ";

/// The server: one agent session and the tool list.
pub struct Server {
    agent: Agent,
    set: ToolSet,
    /// Every command agents may use, tool of its own or not.
    commands: Vec<CommandSchema>,
    tools: Vec<Value>,
    instructions: String,
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server")
            .field("tools", &self.tools.len())
            .finish_non_exhaustive()
    }
}

fn shown(path: &std::path::Path) -> String {
    let s = path.display().to_string();
    s.strip_prefix(r"\\?\").map(str::to_owned).unwrap_or(s)
}

fn instructions(grants: &Grants, set: ToolSet) -> String {
    let mut text = match set {
        ToolSet::All => String::new(),
        ToolSet::Few => FEW_TOOLS.to_owned(),
        ToolSet::Small => SMALL_TEXT.to_owned(),
    };
    if set != ToolSet::Small {
        text.push_str(
        "DocuGrid makes reports as .dgd documents and exports them to PDF and Word. \
         One file is open at a time; new_document starts one, open_document opens one. Both, and \
         template_create, refuse while the open one has changes that aren't saved: save first, or send \
         discard_unsaved: true to lose them. \
         Look with outline first: it lists the open document's headings and figures and the file's tables, with \
         column types and a few values, by the names and IDs that the other commands take; outline {part: <ID of a \
         heading or section>} lists the blocks in it, outline {table} all of a table's columns. document gives the \
         whole text, which can be long. \
         DocuGrid calculates, never you: put a figure or its formula in a Calc cell and write the cell in the text \
         as a live value. An answer with a warning did what you asked, but names figures you typed that no table \
         has; keep those only if your user gave them to you. \
         Any command that changes or writes something says in plain words what it would do, and does nothing, with \
         dry_run: true; a dry run is refused as the command would be. \
         undo takes back the last change to the file, whatever it was (text, Calc, a chart, data, the look, the \
         list of documents), one step for each command, and says in undone what that was; redo makes it again. \
         A file can hold several documents that share its tables, charts and look, such as a monthly and a \
         quarterly report: documents lists them in their groups, add_document {title, group} adds an empty one and \
         opens it, duplicate_document {id} adds a copy, switch_document {id} opens another. rename_document {id, \
         name}, move_document {id, group, at}, add_group, rename_group {name, to} and move_group {name, at} \
         arrange them; delete_document {id} and delete_group {name} can be taken back with restore_deleted until \
         the file is closed. Edits, previews and exports are of the open one, and what was typed in a \
         document is undone with that one open; \
         save writes them all. \
         Each document has settings of its own, named values such as its period, so that the same data gives each \
         one its own numbers: set_document_setting {name: \"Period\", value: {type: \"text\"|\"number\"|\"date\", \
         value: \"Q4 2026\"}} sets one (dates are YYYY-MM-DD; without value it is removed), and state lists them, with \
         missing_settings that something reads and the document hasn't. A data pill and a Calc formula read one as \
         Settings[Period]; a filter step of a Data view as {\"op\":\"filter\",\"condition\":{\"kind\":\"compare\",\
         \"left\":{\"kind\":\"column\",\"name\":\"Period\"},\"op\":\"eq\",\"right\":{\"kind\":\"setting\",\
         \"name\":\"Period\"}}}. Tables and charts of such a view are worked out for each document. \
         Write and format by name: add_text puts in a paragraph, heading or list after a block or at the end of a \
         heading's part, set_text_kind makes text one of them, format_text changes how words look, \
         format_paragraphs how paragraphs stand, format_list and move_list_item a list. paste takes in HTML or text \
         copied elsewhere, cleaned, with its tables as Calc tables. edit does all the rest, \
         on whole blocks. Text goes in as given, so send curly quotes and \
         dashes where you want them (AutoCorrect is only for typing). \
         find and replace work on its whole text, and \
         count_words counts it; proofread checks its spelling and English grammar. \
         Standard paragraphs (a disclaimer, say) can be kept with the report: edit's save_text keeps \
         one under a name, saved_texts lists them and insert_saved_text puts one in. \
         A sparkline inline draws one row or column of Calc as a small chart in the sentence. \
         Citations: edit's save_source keeps a work the report cites (id, kind, authors as \
         \"Family, Given\", title, year, container, publisher, https url), a citation inline \
         {\"type\":\"citation\",\"source\":id,\"pages\":\"12\"} cites it, a bibliography block lists the \
         works cited, set_citation_style picks author_date or numbered, and citations lists them all. \
         Index: marks {\"index\":{\"term\":\"Ratios\",\"sub\":\"LCR\"}} on a text run lists those words in \
         the index (sub is optional), an index block prints it with page numbers, index_terms lists the terms. \
         Notes: a footnote inline {\"type\":\"footnote\",\"inlines\":[...]} is a footnote, with \"endnote\":true \
         an endnote; the edit command set_endnote_place {at: report|section} says where endnotes are printed. \
         The edit command set_details {details: {author, subject, keywords: [...]}} fills in the properties of \
         the PDF and the Word copy. \
         A cross_ref inline {\"type\":\"cross_ref\",\"target\":block id} says that block's number or title. A contents \
         block {\"type\":\"contents\",\"list\":\"headings\"|\"tables\"|\"figures\",\"title\",\"levels\"} lists them with \
         their pages. \
         Comments: the edit command add_comment {comment: {id, block, author, text, created}} puts one on a \
         block, or on the text runs of that block whose marks have {\"comments\":[id]}; replace_comment answers it \
         (replies: [{author, text, created}]) or resolves it (resolved: true), remove_comment deletes it, and \
         comments lists them. They print nowhere, but the Word copy has them. \
         Tracked changes: words put in have marks {\"track\":{\"inserted\":{author, at}}} and words taken out stay, with \
         {\"track\":{\"deleted\":{author, at}}} (any other inline has \"track\" itself). While the document's \
         track_changes is true (the edit command set_track_changes {on}) mark your own edits so; replace does it by \
         itself. An export shows the text with all of them made. changes lists them with an id each; settle_changes \
         {accept, ids} accepts or rejects those, or all of them without ids. \
         Templates: templates lists them; template_open {id} (or file, for one of your own) checks one and says \
         which fields it asks for; template_create {values: {field: text}} then makes a new report from it in \
         place of the open one, or with add_to: a group's name, a document of the open file. \
         Pivot tables: add_pivot sums up a table by the columns you name (pivot_fields lists them), and \
         change_pivot changes one, and closes and opens its groups in the report. pivot_rows shows the rows \
         behind one of its figures, named by its row labels and its column. \
         Sample figures: a report made from a template can have some (sample_tables and sample_pivots in the \
         state). Put the real figures in those tables with calc_set_cells, then refresh_all; keep_sample_figures \
         {tables} says that some are right as they are. \
         Characters: marks also take script (super or sub), small_caps and \
         letter_spacing_tenths_pt (-50 to 200). \
         Spacing: a paragraph, heading or list has a format (space_before_pt, space_after_pt, \
         line_percent, indents in tenths of a mm, tabs [{at_tenths_mm, align start|center|end|decimal, \
         leader none|dots|dashes|line}] for a tab character in the text, keep_with_next, keep_together, \
         page_break_before, allow_lone_lines, border {top, bottom, start, end, style \
         solid|dashed|dotted|double, width_tenths_pt, color, padding_tenths_mm}, shading \"#RRGGBB\", \
         no_line_numbers, no_hyphenation, drop_cap_lines 2 to 6 (a large first letter); an empty paragraph with a bottom border alone is a divider \
         line); the edit command set_block_format sets it alone, and what it leaves out is automatic. \
         set_hyphenation {on} breaks long English words with a hyphen in the whole report. \
         set_whole_fonts {on} keeps the PC's fonts whole in the file, for others to go on writing with them, or \
         only the letters used; the answer's notes, and in_file in fonts, say what comes of it. \
         A picture with more pixels than the page can show is made smaller when it is added, and note says so; \
         set_full_pictures {on} keeps all of them for pictures added after it. \
         set_report_look {look: {body_size_pt 6 to 24, heading_size_pt [Heading 1, 2, 3] or all six, text_color, \
         heading_color, link_color, callout_fill, number_headings, font, hyphenate}} changes the look of the whole \
         report; what is left out stays, and type_look in the state has what it is now. \
         Headings have a level 1 to 6 and, as paragraphs, align start|center|end|justify. Lists: a list block has ordered, items [{inlines, children}] and look \
         {markers, start, continues}, all optional: markers gives each level's as its first item is written \
         (\"1.\", \"a)\", \"(i)\", \"1.1\" for numbers with those above, or one sign as a bullet), start \
         is the first number, continues: true goes on from the nearest list above with the same kind of numbers. \
         Own styles: save_style {style: {name, kind paragraph|character, text: marks, align, format}} adds a named \
         look, with id it changes that one, name included; remove_style {id} deletes it; styles in the state \
         lists them by id. A paragraph, heading or list uses one with format {\"style\":id}, words with marks \
         {\"style\":id}, and a change to the style changes them all. What the format or marks set themselves goes \
         over the style; bold, italic, underline, strike and small_caps turn over what it says; not_from_style \
         [align, space_before, space_after, line_spacing, indents, tabs, page_flow, border, shading, line_numbers, \
         hyphenation, drop_cap] keeps those parts as the paragraph has them, automatic too. \
         The documents of a file share this look and these styles. scope: \"document\" with set_report_look, \
         set_document_font, set_hyphenation or save_style (id, and the whole style as it should look) changes it \
         for the open document alone, which keeps only what differs and follows the file in the rest; without \
         scope it is for the whole file. The state has the document's changes in own_look and the file's own look \
         in file_look; follow_file_look {style: id} takes back those to a style, and without style those to the \
         report's look. \
         Tables: a table block has lines all|rows|header|none (the table's own light lines); calc_format \
         sets a range's look, {\"type\":\"border\",\"value\":{\"edges\":\"all\"|\"outside\"|\"inside\"|\"top\"|\
         \"bottom\"|\"left\"|\"right\",\"line\":{\"style\":\"thin\"|\"medium\"|\"thick\"|\"dashed\"|\"dotted\"|\
         \"double\",\"color\"}}} (no line: taken away), text_color and vertical top|middle|bottom|general; \
         calc_merge {sheet, range, change merge|center|across|unmerge} merges cells within a table's \
         names or within its data. \
         Page setup: each section names a Master Page; set_page_setup changes one (paper, orientation, \
         margins and binding in mm, mirrored margins, page numbers, contents lists, whether the first \
         page and even pages have headers and footers of their own), or with new_name makes a copy of it, \
         and section puts that section on it; page_looks in the state shows them all. \
         It also sets what is behind the text: a watermark (words or a picture), a background (a \
         colour, a picture, a band along one edge) and a border; what is in all_pages is set on \
         every master page as well, and line_numbers {restart page|section|report, every} (every 0: \
         none). export_pdf's preset print_shop adds bleed and crop marks. \
         set_running writes a header or footer (pages: other, first or even) from text, page_number, \
         page_count, document_title, section_title, date and picture parts (a picture's asset comes \
         from add_image). An image or chart block's place is left, center or right. \
         A picture: set_figure {block, change: {crop, rotate, border, width, place, wrap}} changes one, or places a \
         chart; wrap: true lets the paragraphs after it stand beside it. What a crop hides stays in the .dgd file. \
         add_sidebar {after, blocks, text normal|quote|key_figure} puts a sidebar, a pull quote or a key figure \
         beside a paragraph, and set_sidebar {blocks, look} changes one, or without look makes it ordinary text. \
         Free-layout pages, for a cover or a brochure: add_free_layout {id, before} adds a section with an empty \
         page, add_frame {frame: {id, section, page, rect {x, y, w, h}, blocks or shape \
         rectangle|rounded_rectangle|ellipse|line, look {fill, line, inset}}} puts a box on it, in tenths of a mm \
         from the paper's top left corner; continues: <frame> in place of blocks lets that frame's text run on \
         to the new one, and link_frames {from, to} does so with two that are there; change_frame, delete_frame and delete_frame_page change them, and frames \
         lists them with the paper's size, the layers and the reading order. A block on such a page belongs to a \
         frame, so there add and remove blocks with change_frame's blocks, not with edit's insert_block; \
         replace_block works as elsewhere. \
         Check it with document, preview (the first pages) or page_map \
         (where each block lands); live_layout, then live_svgs, draws any pages. \
         data_sql_run reads the Data views with SQL and changes SQL tables; only with keep: true does \
         the statement join the SQL history that people see in the SQL Editor and that is saved in the \
         file (data_sql_history lists it). \
         Then save or save_as, and export_pdf or export_docx. They export the open document; with \
         group {name, title, numbers restart|run_on, cover, contents}, all optional, they make one file of \
         the documents of a group (without a name, of the open document's), each with its own settings and \
         look: page, heading, table and figure numbers start again in each (restart) or run on, cover and \
         contents (true) add a cover with the title and a contents list of the group, and problems name \
         the document they are in. Mail merge: merge {table, name_by, one_file} exports the open document \
         once for each row of a Calc table that isn't empty, 500 at most. A document setting with a column's \
         name has the row's value in that copy, and so has all that reads Settings[Name]; the document stays \
         as it is. It writes a file for each row beside \"file\", called after it and the row's name_by column \
         (default: the first), never over one that is there; one_file: true puts the copies in one file. \
         mail_merge_table {table, name_by} says which settings the columns fill, a setting for each column \
         to add with set_document_setting, and the rows' names; preview's merge_row {table, row} (from 0) \
         shows one copy. \
         Sign-back: signback_open_pdf takes an exported PDF, any other PDF, or a signed one for its next round; \
         signback_add_scan checks a scan of a signed page against it (lined_up_by content is a weaker check \
         than marks: pass its notes on; an error with by_hand can take spots the person points out on both \
         pictures of signback_refused_scan), signback_save writes the signed PDF \
         (set its accept_ options only when the person has looked at what they name), \
         and signback_next_round opens that one to add what others sign later. \
         Tools that open or write a file take \"file\": a full path inside these folders:\n",
    );
    }
    let mut any = false;
    for (dir, level) in grants.folders() {
        any = true;
        text.push_str(&format!("- {} ({})\n", shown(dir), level.allows()));
    }
    if !any {
        text.push_str("- none: this server can't open or write files\n");
    }
    text.push_str(
        "Linked files and saved SQL views from a file stay blocked until a person trusts \
         them in the app. Passphrases, keyfiles, protected files, windows and links are for \
         people. Each change, save and export is noted in the file's agent log, which the \
         app shows under its shield.",
    );
    text
}

/// Whether `name` is a tool of its own in `set`.
fn is_main(set: ToolSet, name: &str) -> bool {
    match set {
        ToolSet::All => true,
        ToolSet::Few => MAIN_COMMANDS.contains(&name),
        ToolSet::Small => SMALL_COMMANDS.contains(&name),
    }
}

/// The first sentence of a description, and its example, for
/// [`ToolSet::Small`].
fn small_description(c: &CommandSchema) -> String {
    let first = first_sentence(&c.description).trim_end();
    c.example
        .map_or_else(|| first.to_owned(), |e| format!("{first} Example: {e}"))
}

/// `schema` (a field's) as a plain value or a list of plain values, with
/// its definitions in `defs` put in place and the texts inside it left out;
/// `None` when it is more than that.
fn plain_field(schema: &Value, defs: &Value, in_list: bool) -> Option<Value> {
    let mut out = schema.clone();
    if let Some(name) = schema["$ref"]
        .as_str()
        .and_then(|r| r.strip_prefix("#/$defs/"))
    {
        out = plain_field(&defs[name], defs, in_list)?;
    }
    let obj = out.as_object_mut()?;
    if obj.contains_key("properties") || obj.get("type").is_some_and(|t| t == "object") {
        return None;
    }
    for key in ["description", "format", "minimum", "maximum", "title"] {
        obj.remove(key);
    }
    // A default that says nothing: null, or an empty list.
    if obj
        .get("default")
        .is_some_and(|d| d.is_null() || d.as_array().is_some_and(Vec::is_empty))
    {
        obj.remove("default");
    }
    // Choices of words, each with a text of its own: one list of them.
    for key in ["oneOf", "anyOf"] {
        let Some(all) = obj.remove(key) else { continue };
        let parts: Vec<Value> = all
            .as_array()?
            .iter()
            .map(|v| plain_field(v, defs, in_list))
            .collect::<Option<_>>()?;
        let mut words = Vec::new();
        let mut null = false;
        for part in &parts {
            match (part.get("const"), part.get("enum"), part.get("type")) {
                (Some(c), _, _) => words.push(c.clone()),
                (None, Some(Value::Array(e)), _) => words.extend(e.iter().cloned()),
                (None, None, Some(t)) if t == "null" => null = true,
                _ => {
                    obj.insert(key.to_owned(), Value::Array(parts));
                    words.clear();
                    break;
                }
            }
        }
        if !words.is_empty() {
            obj.insert("enum".to_owned(), Value::Array(words));
            obj.insert(
                "type".to_owned(),
                json!(if null {
                    json!(["string", "null"])
                } else {
                    json!("string")
                }),
            );
        }
    }
    obj.remove("$ref");
    if let Some(items) = obj.remove("items") {
        if in_list {
            return None;
        }
        obj.insert("items".to_owned(), plain_field(&items, defs, true)?);
    }
    Some(out)
}

/// A tool's schema for [`ToolSet::Small`]: without [`WINDOW_FIELDS`] and
/// fields that aren't plain values or lists of them, which the command still
/// takes by `run_command`.
fn small_schema(schema: &Value) -> Value {
    let defs = schema.get("$defs").cloned().unwrap_or(Value::Null);
    let mut out = schema.clone();
    let Some(obj) = out.as_object_mut() else {
        return out;
    };
    obj.remove("$defs");
    let mut kept = Map::new();
    if let Some(props) = schema["properties"].as_object() {
        for (name, field) in props {
            if WINDOW_FIELDS.contains(&name.as_str()) {
                continue;
            }
            if let Some(mut plain) = plain_field(field, &defs, false) {
                if let Some(text) = field.get("description") {
                    plain["description"] =
                        Value::from(text.as_str().unwrap_or_default().replace('\n', " "));
                }
                kept.insert(name.clone(), plain);
            }
        }
    }
    if let Some(required) = obj.get_mut("required").and_then(Value::as_array_mut) {
        required.retain(|r| r.as_str().is_some_and(|r| kept.contains_key(r)));
    }
    obj.insert("properties".to_owned(), Value::Object(kept));
    out
}

fn tool_list(commands: &[CommandSchema], set: ToolSet) -> Vec<Value> {
    let mut tools: Vec<Value> = commands
        .iter()
        .filter(|c| is_main(set, c.name))
        .map(|c| {
            let (description, input_schema) = if set == ToolSet::Small {
                (small_description(c), small_schema(&c.input_schema))
            } else {
                (c.full_description(), c.input_schema.clone())
            };
            let read_only = matches!(c.policy, Policy::Read | Policy::OpenToRead);
            let destructive = matches!(c.policy, Policy::Save | Policy::Export | Policy::Open)
                || c.name == "new_document";
            json!({
                "name": c.name,
                "description": description,
                "inputSchema": input_schema,
                "annotations": {
                    "readOnlyHint": read_only,
                    "destructiveHint": !read_only && destructive,
                    "openWorldHint": false,
                },
            })
        })
        .collect();
    if set != ToolSet::All {
        tools.extend(general_tools());
    }
    tools
}

/// The two tools that stand for all commands without one of their own.
fn general_tools() -> [Value; 2] {
    [
        json!({
            "name": MORE_COMMANDS,
            "description": "The commands that have no tool of their own, each with what it does; with names, \
                the full description and the JSON Schema of the arguments of those commands. Run them with \
                run_command.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "names": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "The commands to describe in full. Leave it out for the list.",
                    },
                },
                "additionalProperties": false,
            },
            "annotations": { "readOnlyHint": true, "destructiveHint": false, "openWorldHint": false },
        }),
        json!({
            "name": RUN_COMMAND,
            "description": "Run a DocuGrid command by its name, as listed by more_commands. It answers as a \
                tool of its own would, with the same folder limits.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "command": { "type": "string", "description": "The command's name." },
                    "arguments": {
                        "type": "object",
                        "description": "Its arguments, as more_commands gives them for that name.",
                    },
                },
                "required": ["command"],
                "additionalProperties": false,
            },
            "annotations": { "readOnlyHint": false, "destructiveHint": true, "openWorldHint": false },
        }),
    ]
}

/// The first sentence of a description, for the list of commands.
fn first_sentence(text: &str) -> &str {
    text.find(". ").map_or(text, |end| &text[..=end])
}

fn error_answer(message: &str) -> Value {
    json!({ "kind": "error", "message": message })
}

/// `arguments` of a call: an object, or nothing.
fn arguments(value: Option<&Value>) -> Option<Map<String, Value>> {
    match value {
        None | Some(Value::Null) => Some(Map::new()),
        Some(Value::Object(m)) => Some(m.clone()),
        Some(_) => None,
    }
}

/// The result of a tool call: the answer as text, marked when it is an
/// error.
fn tool_result(id: &Value, answer: &str) -> String {
    let is_error = serde_json::from_str::<Value>(answer)
        .ok()
        .is_some_and(|a| a["kind"] == "error");
    reply(
        id,
        json!({ "content": [ { "type": "text", "text": answer } ], "isError": is_error }),
    )
}

fn reply(id: &Value, result: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}

fn fail(id: &Value, code: i64, message: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }).to_string()
}

impl Server {
    /// A server for these folders that offers this set of tools.
    #[must_use]
    pub fn new(agent: Agent, grants: &Grants, set: ToolSet) -> Self {
        let mut commands = command_schemas();
        commands.retain(|c| !matches!(c.policy, Policy::PeopleOnly(_)));
        Self {
            agent,
            set,
            tools: tool_list(&commands, set),
            commands,
            instructions: instructions(grants, set),
        }
    }

    /// The tools offered (tests look inside).
    #[must_use]
    pub fn tools(&self) -> &[Value] {
        &self.tools
    }

    /// Handles one message. Returns the line to send back, or `None` for a
    /// notification.
    pub fn handle(&mut self, line: &str) -> Option<String> {
        if line.len() > docugrid_core::ipc::MAX_REQUEST_BYTES {
            return Some(fail(&Value::Null, INVALID_REQUEST, "message too large"));
        }
        let msg: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                return Some(fail(
                    &Value::Null,
                    PARSE_ERROR,
                    &format!("parse error: {e}"),
                ));
            }
        };
        let Some(obj) = msg.as_object() else {
            return Some(fail(
                &Value::Null,
                INVALID_REQUEST,
                "one JSON-RPC message per line; batches are not taken",
            ));
        };
        let method = obj.get("method").and_then(Value::as_str);
        let Some(id) = obj.get("id").filter(|i| i.is_string() || i.is_number()) else {
            // A notification (or an answer to a request we never send).
            return None;
        };
        let Some(method) = method else {
            return Some(fail(id, INVALID_REQUEST, "missing method"));
        };
        let params = obj.get("params").cloned().unwrap_or(Value::Null);
        Some(match method {
            "initialize" => {
                let asked = params.get("protocolVersion").and_then(Value::as_str);
                let version = asked
                    .filter(|v| PROTOCOL_VERSIONS.contains(v))
                    .unwrap_or(PROTOCOL_VERSIONS[0]);
                reply(
                    id,
                    json!({
                        "protocolVersion": version,
                        "capabilities": { "tools": { "listChanged": false } },
                        "serverInfo": {
                            "name": "dgd",
                            "title": "DocuGrid",
                            "version": env!("CARGO_PKG_VERSION"),
                        },
                        "instructions": self.instructions,
                    }),
                )
            }
            "ping" => reply(id, json!({})),
            "tools/list" => reply(id, json!({ "tools": self.tools })),
            "tools/call" => self.call(id, &params),
            _ => fail(id, METHOD_NOT_FOUND, &format!("unknown method {method}")),
        })
    }

    fn call(&mut self, id: &Value, params: &Value) -> String {
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return fail(id, INVALID_PARAMS, "tools/call needs a tool name");
        };
        let general = self.set != ToolSet::All && (name == MORE_COMMANDS || name == RUN_COMMAND);
        if !general && let Err(why) = self.check_command(name) {
            return fail(id, INVALID_PARAMS, &why);
        }
        let Some(args) = arguments(params.get("arguments")) else {
            return fail(id, INVALID_PARAMS, "arguments must be an object");
        };
        let answer = match name {
            MORE_COMMANDS if general => self.more_commands(&args).to_string(),
            RUN_COMMAND if general => self.run_command(&args),
            _ => self.run(name, args),
        };
        tool_result(id, &answer)
    }

    /// Whether agents may use command `name`, or why not. With few tools, a
    /// command without one may still be called by its name.
    fn check_command(&self, name: &str) -> Result<(), String> {
        if self.commands.iter().any(|c| c.name == name) {
            return Ok(());
        }
        Err(crate::policy::COMMANDS
            .iter()
            .find_map(|(n, p)| match p {
                Policy::PeopleOnly(r) if *n == name => Some(*r),
                _ => None,
            })
            .map_or_else(
                || format!("unknown tool {name}"),
                |r| format!("{name} is not offered to agents: {r}"),
            ))
    }

    /// Runs a command as a line given to `dgd run`; the app's answer.
    fn run(&mut self, name: &str, mut request: Map<String, Value>) -> String {
        if request.contains_key("cmd") {
            return error_answer("invalid request: \"cmd\" is the tool's name").to_string();
        }
        request.insert("cmd".to_owned(), Value::from(name));
        self.agent.run_line(&Value::Object(request).to_string())
    }

    /// The tool [`RUN_COMMAND`].
    fn run_command(&mut self, args: &Map<String, Value>) -> String {
        let Some(name) = args.get("command").and_then(Value::as_str) else {
            return error_answer("run_command needs a command, by its name").to_string();
        };
        if let Err(why) = self.check_command(name) {
            return error_answer(&why).to_string();
        }
        // Fields put beside "arguments" would be lost without a word.
        if let Some(extra) = args.keys().find(|k| *k != "command" && *k != "arguments") {
            return error_answer(&format!("put {extra} in arguments")).to_string();
        }
        match arguments(args.get("arguments")) {
            Some(request) => self.run(name, request),
            None => error_answer("arguments must be an object").to_string(),
        }
    }

    /// The tool [`MORE_COMMANDS`].
    fn more_commands(&self, args: &Map<String, Value>) -> Value {
        let names = match args.get("names") {
            None | Some(Value::Null) => return self.command_list(),
            Some(Value::Array(names)) => names,
            Some(_) => return error_answer("names must be a list of commands"),
        };
        let mut commands = Vec::new();
        for name in names {
            let name = name.as_str().unwrap_or_default();
            if let Err(why) = self.check_command(name) {
                return error_answer(&why);
            }
            commands.extend(self.commands.iter().filter(|c| c.name == name).map(|c| {
                json!({
                    "command": c.name,
                    "does": c.policy.word(),
                    "description": c.full_description(),
                    "arguments": c.input_schema,
                })
            }));
        }
        json!({ "kind": "commands", "commands": commands })
    }

    fn command_list(&self) -> Value {
        let commands: Vec<Value> = self
            .commands
            .iter()
            .filter(|c| !is_main(self.set, c.name))
            .map(|c| {
                json!({
                    "command": c.name,
                    "does": c.policy.word(),
                    "description": first_sentence(&c.description),
                })
            })
            .collect();
        json!({ "kind": "commands", "commands": commands })
    }
}
