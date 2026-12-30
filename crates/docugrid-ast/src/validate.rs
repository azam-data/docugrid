//! Whole-document validation. Everything a hostile `document.json` could use
//! to exhaust memory, smuggle markup or break later stages is checked here.

use std::collections::HashSet;

use crate::model::is_color;
use crate::model::{
    Block, BlockContent, Comment, ContentsList, Document, DocumentDetails, IndexTerm, Inline,
    ListItem, Marks, SAMPLE_MARK_CHARS, SCHEMA_VERSION, SavedText, Section, SectionColumns, Source,
    Sparkline,
};
use crate::settings::validate_settings;
use crate::{AstError, BlockTrack, FrameLine, ParagraphBorder, ParagraphFormat, Track};

/// Most keywords of a report.
const MAX_KEYWORDS: usize = 50;

/// Most tables with sample figures.
const MAX_SAMPLE_MARKS: usize = 256;

/// Size and count limits for one document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub max_sections: usize,
    pub max_blocks: usize,
    pub max_inlines_per_block: usize,
    pub max_text_bytes: usize,
    pub max_total_text_bytes: usize,
    pub max_list_depth: usize,
    pub max_comments: usize,
    pub max_saved_texts: usize,
    pub max_sources: usize,
    pub max_short_text_bytes: usize,
    pub max_latex_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_sections: 10_000,
            max_blocks: 200_000,
            max_inlines_per_block: 100_000,
            max_text_bytes: 1024 * 1024,
            max_total_text_bytes: 256 * 1024 * 1024,
            max_list_depth: 8,
            max_comments: 100_000,
            max_saved_texts: 200,
            max_sources: 2_000,
            max_short_text_bytes: 4096,
            max_latex_bytes: 16 * 1024,
        }
    }
}

struct Ctx<'a> {
    limits: &'a Limits,
    total_text: usize,
}

fn invalid(at: impl Into<String>, reason: &'static str) -> AstError {
    AstError::Invalid {
        at: at.into(),
        reason,
    }
}

impl Block {
    /// Whether a document can hold it, but for what it refers to.
    #[must_use]
    pub fn is_fine(&self) -> bool {
        let mut ctx = Ctx {
            limits: &Limits::default(),
            total_text: 0,
        };
        check_block(&mut ctx, "block", self).is_ok()
    }
}

/// Body text: any Unicode except NUL and control characters other than tab
/// (line breaks are `Inline::LineBreak`).
fn check_text(ctx: &mut Ctx<'_>, at: &str, s: &str, max: usize) -> Result<(), AstError> {
    if s.len() > max {
        return Err(AstError::Limit("text too long"));
    }
    if s.chars().any(|c| c.is_control() && c != '\t') {
        return Err(invalid(at, "control characters are not allowed in text"));
    }
    ctx.total_text = ctx.total_text.saturating_add(s.len());
    if ctx.total_text > ctx.limits.max_total_text_bytes {
        return Err(AstError::Limit("total text too large"));
    }
    Ok(())
}

/// Short labels (title, master page, author, alt text, table/chart names).
fn check_short(ctx: &mut Ctx<'_>, at: &str, s: &str, allow_empty: bool) -> Result<(), AstError> {
    if !allow_empty && s.trim().is_empty() {
        return Err(invalid(at, "must not be empty"));
    }
    check_text(ctx, at, s, ctx.limits.max_short_text_bytes)
}

/// LaTeX source: newlines allowed, other control characters not.
fn check_latex(ctx: &mut Ctx<'_>, at: &str, s: &str) -> Result<(), AstError> {
    if s.len() > ctx.limits.max_latex_bytes {
        return Err(AstError::Limit("equation too long"));
    }
    if s.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
        return Err(invalid(
            at,
            "control characters are not allowed in equations",
        ));
    }
    ctx.total_text = ctx.total_text.saturating_add(s.len());
    Ok(())
}

/// Font names reach CSS (WebView2) and Typst: letters, digits, space, `-`,
/// `_`, `.` only. No quotes, semicolons, braces or `url(`.
pub(crate) fn is_font_name(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
}

/// Data pill references: `Table[Column]`, `Sheet!C2`, `Table[Column][3]`.
/// `#` is for `#REF!`, which a reference becomes when its cells are
/// deleted (gap fix 1, 2026-12-30); builds before it refuse such a file.
pub(crate) fn is_data_reference(s: &str) -> bool {
    (1..=256).contains(&s.len())
        && s.chars().all(|c| {
            c.is_alphanumeric()
                || matches!(c, '_' | '[' | ']' | '!' | ':' | '$' | '.' | ' ' | '-' | '#')
        })
}

/// Table and chart names (resolved later against `model.xlsx` / chart specs).
pub(crate) fn is_object_name(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' ' | '.'))
}

fn check_inlines(
    ctx: &mut Ctx<'_>,
    at: &str,
    inlines: &[Inline],
    in_footnote: bool,
    count: &mut usize,
) -> Result<(), AstError> {
    for (i, inline) in inlines.iter().enumerate() {
        *count += 1;
        if *count > ctx.limits.max_inlines_per_block {
            return Err(AstError::Limit("too many inline elements in one block"));
        }
        let at = format!("{at}[{i}]");
        check_track(ctx, &at, inline.track())?;
        match inline {
            Inline::Text { text, marks } => {
                if text.is_empty() {
                    return Err(invalid(at, "empty text run"));
                }
                check_text(ctx, &at, text, ctx.limits.max_text_bytes)?;
                check_marks(ctx, &at, marks)?;
                if let Some(change) = &marks.formatted {
                    let at = format!("{at}.marks.formatted");
                    check_change(ctx, &at, &change.author, &change.at)?;
                    let was = &change.was;
                    if was.formatted.is_some()
                        || was.index.is_some()
                        || !was.comments.is_empty()
                        || !was.track.is_none()
                    {
                        return Err(invalid(at, "how words looked before is only their look"));
                    }
                    check_marks(ctx, &format!("{at}.was"), was)?;
                }
            }
            Inline::DataPill { reference, .. } | Inline::Sparkline(Sparkline { reference, .. }) => {
                if !is_data_reference(reference) {
                    return Err(invalid(at, "data reference has disallowed characters"));
                }
            }
            Inline::Math { latex, .. } => check_latex(ctx, &at, latex)?,
            Inline::Citation(c) => {
                if let Some(p) = &c.pages {
                    check_short(ctx, &format!("{at}.pages"), p, false)?;
                    if p.chars().count() > 40 {
                        return Err(invalid(at, "the pages cited are 1 to 40 characters"));
                    }
                }
            }
            Inline::CrossRef { .. } | Inline::LineBreak { .. } => {}
            Inline::Footnote { inlines, .. } => {
                if in_footnote {
                    return Err(invalid(at, "footnotes cannot be nested"));
                }
                check_inlines(ctx, &format!("{at}.inlines"), inlines, true, count)?;
            }
        }
    }
    Ok(())
}

/// Checks a text's marks, but for its changes.
/// The font, size and letter spacing of words or of a style.
pub(crate) fn check_text_look(at: &str, marks: &Marks) -> Result<(), AstError> {
    if let Some(font) = &marks.font
        && !is_font_name(font)
    {
        return Err(invalid(
            format!("{at}.font"),
            "font name has disallowed characters",
        ));
    }
    if let Some(size) = marks.size_half_pt
        && !(2..=1638).contains(&size)
    {
        return Err(invalid(
            format!("{at}.size_half_pt"),
            "font size out of range",
        ));
    }
    if let Some(spacing) = marks.letter_spacing_tenths_pt
        && !(Marks::MIN_LETTER_SPACING_TENTHS_PT..=Marks::MAX_LETTER_SPACING_TENTHS_PT)
            .contains(&spacing)
    {
        return Err(invalid(
            format!("{at}.letter_spacing_tenths_pt"),
            "letter spacing must be -5 to 20 pt",
        ));
    }
    Ok(())
}

fn check_marks(ctx: &mut Ctx<'_>, at: &str, marks: &Marks) -> Result<(), AstError> {
    check_text_look(&format!("{at}.marks"), marks)?;
    if let Some(index) = &marks.index {
        check_index_term(ctx, &format!("{at}.marks.index"), index)?;
    }
    if marks.comments.len() > Marks::MAX_COMMENTS {
        return Err(AstError::Limit("too many comments on the same words"));
    }
    Ok(())
}

fn check_change(ctx: &mut Ctx<'_>, at: &str, author: &str, time: &str) -> Result<(), AstError> {
    check_short(ctx, &format!("{at}.author"), author, false)?;
    check_time(&format!("{at}.at"), time)
}

fn check_track(ctx: &mut Ctx<'_>, at: &str, track: &Track) -> Result<(), AstError> {
    for change in [&track.inserted, &track.deleted].into_iter().flatten() {
        check_change(ctx, &format!("{at}.track"), &change.author, &change.at)?;
    }
    Ok(())
}

/// Checks the changes tracked on a block itself.
fn check_block_track(ctx: &mut Ctx<'_>, at: &str, block: &Block) -> Result<(), AstError> {
    let BlockTrack {
        inserted,
        deleted,
        formatted,
    } = &block.track;
    let at = format!("{at}.track");
    for change in [inserted, deleted].into_iter().flatten() {
        if matches!(block.content, BlockContent::List { .. }) {
            return Err(invalid(at, "a list is put in and taken out by its items"));
        }
        check_change(ctx, &at, &change.author, &change.at)?;
    }
    if let Some(change) = formatted {
        check_change(ctx, &at, &change.author, &change.at)?;
        let was = change.was.block(&block.id);
        let same_kind = matches!(block.content, BlockContent::List { .. })
            == matches!(was.content, BlockContent::List { .. });
        if !block.content.is_text() || !same_kind {
            return Err(invalid(at, "only text can have looked different before"));
        }
        check_block(ctx, &format!("{at}.formatted.was"), &was)?;
    }
    Ok(())
}

fn check_index_term(ctx: &mut Ctx<'_>, at: &str, index: &IndexTerm) -> Result<(), AstError> {
    for (name, t) in [("term", Some(&index.term)), ("sub", index.sub.as_ref())] {
        let Some(t) = t else { continue };
        let at = format!("{at}.{name}");
        check_short(ctx, &at, t, false)?;
        if t.chars().count() > IndexTerm::MAX_CHARS {
            return Err(invalid(at, "an index term is 1 to 100 characters"));
        }
    }
    Ok(())
}

fn check_items(
    ctx: &mut Ctx<'_>,
    at: &str,
    items: &[ListItem],
    depth: usize,
    count: &mut usize,
) -> Result<(), AstError> {
    if depth > ctx.limits.max_list_depth {
        return Err(AstError::Limit("list nested too deeply"));
    }
    for (i, item) in items.iter().enumerate() {
        let at = format!("{at}[{i}]");
        check_track(ctx, &at, &item.track)?;
        check_inlines(ctx, &format!("{at}.inlines"), &item.inlines, false, count)?;
        check_items(
            ctx,
            &format!("{at}.children"),
            &item.children,
            depth + 1,
            count,
        )?;
    }
    Ok(())
}

fn check_block(ctx: &mut Ctx<'_>, at: &str, block: &Block) -> Result<(), AstError> {
    let mut count = 0usize;
    check_format(&format!("{at}.format"), block)?;
    crate::sidebar::check_sidebar(at, block)?;
    check_block_track(ctx, at, block)?;
    match &block.content {
        BlockContent::Paragraph { inlines, .. } => {
            check_inlines(ctx, &format!("{at}.inlines"), inlines, false, &mut count)?;
        }
        BlockContent::Heading { level, inlines, .. } => {
            if !(1..=BlockContent::MAX_HEADING_LEVEL).contains(level) {
                return Err(invalid(format!("{at}.level"), "heading level must be 1-6"));
            }
            check_inlines(ctx, &format!("{at}.inlines"), inlines, false, &mut count)?;
        }
        BlockContent::List {
            ordered,
            look,
            items,
        } => {
            if let Some(problem) = look.problem(*ordered) {
                return Err(invalid(format!("{at}.look"), problem));
            }
            if items.is_empty() {
                return Err(invalid(
                    format!("{at}.items"),
                    "a list needs at least one item",
                ));
            }
            check_items(ctx, &format!("{at}.items"), items, 1, &mut count)?;
        }
        BlockContent::Table { table, caption, .. } => {
            if !is_object_name(table) {
                return Err(invalid(
                    format!("{at}.table"),
                    "table name has disallowed characters",
                ));
            }
            check_inlines(ctx, &format!("{at}.caption"), caption, false, &mut count)?;
        }
        BlockContent::Chart { chart, caption, .. } => {
            if !is_object_name(chart) {
                return Err(invalid(
                    format!("{at}.chart"),
                    "chart name has disallowed characters",
                ));
            }
            check_inlines(ctx, &format!("{at}.caption"), caption, false, &mut count)?;
        }
        BlockContent::Equation { latex } => check_latex(ctx, &format!("{at}.latex"), latex)?,
        BlockContent::Image {
            alt,
            crop,
            rotate,
            border,
            caption,
            width,
            ..
        } => {
            check_short(ctx, &format!("{at}.alt"), alt, true)?;
            if width.is_some_and(|w| !(10..=100).contains(&w)) {
                return Err(invalid(
                    format!("{at}.width"),
                    "picture width is a percent of the text width, 10 to 100",
                ));
            }
            if let Some(c) = crop
                && (u32::from(c.left) + u32::from(c.right) >= 1000
                    || u32::from(c.top) + u32::from(c.bottom) >= 1000)
            {
                return Err(invalid(
                    format!("{at}.crop"),
                    "crop removes the whole image",
                ));
            }
            if *rotate >= 360 {
                return Err(invalid(
                    format!("{at}.rotate"),
                    "a picture is turned by 0 to 359 degrees",
                ));
            }
            if border
                .as_ref()
                .is_some_and(|l| !(1..=FrameLine::MAX_WIDTH).contains(&l.width))
            {
                return Err(invalid(
                    format!("{at}.border.width"),
                    "a picture's border is 0.1 to 5 mm thick",
                ));
            }
            check_inlines(ctx, &format!("{at}.caption"), caption, false, &mut count)?;
        }
        BlockContent::Contents {
            list,
            title,
            levels,
        } => {
            if let Some(title) = title {
                check_short(ctx, &format!("{at}.title"), title, true)?;
            }
            if levels.is_some_and(|n| {
                *list != ContentsList::Headings
                    || !(1..=BlockContent::MAX_HEADING_LEVEL).contains(&n)
            }) {
                return Err(invalid(
                    format!("{at}.levels"),
                    "levels is 1 to 6, for a list of headings only",
                ));
            }
        }
        BlockContent::PageBreak
        | BlockContent::ColumnBreak
        | BlockContent::Bibliography { .. }
        | BlockContent::Index => {}
    }
    Ok(())
}

/// Spacing and indents within their limits, on a block that takes them.
pub(crate) fn check_format(at: &str, block: &Block) -> Result<(), AstError> {
    let f = &block.format;
    if f.is_auto() {
        return Ok(());
    }
    if !ParagraphFormat::applies_to(&block.content) {
        return Err(invalid(
            at,
            "spacing and indents are for paragraphs, headings and lists",
        ));
    }
    if !matches!(block.content, BlockContent::Paragraph { .. }) {
        if !f.tabs.is_empty() {
            return Err(invalid(at, "tab stops are for paragraphs"));
        }
        if f.drop_cap_lines.is_some() {
            return Err(invalid(at, "a large first letter is for paragraphs"));
        }
    }
    check_format_values(at, f)
}

/// Spacing and indents within their limits, of a block or a style.
pub(crate) fn check_format_values(at: &str, f: &ParagraphFormat) -> Result<(), AstError> {
    if [f.space_before_pt, f.space_after_pt]
        .into_iter()
        .flatten()
        .any(|pt| pt > ParagraphFormat::MAX_SPACE_PT)
    {
        return Err(invalid(at, "space before and after must be 0 to 200 pt"));
    }
    if f.line_percent.is_some_and(|p| {
        !(ParagraphFormat::MIN_LINE_PERCENT..=ParagraphFormat::MAX_LINE_PERCENT).contains(&p)
    }) {
        return Err(invalid(at, "line spacing must be 70 to 400 percent"));
    }
    if f.indent_start_tenths_mm.max(f.indent_end_tenths_mm) > ParagraphFormat::MAX_INDENT_TENTHS_MM
    {
        return Err(invalid(at, "indents must be 0 to 100 mm"));
    }
    if f.first_line_tenths_mm.unsigned_abs() > ParagraphFormat::MAX_FIRST_LINE_TENTHS_MM {
        return Err(invalid(at, "the first line's indent must be -50 to 50 mm"));
    }
    if !f.tabs.is_empty() {
        if f.tabs.len() > ParagraphFormat::MAX_TABS {
            return Err(invalid(at, "a paragraph has at most 20 tab stops"));
        }
        if f.tabs
            .iter()
            .any(|t| t.at_tenths_mm == 0 || t.at_tenths_mm > ParagraphFormat::MAX_TAB_TENTHS_MM)
        {
            return Err(invalid(
                at,
                "tab stops must be 0.1 to 500 mm from the column's start",
            ));
        }
        if f.tabs
            .windows(2)
            .any(|w| w[0].at_tenths_mm >= w[1].at_tenths_mm)
        {
            return Err(invalid(
                at,
                "tab stops must be in order, each in its own place",
            ));
        }
    }
    if let Some(lines) = f.drop_cap_lines
        && !(ParagraphFormat::MIN_DROP_CAP_LINES..=ParagraphFormat::MAX_DROP_CAP_LINES)
            .contains(&lines)
    {
        return Err(invalid(at, "a large first letter is 2 to 6 lines tall"));
    }
    if let Some(b) = &f.border {
        if b.is_none() {
            return Err(invalid(at, "a border needs at least one edge"));
        }
        if !(ParagraphBorder::MIN_WIDTH_TENTHS_PT..=ParagraphBorder::MAX_WIDTH_TENTHS_PT)
            .contains(&b.width_tenths_pt)
        {
            return Err(invalid(at, "a border must be 0.2 to 6 pt thick"));
        }
        if b.padding_tenths_mm > ParagraphBorder::MAX_PADDING_TENTHS_MM {
            return Err(invalid(at, "a border must be 0 to 10 mm from the text"));
        }
        if b.color.as_deref().is_some_and(|c| !is_color(c)) {
            return Err(invalid(at, "a border's colour must be #RRGGBB"));
        }
    }
    if f.shading.as_deref().is_some_and(|c| !is_color(c)) {
        return Err(invalid(at, "shading must be a colour, #RRGGBB"));
    }
    Ok(())
}

fn check_section_fields(ctx: &mut Ctx<'_>, at: &str, s: &Section) -> Result<(), AstError> {
    if !is_object_name(&s.master_page) {
        return Err(invalid(
            format!("{at}.master_page"),
            "master page name has disallowed characters",
        ));
    }
    if let Some(t) = &s.title {
        check_short(ctx, &format!("{at}.title"), t, false)?;
    }
    if let Some(c) = &s.columns {
        check_columns(&format!("{at}.columns"), c)?;
    }
    Ok(())
}

/// 2 to 4 columns, 4 to 20 mm apart.
pub(crate) fn check_columns(at: &str, c: &SectionColumns) -> Result<(), AstError> {
    if !(SectionColumns::MIN_COUNT..=SectionColumns::MAX_COUNT).contains(&c.count) {
        return Err(invalid(format!("{at}.count"), "columns must be 2 to 4"));
    }
    if !(SectionColumns::MIN_GAP_MM..=SectionColumns::MAX_GAP_MM).contains(&c.gap_mm) {
        return Err(invalid(
            format!("{at}.gap_mm"),
            "the gap between columns must be 4 to 20 mm",
        ));
    }
    Ok(())
}

fn check_saved_text(ctx: &mut Ctx<'_>, at: &str, t: &SavedText) -> Result<(), AstError> {
    let name = format!("{at}.name");
    check_short(ctx, &name, &t.name, false)?;
    if t.name.trim() != t.name || t.name.chars().count() > SavedText::MAX_NAME_CHARS {
        return Err(invalid(
            name,
            "a saved text's name is 1 to 80 characters, with no space at either end",
        ));
    }
    if !(1..=SavedText::MAX_BLOCKS).contains(&t.blocks.len()) {
        return Err(invalid(
            format!("{at}.blocks"),
            "a saved text holds 1 to 200 blocks",
        ));
    }
    let mut ids = HashSet::new();
    for (bi, b) in t.blocks.iter().enumerate() {
        let at = format!("{at}.blocks[{bi}]");
        if !SavedText::can_hold(&b.content) {
            return Err(invalid(
                at,
                "a saved text holds paragraphs, headings, lists and equations only",
            ));
        }
        if !ids.insert(b.id.as_str()) {
            return Err(AstError::DuplicateId(b.id.to_string()));
        }
        check_block(ctx, &at, b)?;
    }
    Ok(())
}

fn check_source(ctx: &mut Ctx<'_>, at: &str, s: &Source) -> Result<(), AstError> {
    check_short(ctx, &format!("{at}.title"), &s.title, false)?;
    if s.authors.len() > Source::MAX_AUTHORS {
        return Err(invalid(
            format!("{at}.authors"),
            "a source has at most 100 authors",
        ));
    }
    for (i, a) in s.authors.iter().enumerate() {
        check_short(ctx, &format!("{at}.authors[{i}]"), a, false)?;
    }
    for (name, v) in [("container", &s.container), ("publisher", &s.publisher)] {
        if let Some(v) = v {
            check_short(ctx, &format!("{at}.{name}"), v, false)?;
        }
    }
    if let Some(url) = &s.url
        && !url.as_str().starts_with("https://")
    {
        return Err(invalid(
            format!("{at}.url"),
            "a source's address must start https://",
        ));
    }
    Ok(())
}

fn check_comment(ctx: &mut Ctx<'_>, at: &str, c: &Comment) -> Result<(), AstError> {
    check_said(ctx, at, &c.author, &c.text, &c.created)?;
    if c.replies.len() > Comment::MAX_REPLIES {
        return Err(AstError::Limit("too many replies to one comment"));
    }
    for (i, r) in c.replies.iter().enumerate() {
        let at = format!("{at}.replies[{i}]");
        check_said(ctx, &at, &r.author, &r.text, &r.created)?;
    }
    Ok(())
}

/// Longest comment or reply.
const MAX_COMMENT_BYTES: usize = 64 * 1024;

/// Checks who said what, and when, of a comment or a reply.
fn check_said(
    ctx: &mut Ctx<'_>,
    at: &str,
    author: &str,
    text: &str,
    created: &str,
) -> Result<(), AstError> {
    check_short(ctx, &format!("{at}.author"), author, false)?;
    if text.len() > MAX_COMMENT_BYTES {
        return Err(AstError::Limit("text too long"));
    }
    // It can have several lines.
    for line in text.split('\n') {
        check_text(ctx, &format!("{at}.text"), line, MAX_COMMENT_BYTES)?;
    }
    check_time(&format!("{at}.created"), created)
}

fn check_time(at: &str, time: &str) -> Result<(), AstError> {
    if time.len() > 64 || !time.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(invalid(at, "timestamp is not plain ASCII"));
    }
    Ok(())
}

impl Document {
    /// Validates the whole document with default [`Limits`].
    ///
    /// # Errors
    /// The first problem found.
    pub fn validate(&self) -> Result<(), AstError> {
        self.validate_with(&Limits::default())
    }

    /// Validates with explicit limits.
    ///
    /// # Errors
    /// The first problem found.
    pub fn validate_with(&self, limits: &Limits) -> Result<(), AstError> {
        let mut ctx = Ctx {
            limits,
            total_text: 0,
        };
        if self.schema_version != SCHEMA_VERSION {
            return Err(invalid("schema_version", "unsupported schema version"));
        }
        check_short(&mut ctx, "title", &self.title, true)?;
        check_details(&mut ctx, &self.details)?;
        validate_settings(&self.settings)?;
        self.look.validate()?;
        if self.sections.is_empty() {
            return Err(AstError::LastSection);
        }
        if self.sections.len() > limits.max_sections {
            return Err(AstError::Limit("too many sections"));
        }
        if self.block_count() > limits.max_blocks {
            return Err(AstError::Limit("too many blocks"));
        }
        if self.comments.len() > limits.max_comments {
            return Err(AstError::Limit("too many comments"));
        }
        let mut section_ids = HashSet::new();
        let mut block_ids = HashSet::new();
        let mut frame_ids = HashSet::new();
        for (si, s) in self.sections.iter().enumerate() {
            let at = format!("sections[{si}]");
            if !section_ids.insert(s.id.as_str()) {
                return Err(AstError::DuplicateId(s.id.to_string()));
            }
            check_section_fields(&mut ctx, &at, s)?;
            for (bi, b) in s.blocks.iter().enumerate() {
                if !block_ids.insert(b.id.as_str()) {
                    return Err(AstError::DuplicateId(b.id.to_string()));
                }
                check_block(&mut ctx, &format!("{at}.blocks[{bi}]"), b)?;
            }
            if let Some(canvas) = &s.canvas {
                crate::canvas::check_canvas(&at, s, canvas, &mut frame_ids)?;
            }
        }
        let mut comment_ids = HashSet::new();
        for (ci, c) in self.comments.iter().enumerate() {
            if !comment_ids.insert(c.id.as_str()) {
                return Err(AstError::DuplicateId(c.id.to_string()));
            }
            if !block_ids.contains(c.block.as_str()) {
                return Err(AstError::UnknownBlock(c.block.to_string()));
            }
            check_comment(&mut ctx, &format!("comments[{ci}]"), c)?;
        }
        if self.saved_texts.len() > limits.max_saved_texts {
            return Err(AstError::Limit("too many saved texts"));
        }
        for (ti, t) in self.saved_texts.iter().enumerate() {
            let at = format!("saved_texts[{ti}]");
            if self.saved_texts[..ti].iter().any(|o| o.is_called(&t.name)) {
                return Err(invalid(
                    format!("{at}.name"),
                    "two saved texts have this name",
                ));
            }
            check_saved_text(&mut ctx, &at, t)?;
        }
        if self.sources.len() > limits.max_sources {
            return Err(AstError::Limit("too many sources"));
        }
        let is_mark =
            |m: &String| m.len() == SAMPLE_MARK_CHARS && m.bytes().all(|b| b.is_ascii_hexdigit());
        if self.sample_data.len() > MAX_SAMPLE_MARKS || !self.sample_data.iter().all(is_mark) {
            return Err(invalid("sample_data", "bad marks of sample figures"));
        }
        let mut source_ids = HashSet::new();
        for (i, s) in self.sources.iter().enumerate() {
            if !source_ids.insert(s.id.as_str()) {
                return Err(AstError::DuplicateId(s.id.to_string()));
            }
            check_source(&mut ctx, &format!("sources[{i}]"), s)?;
        }
        Ok(())
    }
}

/// Validates a source on its own.
pub(crate) fn validate_source(source: &Source, at: &str) -> Result<(), AstError> {
    let limits = Limits::default();
    let mut ctx = Ctx {
        limits: &limits,
        total_text: 0,
    };
    check_source(&mut ctx, at, source)
}

/// Validates one block on its own (used by commands before inserting).
pub(crate) fn validate_block(block: &Block, at: &str) -> Result<(), AstError> {
    let limits = Limits::default();
    let mut ctx = Ctx {
        limits: &limits,
        total_text: 0,
    };
    check_block(&mut ctx, at, block)
}

/// Validates a section's own fields and blocks (not cross-document IDs).
pub(crate) fn validate_section(section: &Section, at: &str) -> Result<(), AstError> {
    let limits = Limits::default();
    let mut ctx = Ctx {
        limits: &limits,
        total_text: 0,
    };
    check_section_fields(&mut ctx, at, section)?;
    let mut ids = HashSet::new();
    for (bi, b) in section.blocks.iter().enumerate() {
        if !ids.insert(b.id.as_str()) {
            return Err(AstError::DuplicateId(b.id.to_string()));
        }
        check_block(&mut ctx, &format!("{at}.blocks[{bi}]"), b)?;
    }
    if let Some(canvas) = &section.canvas {
        crate::canvas::check_canvas(at, section, canvas, &mut HashSet::new())?;
    }
    Ok(())
}

/// Validates a comment's own fields.
pub(crate) fn validate_comment(comment: &Comment, at: &str) -> Result<(), AstError> {
    let limits = Limits::default();
    let mut ctx = Ctx {
        limits: &limits,
        total_text: 0,
    };
    check_comment(&mut ctx, at, comment)
}

/// Validates a saved text on its own.
pub(crate) fn validate_saved_text(text: &SavedText, at: &str) -> Result<(), AstError> {
    let limits = Limits::default();
    let mut ctx = Ctx {
        limits: &limits,
        total_text: 0,
    };
    check_saved_text(&mut ctx, at, text)
}

/// Validates the author, subject and keywords.
pub(crate) fn validate_details(details: &DocumentDetails) -> Result<(), AstError> {
    let limits = Limits::default();
    let mut ctx = Ctx {
        limits: &limits,
        total_text: 0,
    };
    check_details(&mut ctx, details)
}

fn check_details(ctx: &mut Ctx<'_>, details: &DocumentDetails) -> Result<(), AstError> {
    check_short(ctx, "details.author", &details.author, true)?;
    check_short(ctx, "details.subject", &details.subject, true)?;
    if details.keywords.len() > MAX_KEYWORDS {
        return Err(AstError::Limit("too many keywords"));
    }
    for word in &details.keywords {
        check_short(ctx, "details.keywords", word, false)?;
        // The Word copy has them in one line, with commas between.
        if word.contains(',') {
            return Err(invalid("details.keywords", "must not contain commas"));
        }
    }
    Ok(())
}

/// Validates the title.
pub(crate) fn validate_title(title: &str) -> Result<(), AstError> {
    let limits = Limits::default();
    let mut ctx = Ctx {
        limits: &limits,
        total_text: 0,
    };
    check_short(&mut ctx, "title", title, true)
}
