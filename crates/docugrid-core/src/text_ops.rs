//! Headings, lists and formatting by name (rule 1): the commands that the
//! Home tab, `dgd` and agents share. What a block becomes is worked out by
//! `docugrid_ast` (`restyle.rs`), one block at a time; this finds the blocks
//! and words that a command names, and refuses with the valid choices.
//!
//! Each command is one undo step. One that finds all as it should be already
//! changes nothing and makes no step.

use std::collections::BTreeSet;

use docugrid_ast::{
    Align, Block, BlockContent, BlockId, CantMove, Canvas, Color, Command, Direction, Document,
    FindOptions, Finder, FrameContent, Inline, Lang, Link, ListChange, ListLook, Marker,
    MarksChange, OwnStyle, Script, Section, SpacingChange, StyleId, StyleKind, Styles, TextKind,
    TextMatch, TextSlot, Track,
};

use super::calc_ops::no_such;
use super::outline_ops::{item, part};
use super::{Result, Session};
use crate::host::Host;
use crate::ipc::{FindPlace, Response};

/// What takes a part of the look away, where a command has a text for it.
const NONE: &str = "none";

/// Which words `format_text` is for.
pub(super) struct Words {
    pub blocks: Vec<String>,
    pub words: Option<String>,
    pub every: bool,
    pub places: Vec<FindPlace>,
}

/// How words are to look, as the command has it.
pub(super) struct WordLook {
    /// All that has no name to check.
    pub plain: MarksChange,
    pub color: Option<String>,
    pub highlight: Option<String>,
    pub font: Option<String>,
    pub script: Option<String>,
    pub style: Option<String>,
    pub link: Option<String>,
}

/// How paragraphs are to stand, as the command has it.
pub(super) struct ParagraphLook {
    pub style: Option<String>,
    pub align: Option<Align>,
    pub direction: Option<Direction>,
    pub language: Option<String>,
    pub spacing: SpacingChange,
}

/// `value`, or `None` for `none`.
fn or_none<T>(value: &str, read: impl FnOnce(&str) -> Result<T>) -> Result<Option<T>> {
    let value = value.trim();
    if value.eq_ignore_ascii_case(NONE) {
        return Ok(None);
    }
    read(value).map(Some)
}

fn color(value: &str) -> Result<Color> {
    Color::new(value).map_err(|_| format!("{value} is no colour here. Write #RRGGBB, or none."))
}

/// The style of `kind` called `name`, or with that id.
fn named_style<'a>(
    styles: &'a Styles,
    kind: StyleKind,
    name: &str,
) -> Result<(&'a StyleId, &'a OwnStyle)> {
    let lower = name.to_lowercase();
    let mut all = styles.iter().filter(|(_, s)| s.kind == kind);
    all.clone()
        .find(|(id, _)| id.as_str() == name)
        .or_else(|| all.find(|(_, s)| s.name.to_lowercase() == lower))
        .ok_or_else(|| {
            let of_kind = styles.values().filter(|s| s.kind == kind);
            let names: Vec<String> = of_kind.map(|s| s.name.clone()).collect();
            let what = match kind {
                StyleKind::Paragraph => "paragraph style",
                StyleKind::Character => "style for words",
            };
            no_such(what, name, "Styles here", &names)
        })
}

/// What Undo calls it (the same as `steplabel.js`).
fn words_label(c: &MarksChange) -> &'static str {
    let parts = [
        (c.style.is_some(), "Style"),
        (c.bold.is_some(), "Bold"),
        (c.italic.is_some(), "Italic"),
        (c.underline.is_some(), "Underline"),
        (c.strike.is_some(), "Strikethrough"),
        (c.small_caps.is_some(), "Small caps"),
        (c.color.is_some(), "Text colour"),
        (c.highlight.is_some(), "Highlight"),
        (c.font.is_some(), "Font"),
        (c.size_half_pt.is_some(), "Font size"),
        (c.script.is_some(), "Formatting"),
        (c.letter_spacing_tenths_pt.is_some(), "Letter spacing"),
        (c.link.is_some(), "Link"),
        (c.clear, "Formatting"),
    ];
    let mut set = parts.iter().filter(|(on, _)| *on);
    match (set.next(), set.next()) {
        (Some((_, label)), None) => label,
        _ => "Formatting",
    }
}

/// A line of new text, with what stands in braces as live values.
pub(super) fn line(text: &str) -> Result<Vec<Inline>> {
    if text.chars().any(|c| c.is_control() && c != '\t') {
        return Err("The text has signs that can't be shown.".into());
    }
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        plain.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix('{') {
            plain.push('{');
            rest = after;
            continue;
        }
        let Some(end) = rest.find('}').filter(|end| !rest[..*end].trim().is_empty()) else {
            return Err(
                "A { starts a live value, such as {Sheet1!B2}. Write {{ for the sign itself."
                    .into(),
            );
        };
        if !plain.is_empty() {
            out.push(Inline::text(std::mem::take(&mut plain)));
        }
        out.push(Inline::DataPill {
            reference: rest[..end].trim().to_owned(),
            track: Track::NONE,
        });
        rest = &rest[end + 1..];
    }
    plain.push_str(rest);
    if !plain.is_empty() {
        out.push(Inline::text(plain));
    }
    Ok(out)
}

/// An empty paragraph with a new ID, to be made what is wanted.
pub(super) fn new_block(inlines: Vec<Inline>) -> Result<Block> {
    let id = BlockId::generate().map_err(|e| e.to_string())?;
    serde_json::from_value(serde_json::json!({
        "id": id,
        "content": { "type": "paragraph", "inlines": inlines },
    }))
    .map_err(|e| e.to_string())
}

pub(super) fn unknown_block(doc: &Document, id: &str) -> String {
    let blocks = doc.sections.iter().flat_map(|s| &s.blocks);
    let known: Vec<String> = blocks
        .filter(|b| !b.is_gone())
        .map(|b| {
            let shown = item(b);
            format!("{} ({}: {})", shown.id, shown.kind, shown.text)
        })
        .collect();
    no_such("block", id, "Blocks here", &known)
}

fn locate(doc: &Document, id: &str) -> Result<(usize, usize)> {
    BlockId::new(id.trim())
        .ok()
        .and_then(|id| doc.locate(&id))
        .ok_or_else(|| unknown_block(doc, id))
}

/// The blocks `ids` in the order of the document, each once.
fn find_blocks<'a>(doc: &'a Document, ids: &[String]) -> Result<Vec<&'a Block>> {
    if ids.is_empty() {
        return Err("Name the blocks by their IDs. outline with part lists them.".into());
    }
    let places: BTreeSet<_> = ids
        .iter()
        .map(|id| locate(doc, id))
        .collect::<Result<_>>()?;
    let found = places.into_iter().map(|(s, b)| &doc.sections[s].blocks[b]);
    Ok(found.collect())
}

fn not_text(block: &Block) -> String {
    format!(
        "{} is a {}. This is for paragraphs, headings and lists.",
        block.id,
        item(block).kind
    )
}

/// The words of an item in one line, as they are compared with those asked
/// for.
fn item_text(inlines: &[Inline]) -> String {
    let kept = inlines.iter().filter(|i| !i.is_deleted());
    kept.filter_map(|i| match i {
        Inline::Text { text, .. } => Some(text.as_str()),
        _ => None,
    })
    .collect()
}

/// `canvas` with the blocks `new` after `after`, in the frame that shows it.
pub(super) fn put_in_frame(canvas: &Canvas, after: &str, new: &[BlockId]) -> Canvas {
    let mut canvas = canvas.clone();
    let frames = canvas.pages.iter_mut().flat_map(|p| &mut p.frames);
    for frame in frames {
        if let FrameContent::Blocks { blocks: shown } = &mut frame.content
            && let Some(i) = shown.iter().position(|b| b.as_str() == after)
        {
            shown.splice(i + 1..i + 1, new.iter().cloned());
        }
    }
    canvas
}

/// Where new blocks go that a command puts `after` a block, at the end of
/// what is `under` a heading or section, or at the document's end: the
/// section, and the place in it.
pub(super) fn place_for(
    doc: &Document,
    after: Option<&str>,
    under: Option<&str>,
) -> Result<(usize, usize)> {
    let end = |section: usize| (section, doc.sections[section].blocks.len());
    let (section, index) = match (after, under) {
        (Some(_), Some(_)) => {
            return Err("Give after or under, not both: it goes to one place.".into());
        }
        (Some(id), None) => {
            let (s, b) = locate(doc, id)?;
            (s, b + 1)
        }
        (None, None) => end(doc.sections.len() - 1),
        (None, Some(id)) => {
            let id = id.trim();
            let whole = doc.sections.iter().position(|s| s.id.as_str() == id);
            match (whole, part(doc, id)?.last()) {
                (None, Some(last)) => {
                    let (s, b) = locate(doc, last.id.as_str())?;
                    (s, b + 1)
                }
                (whole, _) => end(whole.unwrap_or(0)),
            }
        }
    };
    if doc.sections[section].canvas.is_some()
        && (index == 0 || (after.is_none() && under.is_none()))
    {
        return Err(
            "That place is on a free-layout page. Give after: the ID of a block in the frame to \
             put it in; frames lists them."
                .into(),
        );
    }
    Ok((section, index))
}

/// The commands that put `blocks` in `section` at `index`, after the block
/// `after`.
pub(super) fn insert(
    section: &Section,
    index: usize,
    after: Option<&str>,
    blocks: &[Block],
) -> Vec<Command> {
    let mut out: Vec<Command> = blocks
        .iter()
        .zip(index..)
        .map(|(block, index)| Command::InsertBlock {
            section: section.id.clone(),
            index,
            block: block.clone(),
        })
        .collect();
    if let (Some(canvas), Some(after)) = (&section.canvas, after) {
        let new: Vec<BlockId> = blocks.iter().map(|b| b.id.clone()).collect();
        out.push(Command::SetCanvas {
            section: section.id.clone(),
            canvas: Some(put_in_frame(canvas, after, &new)),
        });
    }
    out
}

/// Joins to the list `first` those right after it in `rest` that are to be
/// one list with it, and answers the commands that take them away: their
/// comments go to the list.
fn join_lists(
    doc: &Document,
    section: &Section,
    first: &mut Block,
    rest: &[Block],
) -> Vec<Command> {
    let gone: BTreeSet<&BlockId> = rest.iter().map(|b| &b.id).collect();
    if let BlockContent::List { items, .. } = &mut first.content {
        for block in rest {
            if let BlockContent::List { items: more, .. } = &block.content {
                items.extend(more.iter().cloned());
            }
        }
    }
    if let Some(last) = rest.last() {
        first.format.space_after_pt = last.format.space_after_pt;
    }
    let mut out = vec![Command::ReplaceBlock {
        block: first.clone(),
    }];
    for comment in doc.comments.iter().filter(|c| gone.contains(&c.block)) {
        let mut comment = comment.clone();
        comment.block = first.id.clone();
        out.push(Command::ReplaceComment { comment });
    }
    out.extend(gone.iter().map(|id| Command::RemoveBlock {
        block: (*id).clone(),
    }));
    if let (Some(canvas), false) = (&section.canvas, gone.is_empty()) {
        let mut canvas = canvas.clone();
        for frame in canvas.pages.iter_mut().flat_map(|p| &mut p.frames) {
            if let FrameContent::Blocks { blocks } = &mut frame.content {
                blocks.retain(|b| !gone.contains(b));
            }
        }
        out.push(Command::SetCanvas {
            section: section.id.clone(),
            canvas: Some(canvas),
        });
    }
    out
}

impl<H: Host> Session<H> {
    /// Runs `commands`, if any, as one step, and answers the blocks `ids`.
    pub(super) fn text_step(
        &mut self,
        label: &str,
        commands: Vec<Command>,
        ids: &[BlockId],
    ) -> Result<Response> {
        if !commands.is_empty() {
            self.edit_step(label, commands)?;
        }
        let doc = self.doc.document();
        let blocks = ids.iter().filter_map(|id| doc.block(id).cloned()).collect();
        Ok(Response::TextChanged {
            blocks,
            state: self.state(),
        })
    }

    /// Changes each of `blocks` by `change`, as one step.
    fn change_blocks(
        &mut self,
        label: &str,
        blocks: &[String],
        mut change: impl FnMut(&mut Block) -> Result<()>,
    ) -> Result<Response> {
        let found = find_blocks(self.doc.document(), blocks)?;
        let ids: Vec<BlockId> = found.iter().map(|b| b.id.clone()).collect();
        let mut commands = Vec::new();
        for old in found {
            let mut block = old.clone();
            change(&mut block)?;
            if block != *old {
                commands.push(Command::ReplaceBlock { block });
            }
        }
        self.text_step(label, commands, &ids)
    }

    fn own_styles(&self) -> Styles {
        self.doc.theme_of(self.doc.document()).styles.clone()
    }

    pub(super) fn add_text(
        &mut self,
        text: &str,
        kind: TextKind,
        after: Option<&str>,
        under: Option<&str>,
    ) -> Result<Response> {
        let who = self.tracked_now();
        let doc = self.doc.document();
        let (section, index) = place_for(doc, after, under)?;
        let place = &doc.sections[section];
        let before = index.checked_sub(1).map(|i| place.blocks[i].id.to_string());

        let lines: Vec<&str> = text.trim_matches(['\r', '\n']).lines().collect();
        if lines.iter().all(|l| l.trim().is_empty()) {
            return Err("Give the text to add.".into());
        }
        if kind.level().is_some() && lines.len() > 1 {
            return Err("A heading is one line. Add the rest as text of its own.".into());
        }
        let mut blocks = Vec::new();
        for text in lines.into_iter().filter(|l| !l.trim().is_empty()) {
            let mut block = new_block(line(text)?)?;
            block
                .set_kind(kind, None, BlockId::generate)
                .map_err(|e| e.to_string())?;
            match (
                blocks.last_mut().map(|b: &mut Block| &mut b.content),
                &mut block.content,
            ) {
                // The lines are the items of one list.
                (
                    Some(BlockContent::List { items, .. }),
                    BlockContent::List { items: more, .. },
                ) => items.append(more),
                _ => blocks.push(block),
            }
        }
        self.one_value_each(&blocks)?;
        if let Some(who) = &who {
            blocks.iter_mut().for_each(|b| b.track_as_new(who));
        }
        let commands = insert(place, index, before.as_deref(), &blocks);
        let ids: Vec<BlockId> = blocks.into_iter().map(|b| b.id).collect();
        let label = match (kind.level(), kind.ordered()) {
            (Some(_), _) => "Add a heading",
            (_, Some(_)) => "Add a list",
            _ => "Add text",
        };
        self.text_step(label, commands, &ids)
    }

    pub(super) fn set_text_kind(
        &mut self,
        blocks: &[String],
        kind: TextKind,
        ids: Vec<BlockId>,
    ) -> Result<Response> {
        let who = self.tracked_now();
        let doc = self.doc.document();
        let found = find_blocks(doc, blocks)?;
        let mut new_ids = ids.into_iter();
        let mut commands = Vec::new();
        let mut answer = Vec::new();
        let mut at = 0;
        while at < found.len() {
            let old = found[at];
            let (si, _) = locate(doc, old.id.as_str())?;
            let section = &doc.sections[si];
            // Paragraphs that follow each other become one list.
            let mut run = 1;
            if kind.ordered().is_some() && !matches!(old.content, BlockContent::List { .. }) {
                let place = |b: &Block| section.blocks.iter().position(|x| x.id == b.id);
                let joins = |a: &Block, b: &Block| {
                    place(b).is_some()
                        && place(b) == place(a).map(|i| i + 1)
                        && !matches!(b.content, BlockContent::List { .. })
                        && b.sidebar == a.sidebar
                };
                while found
                    .get(at + run)
                    .is_some_and(|b| joins(found[at + run - 1], b))
                {
                    run += 1;
                }
            }
            let mut made = Vec::with_capacity(run);
            let mut more = Vec::new();
            for old in &found[at..at + run] {
                let mut block = (*old).clone();
                more = block
                    .set_kind(kind, who.as_ref(), || {
                        new_ids.next().map_or_else(BlockId::generate, Ok)
                    })
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| match old.content {
                        BlockContent::List { .. } => format!(
                            "{} is a list. Make it paragraphs first, then one of them a heading.",
                            old.id
                        ),
                        _ => not_text(old),
                    })?;
                made.push(block);
            }
            let mut first = made.remove(0);
            answer.push(first.id.clone());
            if !made.is_empty() {
                commands.extend(join_lists(doc, section, &mut first, &made));
            } else if first != *old {
                commands.push(Command::ReplaceBlock { block: first });
            }
            if !more.is_empty() {
                answer.extend(more.iter().map(|b| b.id.clone()));
                // Places move as the lists before this one become longer.
                let section = &self.after_commands(&commands)?.sections[si];
                let index = 1 + section
                    .blocks
                    .iter()
                    .position(|b| b.id == old.id)
                    .unwrap_or(0);
                commands.extend(insert(section, index, Some(old.id.as_str()), &more));
            }
            at += run;
        }
        let label = match (kind.level(), kind.ordered()) {
            (Some(_), _) => "Heading",
            (_, Some(_)) => "List",
            _ => "Paragraph",
        };
        self.text_step(label, commands, &answer)
    }

    /// The document as `commands` would leave it.
    fn after_commands(&self, commands: &[Command]) -> Result<Document> {
        let mut doc = self.doc.document().clone();
        for command in commands {
            command
                .clone()
                .apply(&mut doc)
                .map_err(|e| format!("edit refused: {e}"))?;
        }
        Ok(doc)
    }

    /// The places of the words that `format_text` names.
    fn word_places(&self, at: &Words) -> Result<Vec<TextMatch>> {
        let doc = self.doc.document();
        if !at.places.is_empty() {
            if !at.blocks.is_empty() || at.words.is_some() {
                return Err("Give places, or blocks and words, not both.".into());
            }
            let read = |p: &FindPlace| {
                self.text_match(p)
                    .filter(|m| {
                        m.text.footnote.is_none() && !matches!(m.text.slot, TextSlot::Caption)
                    })
                    .ok_or_else(|| {
                        format!("There is no text to format at that place in {}.", p.block)
                    })
            };
            return at.places.iter().map(read).collect();
        }
        let found = find_blocks(doc, &at.blocks)?;
        if let Some(b) = found.iter().find(|b| !b.content.is_text()) {
            return Err(not_text(b));
        }
        let Some(words) = &at.words else {
            return Err("There are no words to look for.".into());
        };
        let options = FindOptions {
            match_case: true,
            ..FindOptions::default()
        };
        let finder = Finder::new(words, options).ok_or("There are no words to look for.")?;
        let ids: BTreeSet<&BlockId> = found.iter().map(|b| &b.id).collect();
        let mut places = Vec::new();
        doc.find(&finder, |m, _, _| {
            if ids.contains(&m.text.block) && m.text.footnote.is_none() {
                places.push(m);
            }
        });
        match places.len() {
            0 => {
                let texts: Vec<String> = found
                    .iter()
                    .map(|b| format!("{} reads \u{201c}{}\u{201d}", b.id, item(b).text))
                    .collect();
                Err(format!(
                    "\u{201c}{words}\u{201d} isn't there. {}.",
                    texts.join("; ")
                ))
            }
            n if n > 1 && !at.every => Err(format!(
                "\u{201c}{words}\u{201d} is there {n} times. Give more of the words round it, or \
                 every: true for all of them."
            )),
            _ => Ok(places),
        }
    }

    fn marks_change(look: WordLook, styles: &Styles) -> Result<MarksChange> {
        let WordLook {
            plain,
            color: text,
            highlight,
            font,
            script,
            style,
            link,
        } = look;
        let read = |v: Option<String>| v.map(|v| or_none(&v, color)).transpose();
        let link_of = |v: &str| {
            Link::new(v).map_err(|_| {
                format!("{v} is no link here. Write https://, mailto: or # and an ID.")
            })
        };
        let script_of = |v: &str| match v {
            "super" => Ok(Script::Super),
            "sub" => Ok(Script::Sub),
            _ => Err(format!("script is super, sub or none, not {v}.")),
        };
        let style_of =
            |v: &str| named_style(styles, StyleKind::Character, v).map(|(id, _)| id.clone());
        Ok(MarksChange {
            color: read(text)?,
            highlight: read(highlight)?,
            font: font
                .map(|v| or_none(&v, |v| Ok(v.to_owned())))
                .transpose()?,
            script: script.map(|v| or_none(&v, script_of)).transpose()?,
            style: style.map(|v| or_none(&v, style_of)).transpose()?,
            link: link.map(|v| or_none(&v, link_of)).transpose()?,
            ..plain
        })
    }

    pub(super) fn format_text(&mut self, at: &Words, look: WordLook) -> Result<Response> {
        let change = Self::marks_change(look, &self.own_styles())?;
        if change.is_empty() {
            return Err("Say how the words should look: bold, italic, color, font, …".into());
        }
        let who = self.tracked_now();
        let label = words_label(&change);
        if at.places.is_empty() && at.words.is_none() {
            if at.every {
                return Err("every goes with words.".into());
            }
            return self.change_blocks(label, &at.blocks, |b| {
                if !b.content.is_text() {
                    return Err(not_text(b));
                }
                b.format_all(&change, who.as_ref());
                Ok(())
            });
        }
        let places = self.word_places(at)?;
        let blocks: Vec<String> = places.iter().map(|m| m.text.block.to_string()).collect();
        self.change_blocks(label, &blocks, |b| {
            let id = b.id.clone();
            for m in places.iter().filter(|m| m.text.block == id) {
                let range = m.start..m.end;
                if !b.format_words(&m.text.slot, &range, &change, who.as_ref()) {
                    return Err(format!("There are no words at that place in {id}."));
                }
            }
            Ok(())
        })
    }

    pub(super) fn format_paragraphs(
        &mut self,
        blocks: &[String],
        look: &ParagraphLook,
    ) -> Result<Response> {
        let styles = self.own_styles();
        let style = look.style.as_deref();
        let style = style
            .map(|v| or_none(v, |v| named_style(&styles, StyleKind::Paragraph, v)))
            .transpose()?;
        let language = look.language.as_deref();
        let language = language
            .map(|v| {
                or_none(v, |v| match v {
                    "en" => Ok(Lang::En),
                    "bn" => Ok(Lang::Bn),
                    "ar" => Ok(Lang::Ar),
                    _ => Err(format!("language is en, bn, ar or none, not {v}.")),
                })
            })
            .transpose()?;
        let spaced = !look.spacing.is_empty();
        let label = match (style, look.align, look.direction, language, spaced) {
            (Some(_), ..) => "Style",
            (_, Some(_), None, None, false) => "Alignment",
            (_, None, Some(_), None, false) => "Text direction",
            (_, None, None, Some(_), false) => "Language",
            (None, None, None, None, false) => {
                return Err(
                    "Say how the paragraphs should stand: style, align, space_before_pt, …".into(),
                );
            }
            _ => "Paragraph spacing",
        };
        let who = self.tracked_now();
        let who = who.as_ref();
        self.change_blocks(label, blocks, |b| {
            let mut fits = true;
            if let Some(style) = style {
                fits &= b.give_style(style, &styles, who);
            }
            if let Some(align) = look.align {
                if matches!(b.content, BlockContent::List { .. }) {
                    return Err(format!("{} is a list, and align is not for lists.", b.id));
                }
                fits &= b.set_align(align, &styles, who);
            }
            if spaced {
                fits &= b.set_spacing(&look.spacing, &styles, who);
            }
            if !fits {
                return Err(not_text(b));
            }
            if let Some(dir) = look.direction {
                b.set_direction(dir, who);
            }
            if let Some(lang) = language {
                b.set_language(lang);
            }
            Ok(())
        })
    }

    pub(super) fn format_list(
        &mut self,
        block: String,
        marker: Option<&str>,
        level: Option<usize>,
        start: Option<u16>,
        continues: Option<bool>,
    ) -> Result<Response> {
        let marker = marker
            .map(|m| {
                Marker::parse(m.trim()).ok_or_else(|| {
                    format!(
                        "{m} is no marker. Write 1, a, A, i or I with a full stop or brackets \
                         (1. a) (i)), 1.1, or one sign as a bullet."
                    )
                })
            })
            .transpose()?;
        if marker.is_none() && start.is_none() && continues.is_none() {
            return Err("Say what to change: marker, start or continues.".into());
        }
        if level.is_some() && marker.is_none() {
            return Err("level goes with marker: whose items it is for.".into());
        }
        let level = level.unwrap_or(1);
        if !(1..=ListLook::MAX_LEVELS).contains(&level) {
            return Err(format!("level is 1 to {}.", ListLook::MAX_LEVELS));
        }
        if start.is_some_and(|n| !(1..=ListLook::MAX_START).contains(&n)) {
            return Err(format!("start is 1 to {}.", ListLook::MAX_START));
        }
        if start.is_some() && continues == Some(true) {
            return Err("Give start or continues, not both.".into());
        }
        let numbered = marker.is_none_or(Marker::is_number);
        if !numbered && level == 1 && (start.is_some() || continues == Some(true)) {
            return Err("Bullets have no first number.".into());
        }
        let change = ListChange {
            marker,
            level: level - 1,
            start,
            continues,
        };
        let who = self.tracked_now();
        self.change_blocks("List format", &[block], |b| {
            if b.mark_list(&change, who.as_ref()) {
                Ok(())
            } else {
                Err(not_text(b))
            }
        })
    }

    pub(super) fn move_list_item(
        &mut self,
        block: String,
        words: Option<&str>,
        item: &[usize],
        inwards: bool,
    ) -> Result<Response> {
        let doc = self.doc.document();
        let (s, b) = locate(doc, &block)?;
        let list = &doc.sections[s].blocks[b];
        if !matches!(list.content, BlockContent::List { .. }) {
            return Err(format!("{} is no list.", list.id));
        }
        let texts: Vec<(Vec<usize>, String)> = list
            .text_slots()
            .into_iter()
            .filter_map(|slot| {
                let text = item_text(list.text_at(&slot)?);
                match slot {
                    TextSlot::Item(path) => Some((path, text)),
                    _ => None,
                }
            })
            .collect();
        let known = || texts.iter().map(|(_, t)| t.clone()).collect::<Vec<_>>();
        let path = match (words.map(str::trim), item) {
            (Some(_), [_, ..]) | (None, []) => {
                return Err("Name the item by words that only it has.".into());
            }
            (None, path) => path.to_vec(),
            (Some(words), []) => {
                let is_one = |t: &&(Vec<usize>, String)| t.1.trim() == words;
                let has = |t: &&(Vec<usize>, String)| !words.is_empty() && t.1.contains(words);
                let mut found: Vec<_> = texts.iter().filter(is_one).collect();
                if found.is_empty() {
                    found = texts.iter().filter(has).collect();
                }
                match found[..] {
                    [(path, _)] => path.clone(),
                    [] => return Err(no_such("item", words, "Items here", &known())),
                    _ => {
                        return Err(format!(
                            "{} items have \u{201c}{words}\u{201d}. Give more of the item's words.",
                            found.len()
                        ));
                    }
                }
            }
        };
        self.change_blocks("List level", &[block], |b| {
            b.move_item(&path, inwards).map_err(|why| match why {
                CantMove::NoItem => {
                    format!("There is no such item. Items here: {}.", known().join(", "))
                }
                CantMove::First => "The first item has none above it to go under.".to_owned(),
                CantMove::Outermost => "That item is at the first level already.".to_owned(),
                CantMove::TooDeep => {
                    format!("A list has at most {} levels.", ListLook::MAX_LEVELS)
                }
            })
        })
    }
}
