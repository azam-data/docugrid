//! Commands: the only way the document changes. Each returns its inverse.

use serde::{Deserialize, Serialize};

use crate::model::{
    Block, BlockId, CitationStyle, Comment, CommentId, Document, DocumentDetails, EndnotePlace,
    SavedText, Section, SectionColumns, SectionId, Source, SourceId,
};
use crate::settings::validate_settings;
use crate::validate::{self, Limits, is_object_name};
use crate::{AstError, DocumentLook, ParagraphFormat, Setting, accept_blocks};

/// One edit. Serialisable so the UI (Phase 4) can send commands over typed
/// IPC; every field is validated again here, so a compromised renderer cannot
/// push anything the file format would reject.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Command {
    SetTitle {
        title: String,
    },
    InsertSection {
        index: usize,
        section: Section,
    },
    RemoveSection {
        section: SectionId,
    },
    UpdateSection {
        section: SectionId,
        master_page: String,
        title: Option<String>,
    },
    MoveSection {
        section: SectionId,
        index: usize,
    },
    /// Sets a section's text columns; `None` is one column.
    SetSectionColumns {
        section: SectionId,
        #[serde(default)]
        columns: Option<SectionColumns>,
    },
    /// Makes a section free-layout, changes its frames, or (with `None`)
    /// makes it an ordinary section again (Phase 14). Its blocks must all be
    /// in frames by the end of the transaction.
    SetCanvas {
        section: SectionId,
        #[serde(default)]
        canvas: Option<crate::Canvas>,
    },
    InsertBlock {
        section: SectionId,
        index: usize,
        block: Block,
    },
    RemoveBlock {
        block: BlockId,
    },
    /// Replaces a block's content and attributes; the ID stays the same.
    ReplaceBlock {
        block: Block,
    },
    MoveBlock {
        block: BlockId,
        section: SectionId,
        index: usize,
    },
    /// Sets the spacing and indents of a paragraph, heading or list
    /// (Phase WP) in place of those it had; left out, all automatic.
    SetBlockFormat {
        block: BlockId,
        #[serde(default)]
        format: ParagraphFormat,
    },
    AddComment {
        comment: Comment,
        /// Position in the comment list; `None` appends.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<usize>,
    },
    RemoveComment {
        comment: CommentId,
    },
    ReplaceComment {
        comment: Comment,
    },
    /// Keeps standard text (a disclaimer, say) with the report under a
    /// name, to put in again; one already kept under that name is
    /// replaced where it is.
    SaveText {
        text: SavedText,
        /// Where a new one goes in the list; `None` adds it at the end.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<usize>,
    },
    /// Drops a saved text; what was put in the report from it stays.
    RemoveSavedText {
        name: String,
    },
    /// Adds a source the report cites, or changes the one with its id
    /// where it is (Phase 11).
    SaveSource {
        source: Source,
        /// Where a new one goes in the list; `None` adds it at the end.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<usize>,
    },
    /// Drops a source; citations of it show as broken until it is back.
    RemoveSource {
        source: SourceId,
    },
    SetCitationStyle {
        style: CitationStyle,
    },
    /// Where the endnotes are printed (Phase WP).
    SetEndnotePlace {
        at: EndnotePlace,
    },
    /// Whether changes to the text are tracked from now on (Phase TC).
    SetTrackChanges {
        on: bool,
    },
    /// Author, subject and keywords, all three at once (Phase WP).
    SetDetails {
        details: DocumentDetails,
    },
    /// All of the document's settings (Phase MD).
    SetSettings {
        settings: Vec<Setting>,
    },
    /// All that the document changes of the file's look (Phase MD).
    SetLook {
        look: Box<DocumentLook>,
    },
}

fn check_index(index: usize, len: usize) -> Result<(), AstError> {
    if index > len {
        Err(AstError::OutOfRange { index, len })
    } else {
        Ok(())
    }
}

impl Command {
    /// Applies the command and returns the commands that undo it, in the
    /// order they must be applied. On error the document is unchanged.
    ///
    /// # Errors
    /// Unknown IDs, duplicate IDs, out-of-range positions, invalid content or
    /// limits.
    pub fn apply(self, doc: &mut Document) -> Result<Vec<Command>, AstError> {
        let limits = Limits::default();
        match self {
            Command::SetTitle { title } => {
                validate::validate_title(&title)?;
                let old = std::mem::replace(&mut doc.title, title);
                Ok(vec![Command::SetTitle { title: old }])
            }
            Command::InsertSection { index, section } => {
                check_index(index, doc.sections.len())?;
                if doc.sections.len() >= limits.max_sections {
                    return Err(AstError::Limit("too many sections"));
                }
                if doc.block_count() + section.blocks.len() > limits.max_blocks {
                    return Err(AstError::Limit("too many blocks"));
                }
                validate::validate_section(&section, "section")?;
                if doc.section_index(&section.id).is_some() {
                    return Err(AstError::DuplicateId(section.id.to_string()));
                }
                if let Some(b) = section.blocks.iter().find(|b| doc.locate(&b.id).is_some()) {
                    return Err(AstError::DuplicateId(b.id.to_string()));
                }
                let id = section.id.clone();
                doc.sections.insert(index, section);
                Ok(vec![Command::RemoveSection { section: id }])
            }
            Command::RemoveSection { section } => {
                let si = doc
                    .section_index(&section)
                    .ok_or_else(|| AstError::UnknownSection(section.to_string()))?;
                if doc.sections.len() == 1 {
                    return Err(AstError::LastSection);
                }
                let removed = doc.sections.remove(si);
                let ids: std::collections::HashSet<BlockId> =
                    removed.blocks.iter().map(|b| b.id.clone()).collect();
                let mut inverse = vec![Command::InsertSection {
                    index: si,
                    section: removed,
                }];
                inverse.extend(take_comments(doc, |c| ids.contains(&c.block)));
                Ok(inverse)
            }
            Command::UpdateSection {
                section,
                master_page,
                title,
            } => {
                let si = doc
                    .section_index(&section)
                    .ok_or_else(|| AstError::UnknownSection(section.to_string()))?;
                if !is_object_name(&master_page) {
                    return Err(AstError::Invalid {
                        at: "master_page".into(),
                        reason: "master page name has disallowed characters",
                    });
                }
                let probe = Section {
                    id: section.clone(),
                    master_page: master_page.clone(),
                    title: title.clone(),
                    columns: None,
                    canvas: None,
                    blocks: Vec::new(),
                };
                validate::validate_section(&probe, "section")?;
                let s = &mut doc.sections[si];
                let old_mp = std::mem::replace(&mut s.master_page, master_page);
                let old_title = std::mem::replace(&mut s.title, title);
                Ok(vec![Command::UpdateSection {
                    section,
                    master_page: old_mp,
                    title: old_title,
                }])
            }
            Command::MoveSection { section, index } => {
                let si = doc
                    .section_index(&section)
                    .ok_or_else(|| AstError::UnknownSection(section.to_string()))?;
                check_index(index, doc.sections.len() - 1)?;
                let s = doc.sections.remove(si);
                doc.sections.insert(index, s);
                Ok(vec![Command::MoveSection { section, index: si }])
            }
            Command::SetSectionColumns { section, columns } => {
                let si = doc
                    .section_index(&section)
                    .ok_or_else(|| AstError::UnknownSection(section.to_string()))?;
                if let Some(c) = &columns {
                    validate::check_columns("columns", c)?;
                }
                let old = std::mem::replace(&mut doc.sections[si].columns, columns);
                Ok(vec![Command::SetSectionColumns {
                    section,
                    columns: old,
                }])
            }
            Command::SetCanvas { section, canvas } => {
                let si = doc
                    .section_index(&section)
                    .ok_or_else(|| AstError::UnknownSection(section.to_string()))?;
                if canvas.is_some() && doc.sections[si].columns.is_some() {
                    return Err(AstError::Invalid {
                        at: "canvas".into(),
                        reason: "a free-layout section has no text columns",
                    });
                }
                let old = std::mem::replace(&mut doc.sections[si].canvas, canvas);
                Ok(vec![Command::SetCanvas {
                    section,
                    canvas: old,
                }])
            }
            Command::InsertBlock {
                section,
                index,
                block,
            } => {
                let si = doc
                    .section_index(&section)
                    .ok_or_else(|| AstError::UnknownSection(section.to_string()))?;
                check_index(index, doc.sections[si].blocks.len())?;
                if doc.block_count() >= limits.max_blocks {
                    return Err(AstError::Limit("too many blocks"));
                }
                validate::validate_block(&block, "block")?;
                if doc.locate(&block.id).is_some() {
                    return Err(AstError::DuplicateId(block.id.to_string()));
                }
                let id = block.id.clone();
                doc.sections[si].blocks.insert(index, block);
                Ok(vec![Command::RemoveBlock { block: id }])
            }
            Command::RemoveBlock { block } => {
                let (si, bi) = doc
                    .locate(&block)
                    .ok_or_else(|| AstError::UnknownBlock(block.to_string()))?;
                let removed = doc.sections[si].blocks.remove(bi);
                let section = doc.sections[si].id.clone();
                let mut inverse = vec![Command::InsertBlock {
                    section,
                    index: bi,
                    block: removed,
                }];
                inverse.extend(take_comments(doc, |c| c.block == block));
                Ok(inverse)
            }
            Command::ReplaceBlock { block } => {
                let (si, bi) = doc
                    .locate(&block.id)
                    .ok_or_else(|| AstError::UnknownBlock(block.id.to_string()))?;
                validate::validate_block(&block, "block")?;
                let old = std::mem::replace(&mut doc.sections[si].blocks[bi], block);
                Ok(vec![Command::ReplaceBlock { block: old }])
            }
            Command::MoveBlock {
                block,
                section,
                index,
            } => {
                let (si, bi) = doc
                    .locate(&block)
                    .ok_or_else(|| AstError::UnknownBlock(block.to_string()))?;
                let ti = doc
                    .section_index(&section)
                    .ok_or_else(|| AstError::UnknownSection(section.to_string()))?;
                let target_len = doc.sections[ti].blocks.len() - usize::from(si == ti);
                check_index(index, target_len)?;
                let from_section = doc.sections[si].id.clone();
                let b = doc.sections[si].blocks.remove(bi);
                doc.sections[ti].blocks.insert(index, b);
                Ok(vec![Command::MoveBlock {
                    block,
                    section: from_section,
                    index: bi,
                }])
            }
            Command::SetBlockFormat { block, format } => {
                let (si, bi) = doc
                    .locate(&block)
                    .ok_or_else(|| AstError::UnknownBlock(block.to_string()))?;
                let target = &mut doc.sections[si].blocks[bi];
                let old = std::mem::replace(&mut target.format, format);
                if let Err(e) = validate::check_format("format", target) {
                    target.format = old;
                    return Err(e);
                }
                Ok(vec![Command::SetBlockFormat { block, format: old }])
            }
            Command::AddComment { comment, index } => {
                if doc.comments.len() >= limits.max_comments {
                    return Err(AstError::Limit("too many comments"));
                }
                validate::validate_comment(&comment, "comment")?;
                if doc.comments.iter().any(|c| c.id == comment.id) {
                    return Err(AstError::DuplicateId(comment.id.to_string()));
                }
                if doc.locate(&comment.block).is_none() {
                    return Err(AstError::UnknownBlock(comment.block.to_string()));
                }
                let id = comment.id.clone();
                match index {
                    Some(i) => {
                        check_index(i, doc.comments.len())?;
                        doc.comments.insert(i, comment);
                    }
                    None => doc.comments.push(comment),
                }
                Ok(vec![Command::RemoveComment { comment: id }])
            }
            Command::RemoveComment { comment } => {
                let ci = doc
                    .comments
                    .iter()
                    .position(|c| c.id == comment)
                    .ok_or_else(|| AstError::UnknownComment(comment.to_string()))?;
                let removed = doc.comments.remove(ci);
                Ok(vec![Command::AddComment {
                    comment: removed,
                    index: Some(ci),
                }])
            }
            Command::ReplaceComment { comment } => {
                let ci = doc
                    .comments
                    .iter()
                    .position(|c| c.id == comment.id)
                    .ok_or_else(|| AstError::UnknownComment(comment.id.to_string()))?;
                validate::validate_comment(&comment, "comment")?;
                if doc.locate(&comment.block).is_none() {
                    return Err(AstError::UnknownBlock(comment.block.to_string()));
                }
                let old = std::mem::replace(&mut doc.comments[ci], comment);
                Ok(vec![Command::ReplaceComment { comment: old }])
            }
            Command::SaveText { mut text, index } => {
                accept_blocks(&mut text.blocks);
                text.blocks.iter_mut().for_each(Block::forget_comments);
                validate::validate_saved_text(&text, "text")?;
                let name = text.name.clone();
                let texts = &mut doc.saved_texts;
                if let Some(old) = texts.iter_mut().find(|t| t.is_called(&name)) {
                    let text = std::mem::replace(old, text);
                    return Ok(vec![Command::SaveText { text, index: None }]);
                }
                if texts.len() >= limits.max_saved_texts {
                    return Err(AstError::Limit("too many saved texts"));
                }
                let index = index.unwrap_or(texts.len());
                check_index(index, texts.len())?;
                texts.insert(index, text);
                Ok(vec![Command::RemoveSavedText { name }])
            }
            Command::RemoveSavedText { name } => {
                let index = doc
                    .saved_texts
                    .iter()
                    .position(|t| t.is_called(&name))
                    .ok_or(AstError::UnknownSavedText(name))?;
                let text = doc.saved_texts.remove(index);
                Ok(vec![Command::SaveText {
                    text,
                    index: Some(index),
                }])
            }
            Command::SaveSource { source, index } => {
                validate::validate_source(&source, "source")?;
                let id = source.id.clone();
                let list = &mut doc.sources;
                if let Some(old) = list.iter_mut().find(|s| s.id == id) {
                    let source = std::mem::replace(old, source);
                    return Ok(vec![Command::SaveSource {
                        source,
                        index: None,
                    }]);
                }
                if list.len() >= limits.max_sources {
                    return Err(AstError::Limit("too many sources"));
                }
                let index = index.unwrap_or(list.len());
                check_index(index, list.len())?;
                list.insert(index, source);
                Ok(vec![Command::RemoveSource { source: id }])
            }
            Command::RemoveSource { source } => {
                let index = doc
                    .sources
                    .iter()
                    .position(|s| s.id == source)
                    .ok_or_else(|| AstError::UnknownSource(source.to_string()))?;
                let source = doc.sources.remove(index);
                Ok(vec![Command::SaveSource {
                    source,
                    index: Some(index),
                }])
            }
            Command::SetCitationStyle { style } => {
                let old = std::mem::replace(&mut doc.citation_style, style);
                Ok(vec![Command::SetCitationStyle { style: old }])
            }
            Command::SetTrackChanges { on } => {
                let old = std::mem::replace(&mut doc.track_changes, on);
                Ok(vec![Command::SetTrackChanges { on: old }])
            }
            Command::SetEndnotePlace { at } => {
                let old = std::mem::replace(&mut doc.endnotes_at, at);
                Ok(vec![Command::SetEndnotePlace { at: old }])
            }
            Command::SetDetails { details } => {
                validate::validate_details(&details)?;
                let old = std::mem::replace(&mut doc.details, details);
                Ok(vec![Command::SetDetails { details: old }])
            }
            Command::SetSettings { settings } => {
                validate_settings(&settings)?;
                let old = std::mem::replace(&mut doc.settings, settings);
                Ok(vec![Command::SetSettings { settings: old }])
            }
            Command::SetLook { mut look } => {
                look.validate()?;
                std::mem::swap(&mut doc.look, &mut look);
                Ok(vec![Command::SetLook { look }])
            }
        }
    }
}

/// Removes the comments matching `pred` (comments of a deleted block go with
/// it, as in Word) and returns `AddComment` commands that put each back at its
/// original position. Applied in order (ascending index) they rebuild the
/// exact original comment list.
fn take_comments(doc: &mut Document, pred: impl Fn(&Comment) -> bool) -> Vec<Command> {
    let mut restore = Vec::new();
    let mut kept = Vec::with_capacity(doc.comments.len());
    for (i, c) in std::mem::take(&mut doc.comments).into_iter().enumerate() {
        if pred(&c) {
            restore.push(Command::AddComment {
                comment: c,
                index: Some(i),
            });
        } else {
            kept.push(c);
        }
    }
    doc.comments = kept;
    restore
}
