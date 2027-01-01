//! Templates (part 6-6): a page design and its starting text in one JSON
//! file, written by a person or an AI model, checked here, then turned into
//! a new report.
//!
//! A template is data, never code. It holds the theme (`theme.json`: Master
//! Pages and text styles), the document (`document.json`), the pictures it
//! uses (files next to the template, by name) and its fields: `{{name}}`
//! places that are filled in when a report is made from it. Its tables,
//! key figures, pivot tables and charts are in [`data`].
//!
//! [`check`] finds every problem it can and explains each one in plain words
//! with where it is, so the writer (or the model) can fix them all in one go.

pub mod data;
mod fit;
pub mod library;
mod pivot;

use std::collections::{BTreeMap, BTreeSet};

use docugrid_ast::{
    Block, BlockContent, Document, Inline, ListItem, SCHEMA_VERSION, Setting, SettingValue,
    StyleKind, Styles,
};
use docugrid_media::{Asset, ImportOptions};
use docugrid_typeset::fonts::FAMILIES;
use docugrid_typeset::theme::{MasterPage, Orientation, Paper, RunningPart, Theme};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::session::block_references;
use crate::session::picture_ops::import_options;
pub(crate) use data::ReportData;
pub(crate) use fit::FileData;

use data::{TemplateChart, TemplateData, TemplateFigure, TemplatePivot, TemplateTable};

/// The `format` every template names.
pub const FORMAT: &str = "docugrid-template";
/// The template format version this build reads.
pub const VERSION: u32 = 1;
/// Largest template file, in bytes.
pub const MAX_TEMPLATE_BYTES: usize = 2 * 1024 * 1024;
/// Most fields in one template.
pub const MAX_FIELDS: usize = 64;
/// Most pictures in one template.
pub const MAX_IMAGES: usize = 16;
/// Largest picture file, in bytes.
pub const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;
/// Longest value for one field, in characters.
pub const MAX_VALUE_CHARS: usize = 500;
/// Longest value for a field of several lines, in characters.
pub const MAX_LINES_CHARS: usize = 2000;

/// A template file, as written.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TemplateFile {
    /// Always `"docugrid-template"`.
    pub format: String,
    /// Always `1`.
    pub version: u32,
    /// The template's name, shown when picking one, e.g. "Formal letter".
    pub name: String,
    /// One or two sentences on what it is for.
    #[serde(default)]
    pub description: String,
    /// Places filled in when a report is made: `{{name}}` in any text.
    #[serde(default)]
    pub fields: Vec<Field>,
    /// Pictures by key: the key is what image blocks name in `asset`, the
    /// value is a PNG, JPEG or SVG file in the template's folder, e.g.
    /// `{"logo": "logo.png"}`.
    #[serde(default)]
    pub images: BTreeMap<String, String>,
    /// Tables with sample figures, by name: what a table block names in
    /// `table`.
    #[serde(default)]
    pub tables: BTreeMap<String, TemplateTable>,
    /// Figures worked out from the tables, by name: what a live value
    /// (`data_pill`) names in `reference`.
    #[serde(default)]
    pub figures: BTreeMap<String, TemplateFigure>,
    /// Pivot tables, by the name of the table with their result.
    #[serde(default)]
    pub pivots: BTreeMap<String, TemplatePivot>,
    /// Charts, by key: what a chart block names in `chart`.
    #[serde(default)]
    pub charts: BTreeMap<String, TemplateChart>,
    /// Page designs and text styles (`theme.json`). Leave it out for
    /// DocuGrid's own; leave out `master_pages` to keep DocuGrid's four
    /// (`cover`, `front-matter`, `report-body`, `wide-landscape`).
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(with = "Option<Theme>"))]
    pub theme: Option<Value>,
    /// The starting report (`document.json`). Section and block `id`s and
    /// `schema_version` may be left out; they are filled in. `title` may be
    /// left out too: the template's `name` is used.
    #[cfg_attr(feature = "schema", schemars(with = "Document"))]
    pub document: Value,
}

/// One place to fill in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Field {
    /// Used as `{{name}}`: a lower-case letter, then lower-case letters,
    /// digits or `_`; at most 40.
    pub name: String,
    /// What to ask for, e.g. "Recipient's name".
    pub label: String,
    /// A sample value, e.g. "Ms Farhana Rahman".
    #[serde(default)]
    pub example: String,
    /// A report can't be made without it.
    #[serde(default)]
    pub required: bool,
    /// It may hold several lines, such as an address: each new line is a
    /// line break in the text, and a space where only one line fits (the
    /// title, headers and footers, table cells, charts).
    #[serde(default)]
    pub multiline: bool,
}

impl Field {
    /// Longest value, in characters.
    #[must_use]
    pub fn max_chars(&self) -> usize {
        if self.multiline {
            MAX_LINES_CHARS
        } else {
            MAX_VALUE_CHARS
        }
    }

    /// `value` as this field keeps it: with lines, each line end is `\n`,
    /// tabs are spaces, and empty lines at either end go.
    fn tidy(&self, value: &str) -> String {
        if !self.multiline {
            return value.to_owned();
        }
        let ends = ["\r", "\u{2028}", "\u{2029}"];
        let mut value = value.replace("\r\n", "\n").replace('\t', " ");
        for end in ends {
            value = value.replace(end, "\n");
        }
        value.trim_matches('\n').to_owned()
    }

    /// What to show where a report has no value for it: "[Label]".
    fn placeholder(&self) -> String {
        format!("[{}]", self.label)
    }
}

/// One problem, with where it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    /// Where, e.g. `document.sections[0].blocks[2]`.
    pub at: String,
    /// What is wrong and how to fix it, in plain words.
    pub message: String,
}

impl Problem {
    fn new(at: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            at: at.into(),
            message: message.into(),
        }
    }
}

/// What [`check`] found.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Report {
    /// Must be fixed: a report can't be made from the template.
    pub errors: Vec<Problem>,
    /// Worth a look; the template still works.
    pub warnings: Vec<Problem>,
}

impl Report {
    /// No errors.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.errors.is_empty()
    }

    /// The problems as plain text, one per line, errors first.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for p in &self.errors {
            out.push_str(&format!("error: {}: {}\n", p.at, p.message));
        }
        for p in &self.warnings {
            out.push_str(&format!("warning: {}: {}\n", p.at, p.message));
        }
        out
    }

    fn error(&mut self, at: impl Into<String>, message: impl Into<String>) {
        self.errors.push(Problem::new(at, message));
    }

    fn warn(&mut self, at: impl Into<String>, message: impl Into<String>) {
        self.warnings.push(Problem::new(at, message));
    }
}

/// The template with its fields' examples filled in, for a small picture of
/// it. A field with no example shows its label, as an empty one does.
#[must_use]
pub fn with_examples(mut built: Built) -> Built {
    let values = built.fields.iter().map(|f| {
        let example = match f.example.trim() {
            "" => f.placeholder(),
            e if f.multiline => f.tidy(e),
            e => one_line(e),
        };
        (f.name.clone(), example)
    });
    let values = values.collect();
    put_values(&mut built, &values);
    built
}

/// A checked template, ready to fill in.
#[derive(Debug, Clone)]
pub struct Built {
    /// The template's name.
    pub name: String,
    /// What it is for.
    pub description: String,
    /// Its fields.
    pub fields: Vec<Field>,
    /// The starting report.
    pub document: Document,
    /// Its theme.
    pub theme: Theme,
    /// Its pictures, imported.
    pub assets: Vec<Asset>,
    /// Its tables, key figures, pivot tables and charts.
    pub data: TemplateData,
}

impl Built {
    /// The workbook, charts and Data panel views of the report.
    ///
    /// # Errors
    /// The values filled in don't fit: a chart of a text, say.
    pub(crate) fn report_data(&self) -> Result<ReportData, String> {
        let mut report = Report::default();
        let made = self.data.build(&self.document.settings, &mut report);
        made.ok_or_else(|| report.to_text().trim_end().to_owned())
    }

    /// Adds them to what the open file has ([`Built::fit`]).
    ///
    /// # Errors
    /// As for [`Built::report_data`]; `made` is then half done.
    pub(crate) fn report_data_onto(&self, made: &mut ReportData) -> Result<(), String> {
        let mut report = Report::default();
        self.data
            .build_onto(made, &self.document.settings, &mut report)
            .then_some(())
            .ok_or_else(|| report.to_text().trim_end().to_owned())
    }
}

/// Turns serde's wording into plainer words.
fn plain(e: &serde_json::Error) -> String {
    let msg = e.to_string().replace('`', "\"");
    let msg = match msg.find(" at line ") {
        Some(i) if e.line() == 0 => msg[..i].to_owned(),
        _ => msg,
    };
    if let Some(rest) = msg.strip_prefix("unknown field ") {
        return format!("has a field DocuGrid doesn't know: {rest}");
    }
    if let Some(rest) = msg.strip_prefix("missing field ") {
        return format!("is missing the field {rest}");
    }
    if let Some(rest) = msg.strip_prefix("unknown variant ") {
        return format!("uses a value DocuGrid doesn't know: {rest}");
    }
    msg
}

fn is_name(s: &str) -> bool {
    let mut b = s.bytes();
    matches!(b.next(), Some(c) if c.is_ascii_lowercase())
        && s.len() <= 40
        && b.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}

/// A few words of a block, to say which one it is.
fn block_hint(block: &Value) -> String {
    let mut words = String::new();
    let content = block.get("content").unwrap_or(&Value::Null);
    if let Some(Value::Array(inlines)) = content.get("inlines") {
        for i in inlines {
            if let Some(Value::String(t)) = i.get("text") {
                words.push_str(t);
            }
        }
    }
    let kind = content
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("block");
    let words: String = words.chars().take(30).collect();
    if words.trim().is_empty() {
        format!(" ({kind})")
    } else {
        format!(" ({kind} \"{}\")", words.trim())
    }
}

/// Fills in left-out ids, `schema_version` and `title`.
fn complete_document(doc: &mut Value, name: &str) {
    let Some(obj) = doc.as_object_mut() else {
        return;
    };
    obj.entry("schema_version")
        .or_insert_with(|| Value::from(SCHEMA_VERSION));
    obj.entry("title").or_insert_with(|| Value::from(name));
    let mut taken = BTreeSet::new();
    if let Some(Value::Array(sections)) = obj.get("sections") {
        for s in sections {
            taken.extend(id_of(s));
            taken.extend(blocks_of(s).iter().filter_map(id_of));
        }
    }
    let mut next = 0usize;
    let mut fill_in = |v: &mut Value, prefix: &str| {
        let Some(o) = v.as_object_mut().filter(|o| !o.contains_key("id")) else {
            return;
        };
        loop {
            next += 1;
            let id = format!("{prefix}{next}");
            if taken.insert(id.clone()) {
                o.insert("id".into(), Value::from(id));
                return;
            }
        }
    };
    if let Some(Value::Array(sections)) = obj.get_mut("sections") {
        for s in sections {
            fill_in(s, "s");
            if let Some(Value::Array(blocks)) = s.get_mut("blocks") {
                blocks.iter_mut().for_each(|b| fill_in(b, "b"));
            }
        }
    }
    if let Some(Value::Array(texts)) = obj.get_mut("saved_texts") {
        for t in texts {
            if let Some(Value::Array(blocks)) = t.get_mut("blocks") {
                blocks.iter_mut().for_each(|b| fill_in(b, "b"));
            }
        }
    }
}

fn id_of(v: &Value) -> Option<String> {
    v.get("id").and_then(Value::as_str).map(str::to_owned)
}

/// The `blocks` of a section or a saved text.
fn blocks_of(v: &Value) -> &[Value] {
    v.get("blocks")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// Reads the blocks of the section or saved text at `at` one by one, so
/// each mistake names its block, then the rest of it as a `T`. Whether all
/// of it is right.
fn check_parts<T: serde::de::DeserializeOwned>(v: &Value, at: &str, report: &mut Report) -> bool {
    let mut ok = true;
    for (bi, b) in blocks_of(v).iter().enumerate() {
        if let Err(e) = serde_json::from_value::<Block>(b.clone()) {
            report.error(format!("{at}.blocks[{bi}]{}", block_hint(b)), plain(&e));
            ok = false;
        }
    }
    let mut bare = v.clone();
    if let Some(o) = bare.as_object_mut() {
        // A missing "blocks" is still told, by the document read whole.
        o.insert("blocks".into(), Value::Array(Vec::new()));
    }
    if let Err(e) = serde_json::from_value::<T>(bare) {
        report.error(at, plain(&e));
        ok = false;
    }
    ok
}

/// The theme, with DocuGrid's Master Pages where the template names none.
fn read_theme(theme: Option<&Value>, report: &mut Report) -> Option<Theme> {
    let Some(theme) = theme else {
        return Some(Theme::default());
    };
    let mut theme = theme.clone();
    let Some(obj) = theme.as_object_mut() else {
        report.error(
            "theme",
            "must be an object: { \"typography\": {...}, \"master_pages\": {...} }",
        );
        return None;
    };
    if !obj.contains_key("master_pages") {
        let defaults = serde_json::to_value(Theme::default().master_pages).ok()?;
        obj.insert("master_pages".into(), defaults);
    }
    // Each Master Page alone first, so a mistake names its page.
    let mut ok = true;
    if let Some(Value::Object(pages)) = obj.get("master_pages") {
        if pages.is_empty() {
            report.error("theme.master_pages", "needs at least one Master Page");
            ok = false;
        }
        for (key, page) in pages {
            if let Err(e) = serde_json::from_value::<MasterPage>(page.clone()) {
                report.error(format!("theme.master_pages.{key}"), plain(&e));
                ok = false;
            }
        }
    }
    if !ok {
        return None;
    }
    let bytes = serde_json::to_vec(&theme).ok()?;
    match Theme::from_json(&bytes) {
        Ok(t) => Some(t),
        Err(docugrid_typeset::theme::ThemeError::Invalid { at, reason }) => {
            report.error(format!("theme.{at}"), reason);
            None
        }
        Err(docugrid_typeset::theme::ThemeError::Json(e)) => {
            report.error("theme", e.replace('`', "\""));
            None
        }
    }
}

/// How the template's pictures come in, from the pages that its sections use and
/// the choice in its theme. What is wrong with the theme is told by [`read_theme`].
fn picture_options(theme: Option<&Value>, document: &Value) -> ImportOptions {
    /// The size of a Master Page, whose pictures are keys at this point.
    #[derive(Deserialize)]
    struct Sheet {
        #[serde(default)]
        paper: Paper,
        #[serde(default)]
        orientation: Orientation,
    }
    let field = |name| theme.and_then(|t| t.get(name));
    // Without pages of its own it has the usual ones.
    let usual = || serde_json::to_value(Theme::default().master_pages).ok();
    let pages = field("master_pages").cloned().or_else(usual);
    let sections = document.get("sections").and_then(Value::as_array);
    let sizes = sections.into_iter().flatten().filter_map(|section| {
        let p = pages.as_ref()?.get(section.get("master_page")?.as_str()?)?;
        let sheet = Sheet::deserialize(p).ok()?;
        Some(sheet.paper.turned_mm(sheet.orientation))
    });
    let keep_full = field("keep_full_pictures").and_then(Value::as_bool);
    import_options(sizes, keep_full.unwrap_or(false))
}

/// Swaps each image block's picture key for the imported picture's name.
fn swap_images(
    doc: &mut Value,
    keys: &BTreeMap<String, String>,
    used: &mut BTreeSet<String>,
    report: &mut Report,
) {
    let Some(Value::Array(sections)) = doc.get_mut("sections") else {
        return;
    };
    for (si, s) in sections.iter_mut().enumerate() {
        let Some(Value::Array(blocks)) = s.get_mut("blocks") else {
            continue;
        };
        for (bi, b) in blocks.iter_mut().enumerate() {
            let hint = block_hint(b);
            let Some(content) = b.get_mut("content") else {
                continue;
            };
            if content.get("type").and_then(Value::as_str) != Some("image") {
                continue;
            }
            let at = format!("document.sections[{si}].blocks[{bi}]{hint}");
            swap_image(content, at, keys, used, report);
        }
    }
}

/// As [`swap_images`], for the pictures of the master pages: every one that
/// `value` names, the theme or a part of it at `at`.
fn swap_theme_images(
    value: &mut Value,
    at: &str,
    keys: &BTreeMap<String, String>,
    used: &mut BTreeSet<String>,
    report: &mut Report,
) {
    // A part of a header or footer, or a picture behind the text.
    let part = value.get("type").and_then(Value::as_str) == Some("picture");
    if part || value.get("asset").is_some() {
        swap_image(value, at.to_owned(), keys, used, report);
        return;
    }
    match value {
        Value::Object(fields) => {
            for (name, field) in fields {
                swap_theme_images(field, &format!("{at}.{name}"), keys, used, report);
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter_mut().enumerate() {
                swap_theme_images(item, &format!("{at}[{i}]"), keys, used, report);
            }
        }
        _ => {}
    }
}

/// Swaps the picture key in `picture`'s `asset`.
fn swap_image(
    picture: &mut Value,
    at: String,
    keys: &BTreeMap<String, String>,
    used: &mut BTreeSet<String>,
    report: &mut Report,
) {
    let key = picture.get("asset").and_then(Value::as_str);
    match key.map(str::to_owned) {
        Some(key) => match keys.get(&key) {
            Some(name) => {
                used.insert(key);
                picture["asset"] = Value::from(name.clone());
            }
            None => report.error(
                at,
                format!(
                    "names the picture \"{key}\", which isn't in \"images\". Add it there, e.g. \"images\": {{\"{key}\": \"{key}.png\"}}, with the file next to the template"
                ),
            ),
        },
        None => report.error(
            at,
            "a picture needs \"asset\": the key of a picture in \"images\"",
        ),
    }
}

/// Finds `{{name}}` places in a text. `Err` for a `{{` with no `}}` or a
/// bad name.
fn places(text: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            return Err("has \"{{\" with no \"}}\" after it".into());
        };
        let name = after[..end].trim();
        if !is_name(name) {
            return Err(format!(
                "has \"{{{{{name}}}}}\": a field name is a lower-case letter, then lower-case letters, digits or _"
            ));
        }
        out.push(name.to_owned());
        rest = &after[end + 2..];
    }
    Ok(out)
}

/// The places of a document and theme that may hold `{{name}}`, each with
/// where it is.
#[derive(Default)]
struct Texts<'a> {
    /// Running text, where a value can have several lines.
    runs: Vec<(String, &'a mut Vec<Inline>)>,
    /// Texts of one line: titles, headers, footers and watermarks.
    lines: Vec<(String, &'a mut String)>,
}

impl<'a> Texts<'a> {
    /// Every text, the runs' and the others'.
    fn all(self) -> Vec<(String, &'a mut String)> {
        fn inlines<'a>(at: &str, list: &'a mut [Inline], out: &mut Vec<(String, &'a mut String)>) {
            for (i, inline) in list.iter_mut().enumerate() {
                match inline {
                    Inline::Text { text, .. } => out.push((format!("{at}.inlines[{i}]"), text)),
                    Inline::Footnote { inlines: inner, .. } => {
                        inlines(&format!("{at}.inlines[{i}]"), inner, out)
                    }
                    _ => {}
                }
            }
        }
        let mut out = self.lines;
        for (at, run) in self.runs {
            inlines(&at, run, &mut out);
        }
        out
    }
}

/// The texts among a document's settings.
fn setting_texts(settings: &mut [Setting]) -> impl Iterator<Item = (String, &mut String)> {
    let settings = settings.iter_mut().enumerate();
    settings.filter_map(|(i, s)| match &mut s.value {
        SettingValue::Text(text) => Some((format!("document.settings[{i}].value"), text)),
        _ => None,
    })
}

/// Finds the [`Texts`] of `doc` and `theme`.
fn texts_mut<'a>(doc: &'a mut Document, theme: &'a mut Theme) -> Texts<'a> {
    fn items<'a>(at: &str, list: &'a mut [ListItem], out: &mut Texts<'a>) {
        for (i, item) in list.iter_mut().enumerate() {
            let here = format!("{at}.items[{i}]");
            out.runs.push((here.clone(), &mut item.inlines));
            items(&here, &mut item.children, out);
        }
    }
    fn blocks<'a>(at: &str, list: &'a mut [Block], out: &mut Texts<'a>) {
        for (bi, b) in list.iter_mut().enumerate() {
            let at = format!("{at}.blocks[{bi}]");
            match &mut b.content {
                BlockContent::Paragraph { inlines: l, .. }
                | BlockContent::Heading { inlines: l, .. } => out.runs.push((at, l)),
                BlockContent::List { items: l, .. } => items(&at, l, out),
                BlockContent::Image { caption, .. }
                | BlockContent::Table { caption, .. }
                | BlockContent::Chart { caption, .. } => {
                    out.runs.push((format!("{at}.caption"), caption));
                }
                BlockContent::Contents { title: Some(t), .. } => {
                    out.lines.push((format!("{at}.title"), t));
                }
                _ => {}
            }
        }
    }
    let mut out = Texts::default();
    out.lines
        .push(("document.title".to_owned(), &mut doc.title));
    out.lines.extend(setting_texts(&mut doc.settings));
    for (si, s) in doc.sections.iter_mut().enumerate() {
        if let Some(t) = s.title.as_mut() {
            out.lines
                .push((format!("document.sections[{si}].title"), t));
        }
        blocks(&format!("document.sections[{si}]"), &mut s.blocks, &mut out);
    }
    for (ti, t) in doc.saved_texts.iter_mut().enumerate() {
        blocks(
            &format!("document.saved_texts[{ti}]"),
            &mut t.blocks,
            &mut out,
        );
    }
    for (key, page) in &mut theme.master_pages {
        let mut runs = vec![("header", &mut page.header), ("footer", &mut page.footer)];
        if let Some(p) = &mut page.first_page {
            runs.push(("first_page.header", &mut p.header));
            runs.push(("first_page.footer", &mut p.footer));
        }
        if let Some(p) = &mut page.even_pages {
            runs.push(("even_pages.header", &mut p.header));
            runs.push(("even_pages.footer", &mut p.footer));
        }
        for (part, run) in runs {
            for (slot, list) in [
                ("start", &mut run.start),
                ("center", &mut run.center),
                ("end", &mut run.end),
            ] {
                for (i, p) in list.iter_mut().enumerate() {
                    if let RunningPart::Text { text } = p {
                        let at = format!("theme.master_pages.{key}.{part}.{slot}[{i}]");
                        out.lines.push((at, text));
                    }
                }
            }
        }
        if let Some(w) = page.watermark.as_mut() {
            out.lines.push((
                format!("theme.master_pages.{key}.watermark.text"),
                &mut w.text,
            ));
        }
    }
    out
}

/// Checks the fonts a block's text uses.
fn check_fonts(at: String, b: &Block, report: &mut Report) {
    if let Some(font) = font_names(&b.content)
        .into_iter()
        .find(|f| !FAMILIES.contains(&f.as_str()))
    {
        report.warn(at, unbundled_font(&font));
    }
}

/// The styles that block `at` names must be in the theme: a paragraph's among
/// those for paragraphs, its words' among those for words.
fn check_styles(at: &str, block: &Block, styles: &Styles, report: &mut Report) {
    let own = block.format.style.as_ref();
    block.each_style(&mut |id| {
        let kind = if own.is_some_and(|own| std::ptr::eq(own, id)) {
            StyleKind::Paragraph
        } else {
            StyleKind::Character
        };
        if styles.get(id).is_none_or(|s| s.kind != kind) {
            let kind = match kind {
                StyleKind::Paragraph => "paragraph",
                StyleKind::Character => "character",
            };
            report.error(
                at,
                format!("uses the {kind} style \"{id}\", which isn't in the theme's \"styles\""),
            );
        }
    });
}

/// Checks the parsed document against the theme and the template's rules.
fn check_document(
    doc: &mut Document,
    theme: &mut Theme,
    data: &mut TemplateData,
    fields: &[Field],
    report: &mut Report,
) {
    if let Err(e) = doc.validate() {
        report.error("document", e.to_string());
    }
    for p in doc.heading_order_problems() {
        report.error("document", p);
    }
    let pages: Vec<&str> = theme.master_pages.keys().map(String::as_str).collect();
    for (si, s) in doc.sections.iter().enumerate() {
        if !theme.master_pages.contains_key(&s.master_page) {
            report.error(
                format!("document.sections[{si}].master_page"),
                format!(
                    "names the Master Page \"{}\", which the theme doesn't have. Use one of: {}",
                    s.master_page,
                    pages.join(", ")
                ),
            );
        }
        for (bi, b) in s.blocks.iter().enumerate() {
            let at = format!("document.sections[{si}].blocks[{bi}]");
            match &b.content {
                BlockContent::Table { table, .. } if !data.has_table(table) => report.error(
                    at.clone(),
                    format!("shows the table \"{table}\", which isn't in \"tables\" or \"pivots\""),
                ),
                BlockContent::Chart { chart, .. } if !data.charts.contains_key(chart) => report
                    .error(
                        at.clone(),
                        format!("shows the chart \"{chart}\", which isn't in \"charts\""),
                    ),
                BlockContent::Image { alt, .. } if alt.trim().is_empty() => report.error(
                    at.clone(),
                    "a picture needs \"alt\": a few words saying what it shows, for readers who can't see it",
                ),
                _ => {}
            }
            check_styles(&at, b, &theme.styles, report);
            check_fonts(at, b, report);
        }
    }
    for (ti, t) in doc.saved_texts.iter().enumerate() {
        for (bi, b) in t.blocks.iter().enumerate() {
            let at = format!("document.saved_texts[{ti}].blocks[{bi}]");
            check_styles(&at, b, &theme.styles, report);
            check_fonts(at, b, report);
        }
    }
    for (id, style) in &theme.styles {
        if let Some(font) = &style.text.font
            && !FAMILIES.contains(&font.as_str())
        {
            report.warn(format!("theme.styles.{id}.text.font"), unbundled_font(font));
        }
    }
    if let Some(font) = &theme.typography.font
        && !FAMILIES.contains(&font.as_str())
    {
        report.warn("theme.typography.font", unbundled_font(font));
    }
    // Fields: every {{name}} declared, every field used.
    let declared: BTreeSet<&str> = fields.iter().map(|f| f.name.as_str()).collect();
    let mut used = BTreeSet::new();
    let texts = texts_mut(doc, theme).all().into_iter();
    let texts = texts.chain(data.texts_mut());
    for (at, text) in texts {
        match places(text) {
            Ok(names) => {
                for n in names {
                    if !declared.contains(n.as_str()) {
                        report.error(
                            at.clone(),
                            format!("uses {{{{{n}}}}}, but \"fields\" has no field named \"{n}\". Add {{\"name\": \"{n}\", \"label\": \"...\"}} to \"fields\""),
                        );
                    }
                    used.insert(n);
                }
            }
            Err(msg) => report.error(at, msg),
        }
    }
    for (i, f) in fields.iter().enumerate() {
        if is_name(&f.name) && !used.contains(&f.name) {
            report.warn(
                format!("fields[{i}]"),
                format!(
                    "\"{}\" is never used: no text holds {{{{{}}}}}",
                    f.name, f.name
                ),
            );
        }
    }
}

fn unbundled_font(font: &str) -> String {
    format!(
        "\"{font}\" isn't one of the fonts DocuGrid ships ({}). It is used only on PCs that have it; elsewhere Noto Sans is used",
        FAMILIES.join(", ")
    )
}

/// Makes the data parts as a report would have them, with the fields'
/// examples filled in, and checks every live value and sparkline of the
/// document against them.
fn check_data(doc: &Document, data: &TemplateData, fields: &[Field], report: &mut Report) {
    data.check(report);
    let examples = fields
        .iter()
        .map(|f| (f.name.clone(), one_line(&f.example)))
        .collect();
    let mut settings = doc.settings.clone();
    for (_, text) in setting_texts(&mut settings) {
        *text = replace_places(text, &examples);
    }
    let mut filled = data.clone();
    filled.fill(&examples);
    let Some(mut made) = filled.build(&settings, report) else {
        return;
    };
    let mut used = Vec::new();
    let sections = doc.sections.iter().enumerate();
    let sections = sections.map(|(i, s)| (format!("document.sections[{i}]"), &s.blocks));
    let saved = doc.saved_texts.iter().enumerate();
    let saved = saved.map(|(i, t)| (format!("document.saved_texts[{i}]"), &t.blocks));
    for (at, blocks) in sections.chain(saved) {
        for (bi, b) in blocks.iter().enumerate() {
            let at = format!("{at}.blocks[{bi}]");
            match &b.content {
                BlockContent::Table { table: name, .. }
                | BlockContent::Chart { chart: name, .. } => used.push(name.clone()),
                _ => {}
            }
            let mut found = block_references(b);
            for r in crate::calcdoc::block_refs(b) {
                // Those in equations, which the first list leaves out.
                if !found.iter().any(|(_, x)| x.trim() == r) {
                    found.push(("Equation", r));
                }
            }
            for (kind, r) in found {
                let problem = if kind == "Sparkline" {
                    made.calc.series(&r).is_none().then(|| {
                        format!("the sparkline \"{r}\" isn't one row or column with at least two numbers. Name a table's column, e.g. \"Deposits[Balance]\"")
                    })
                } else {
                    made.calc.resolve_references(&[&r])[0].is_none().then(|| {
                        format!("the live value \"{r}\" doesn't give one value. Name one of \"figures\", or one cell such as \"Deposits!B5\"")
                    })
                };
                match problem {
                    Some(p) if data.has_open_cells() => report.warn(
                        at.clone(),
                        format!("{p}. It may once the fields in the tables are filled in; give those fields an \"example\" to be sure"),
                    ),
                    Some(p) => report.error(at.clone(), p),
                    None => {}
                }
                used.push(r);
            }
        }
    }
    data.warn_unused(&used, report);
}

fn font_names(content: &BlockContent) -> Vec<String> {
    fn walk(list: &[Inline], out: &mut Vec<String>) {
        for i in list {
            match i {
                Inline::Text { marks, .. } => out.extend(marks.font.clone()),
                Inline::Footnote { inlines, .. } => walk(inlines, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    match content {
        BlockContent::Paragraph { inlines, .. } | BlockContent::Heading { inlines, .. } => {
            walk(inlines, &mut out)
        }
        BlockContent::List { items, .. } => {
            for i in items {
                walk(&i.inlines, &mut out);
            }
        }
        _ => {}
    }
    out
}

/// Checks a template. `read_image` reads a picture file named in `images`
/// from the template's folder.
///
/// Returns every problem found and, when there are no errors, the template
/// ready to fill in.
pub fn check(
    json: &[u8],
    read_image: &mut dyn FnMut(&str) -> Result<Vec<u8>, String>,
) -> (Report, Option<Built>) {
    let mut report = Report::default();
    if json.len() > MAX_TEMPLATE_BYTES {
        report.error(
            "template",
            format!("is larger than {} MB", MAX_TEMPLATE_BYTES / (1024 * 1024)),
        );
        return (report, None);
    }
    let value: Value = match serde_json::from_slice(json) {
        Ok(v) => v,
        Err(e) => {
            report.error(
                format!("line {}, column {}", e.line(), e.column()),
                format!("this isn't valid JSON: {}", plain(&e)),
            );
            return (report, None);
        }
    };
    let file: TemplateFile = match serde_json::from_value(value) {
        Ok(f) => f,
        Err(e) => {
            report.error("template", plain(&e));
            return (report, None);
        }
    };
    if file.format != FORMAT {
        report.error("format", format!("must be \"{FORMAT}\""));
    }
    if file.version != VERSION {
        report.error(
            "version",
            format!("must be {VERSION}; this DocuGrid reads version {VERSION} templates"),
        );
    }
    if file.name.trim().is_empty() || file.name.chars().count() > 80 {
        report.error("name", "must be 1 to 80 characters, e.g. \"Formal letter\"");
    }
    if file.description.chars().count() > 300 {
        report.error("description", "must be at most 300 characters");
    }

    // Fields.
    if file.fields.len() > MAX_FIELDS {
        report.error("fields", format!("has more than {MAX_FIELDS} fields"));
    }
    let mut seen = BTreeSet::new();
    for (i, f) in file.fields.iter().enumerate() {
        let at = format!("fields[{i}]");
        if !is_name(&f.name) {
            report.error(
                at.clone(),
                format!("\"{}\" can't be a field name: use a lower-case letter, then lower-case letters, digits or _, at most 40, e.g. \"recipient_name\"", f.name),
            );
        } else if !seen.insert(f.name.clone()) {
            report.error(at.clone(), format!("\"{}\" is named twice", f.name));
        }
        if f.label.trim().is_empty() || f.label.chars().count() > 60 {
            report.error(
                at.clone(),
                "\"label\" must be 1 to 60 characters, e.g. \"Recipient's name\"",
            );
        }
        if f.example.chars().count() > f.max_chars() {
            report.error(
                at.clone(),
                format!("\"example\" must be at most {} characters", f.max_chars()),
            );
        }
        if !f.multiline && f.example.contains('\n') {
            report.warn(
                at,
                "\"example\" has several lines, but the field takes one. Add \"multiline\": true for more",
            );
        }
    }

    // Pictures.
    if file.images.len() > MAX_IMAGES {
        report.error("images", format!("has more than {MAX_IMAGES} pictures"));
    }
    let mut assets = Vec::new();
    let mut names = BTreeMap::new();
    let options = picture_options(file.theme.as_ref(), &file.document);
    for (key, path) in &file.images {
        let at = format!("images.{key}");
        if !is_name(key) {
            report.error(at.clone(), format!("\"{key}\" can't be a picture key: use a lower-case letter, then lower-case letters, digits or _, e.g. \"logo\""));
        }
        let lower = path.to_ascii_lowercase();
        let plain_name = !path.is_empty()
            && !path.starts_with('.')
            && !path.contains(['/', '\\', ':'])
            && path.chars().count() <= 100;
        if !plain_name {
            report.error(at, format!("\"{path}\" must be just a file name in the template's folder, e.g. \"logo.png\""));
            continue;
        }
        if ![".png", ".jpg", ".jpeg", ".svg"]
            .iter()
            .any(|e| lower.ends_with(e))
        {
            report.error(at, format!("\"{path}\" must be a PNG, JPEG or SVG file"));
            continue;
        }
        let bytes = match read_image(path) {
            Ok(b) => b,
            Err(e) => {
                report.error(
                    at,
                    format!(
                        "\"{path}\" can't be read: {e}. Put it in the same folder as the template"
                    ),
                );
                continue;
            }
        };
        if bytes.len() > MAX_IMAGE_BYTES {
            report.error(
                at,
                format!(
                    "\"{path}\" is larger than {} MB",
                    MAX_IMAGE_BYTES / (1024 * 1024)
                ),
            );
            continue;
        }
        match docugrid_media::import(&bytes, &options) {
            Ok(asset) => {
                names.insert(key.clone(), asset.name.clone());
                assets.push(asset);
            }
            Err(e) => report.error(
                at,
                format!("\"{path}\" isn't a picture DocuGrid can use: {e}"),
            ),
        }
    }

    let mut used_images = BTreeSet::new();
    let mut theme = file.theme.clone();
    if let Some(theme) = &mut theme {
        swap_theme_images(theme, "theme", &names, &mut used_images, &mut report);
    }
    let theme = read_theme(theme.as_ref(), &mut report);

    // The document: fill in left-out ids, swap picture keys, then read it
    // block by block so each mistake names its block.
    let mut doc = file.document.clone();
    if !doc.is_object() {
        report.error("document", "must be an object: { \"sections\": [...] }");
        return (report, None);
    }
    complete_document(&mut doc, &file.name);
    swap_images(&mut doc, &names, &mut used_images, &mut report);
    for key in file.images.keys() {
        if !used_images.contains(key) {
            report.warn(
                format!("images.{key}"),
                "no image block or master page uses this picture",
            );
        }
    }
    let mut parts_ok = true;
    match doc.get("sections") {
        Some(Value::Array(sections)) if !sections.is_empty() => {
            for (si, s) in sections.iter().enumerate() {
                let at = format!("document.sections[{si}]");
                parts_ok &= check_parts::<docugrid_ast::Section>(s, &at, &mut report);
            }
        }
        _ => {
            report.error("document.sections", "needs at least one section: \"sections\": [{\"master_page\": \"report-body\", \"blocks\": [...]}]");
            parts_ok = false;
        }
    }
    if let Some(Value::Array(texts)) = doc.get("saved_texts") {
        for (ti, t) in texts.iter().enumerate() {
            let at = format!("document.saved_texts[{ti}]");
            parts_ok &= check_parts::<docugrid_ast::SavedText>(t, &at, &mut report);
        }
    }
    let document = if parts_ok {
        match serde_json::from_value::<Document>(doc) {
            Ok(d) => Some(d),
            Err(e) => {
                report.error("document", plain(&e));
                None
            }
        }
    } else {
        None
    };

    let (Some(mut document), Some(mut theme)) = (document, theme) else {
        return (report, None);
    };
    let mut data = TemplateData {
        tables: file.tables,
        figures: file.figures,
        pivots: file.pivots,
        charts: file.charts,
        shared: BTreeSet::new(),
    };
    check_document(
        &mut document,
        &mut theme,
        &mut data,
        &file.fields,
        &mut report,
    );
    check_data(&document, &data, &file.fields, &mut report);
    if !report.ok() {
        return (report, None);
    }
    let built = Built {
        name: file.name,
        description: file.description,
        fields: file.fields,
        document,
        theme,
        assets,
        data,
    };
    (report, Some(built))
}

/// Fills in the fields. A field with no value gets its label in square
/// brackets, e.g. "[Recipient's name]", so it shows what to type. A field of
/// several lines has a line break in the text at each new line.
///
/// # Errors
/// Every required field with no value, every value that names no field,
/// and every value that is too long.
pub fn fill(built: &mut Built, values: &BTreeMap<String, String>) -> Result<(), Vec<Problem>> {
    let mut problems = Vec::new();
    for name in values.keys() {
        if !built.fields.iter().any(|f| f.name == *name) {
            let known: Vec<&str> = built.fields.iter().map(|f| f.name.as_str()).collect();
            problems.push(Problem::new(
                name.clone(),
                format!(
                    "the template has no field \"{name}\". Its fields are: {}",
                    known.join(", ")
                ),
            ));
        }
    }
    let mut text_for = BTreeMap::new();
    for f in &built.fields {
        let Some(value) = values.get(&f.name) else {
            if f.required {
                problems.push(Problem::new(
                    f.name.clone(),
                    format!("\"{}\" is needed", f.label),
                ));
            }
            text_for.insert(f.name.clone(), f.placeholder());
            continue;
        };
        let value = f.tidy(value);
        if value.chars().count() > f.max_chars() {
            problems.push(Problem::new(
                f.name.clone(),
                format!("is longer than {} characters", f.max_chars()),
            ));
        } else if value
            .chars()
            .any(|c| c.is_control() && !(f.multiline && c == '\n'))
        {
            let what = if f.multiline {
                "can't hold control characters"
            } else {
                "takes one line: it can't hold line breaks or other control characters"
            };
            problems.push(Problem::new(f.name.clone(), what));
        } else {
            text_for.insert(f.name.clone(), value);
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    put_values(built, &text_for);
    Ok(())
}

/// Puts each field's value in its places: with its lines in running text, on
/// one line everywhere else.
fn put_values(built: &mut Built, values: &BTreeMap<String, String>) {
    let flat = values
        .iter()
        .map(|(name, value)| (name.clone(), one_line(value)))
        .collect();
    let texts = texts_mut(&mut built.document, &mut built.theme);
    for (_, run) in texts.runs {
        fill_run(run, values);
    }
    for (_, text) in texts.lines {
        *text = replace_places(text, &flat);
    }
    built.data.fill(&flat);
}

/// Fills in the fields of a run of text. The text of a template has no line
/// ends of its own (it isn't valid with them), so each one is a value's.
fn fill_run(run: &mut Vec<Inline>, values: &BTreeMap<String, String>) {
    let mut out = Vec::with_capacity(run.len());
    for mut inline in run.drain(..) {
        match &mut inline {
            Inline::Text { text, marks } if text.contains("{{") => {
                for (i, line) in replace_places(text, values).split('\n').enumerate() {
                    if i > 0 {
                        out.push(Inline::line_break());
                    }
                    if !line.is_empty() {
                        out.push(Inline::Text {
                            text: line.to_owned(),
                            marks: marks.clone(),
                        });
                    }
                }
                continue;
            }
            Inline::Footnote { inlines, .. } => fill_run(inlines, values),
            _ => {}
        }
        out.push(inline);
    }
    *run = out;
}

/// A value where only one line fits: its lines, with a space between.
fn one_line(value: &str) -> String {
    if !value.contains(char::is_control) {
        return value.to_owned();
    }
    let lines = value.split(char::is_control).map(str::trim);
    let lines: Vec<&str> = lines.filter(|l| !l.is_empty()).collect();
    lines.join(" ")
}

/// `text` with each `{{name}}` replaced by its value.
fn replace_places(text: &str, values: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after.find("}}").unwrap_or(after.len());
        out.push_str(values.get(after[..end].trim()).map_or("", String::as_str));
        rest = after.get(end + 2..).unwrap_or("");
    }
    out.push_str(rest);
    out
}

/// The template format as a JSON Schema.
#[cfg(feature = "schema")]
#[must_use]
pub fn schema() -> Value {
    let mut schema = serde_json::to_value(schemars::schema_for!(TemplateFile)).unwrap_or_default();
    // In a template, a picture's `asset` is a key of `images`.
    if let Some(Value::Object(defs)) = schema.get_mut("$defs")
        && let Some(asset) = defs.get_mut("AssetRef")
    {
        *asset = serde_json::json!({
            "type": "string",
            "description": "In a template: the key of a picture in \"images\", e.g. \"logo\"."
        });
    }
    schema
}
