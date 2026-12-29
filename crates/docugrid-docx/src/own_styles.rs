//! The report's own styles (Phase 12) as Word's: a paragraph and its words
//! name the style, so a change to it in Word changes them too. Where Word's
//! rules for what comes over a style differ from DocuGrid's (a part the
//! paragraph sets for itself, a heading or a list, which have Word styles
//! already), the look is written out on the text instead.

use std::fmt::Write as _;

use docugrid_ast::{
    Align, Block, BlockContent, BlockId, BlockTrack, Direction, Marks, OwnStyle, ParagraphFormat,
    ParagraphStyle, StyleId, StyleKind, Styles,
};

use super::{Writer, esc};

/// The id of an own style in Word; it can't be one of the export's.
pub(crate) fn word_id(id: &StyleId) -> String {
    format!("Own-{id}")
}

/// How the paragraph being written makes its words look.
#[derive(Default)]
pub(crate) struct ParagraphLook {
    text: Option<Marks>,
    /// Word knows it from the paragraph's style.
    by_word: bool,
}

impl ParagraphLook {
    pub(crate) fn of(block: &Block, styles: &Styles) -> Self {
        Self {
            text: block.style_text(styles).cloned(),
            by_word: word_style(block, styles).is_some(),
        }
    }
}

/// The Word style that `block` can use: its own style, when all that the
/// block sets itself only adds to it.
pub(crate) fn word_style(block: &Block, styles: &Styles) -> Option<String> {
    let BlockContent::Paragraph {
        style: ParagraphStyle::Normal,
        ..
    } = block.content
    else {
        return None;
    };
    let f = &block.format;
    let style = &f.own_style(styles)?.format;
    let indents = |f: &ParagraphFormat| {
        f.indent_start_tenths_mm != 0 || f.indent_end_tenths_mm != 0 || f.first_line_tenths_mm != 0
    };
    let adds = f.not_from_style.is_empty()
        && !(indents(f) && indents(style))
        && !(f.has_flow() && style.has_flow())
        && !(!f.tabs.is_empty() && !style.tabs.is_empty())
        && !(f.border.is_some() && style.border.is_some());
    if adds {
        f.style.as_ref().map(word_id)
    } else {
        None
    }
}

/// Whether a paragraph sets nothing beside its style.
pub(crate) fn is_only_styled(block: &Block) -> bool {
    let only = ParagraphFormat {
        style: block.format.style.clone(),
        ..ParagraphFormat::default()
    };
    block.format == only
        && matches!(
            block.content,
            BlockContent::Paragraph {
                align: Align::Start,
                ..
            }
        )
}

/// What to write on a run so that its words look as their styles and marks
/// say.
pub(crate) struct Words {
    /// The style for words to name.
    pub(crate) style: Option<StyleId>,
    /// The marks to write.
    pub(crate) direct: Marks,
    /// Those to write as "not": the words turn over what a style gives them.
    pub(crate) off: Marks,
    /// Their font, whether or not it is in `direct`.
    pub(crate) font: Option<String>,
}

impl Words {
    pub(crate) fn of(marks: &Marks, paragraph: &ParagraphLook, styles: &Styles) -> Self {
        let own = marks.own_style(styles);
        let base = paragraph.text.as_ref();
        let plain = |direct: Marks| Self {
            style: None,
            font: direct.font.clone(),
            direct,
            off: Marks::default(),
        };
        if own.is_none() && base.is_none() {
            return plain(marks.clone());
        }
        let look = marks.styled(base, styles);
        if base.is_some() && !paragraph.by_word {
            return plain(look);
        }
        // Words of a link name Word's own style for links, so what their
        // own style says is written out.
        let (style, mut direct) = match own {
            Some(own) if marks.link.is_some() => (None, marks.over(&own.text)),
            Some(_) => (marks.style.clone(), marks.clone()),
            None => (None, marks.clone()),
        };
        // Word turns these over between the two styles itself; what is
        // written on the words is meant as it stands.
        let mut off = Marks::default();
        for (written, off, looks) in [
            (&mut direct.bold, &mut off.bold, look.bold),
            (&mut direct.italic, &mut off.italic, look.italic),
            (&mut direct.strike, &mut off.strike, look.strike),
            (&mut direct.small_caps, &mut off.small_caps, look.small_caps),
        ] {
            if *written {
                (*written, *off) = (looks, !looks);
            }
        }
        // But not underlining.
        let both = style.is_some()
            && own.is_some_and(|s| s.text.underline)
            && base.is_some_and(|b| b.underline);
        if direct.underline || both {
            (direct.underline, off.underline) = (look.underline, !look.underline);
        }
        Self {
            style,
            direct,
            off,
            font: look.font,
        }
    }
}

impl Writer<'_> {
    /// `styles`, the export's `word/styles.xml`, with the report's own
    /// styles added.
    pub(crate) fn with_own_styles(&self, mut styles: String) -> String {
        const END: &str = "</w:styles>";
        let own = &self.input.theme.styles;
        if own.is_empty() || !styles.ends_with(END) {
            return styles;
        }
        styles.truncate(styles.len() - END.len());
        let taken = styles.to_lowercase();
        for (id, style) in own {
            let mut name = esc(&style.name);
            if taken.contains(&format!("<w:name w:val=\"{}\"/>", name.to_lowercase())) {
                name.push_str(" (DocuGrid)");
            }
            let (kind, base, props) = match style.kind {
                StyleKind::Paragraph => (
                    "paragraph",
                    "<w:basedOn w:val=\"Normal\"/>",
                    self.paragraph_style_props(style),
                ),
                StyleKind::Character => ("character", "", String::new()),
            };
            let words = self.run_props("", &style.text, None);
            let _ = write!(
                styles,
                "<w:style w:type=\"{kind}\" w:customStyle=\"1\" w:styleId=\"{}\"><w:name w:val=\"{name}\"/>{base}<w:qFormat/>",
                word_id(id)
            );
            for (tag, props) in [("pPr", props), ("rPr", words)] {
                if !props.is_empty() {
                    let _ = write!(styles, "<w:{tag}>{props}</w:{tag}>");
                }
            }
            styles.push_str("</w:style>\n");
        }
        styles.push_str(END);
        styles
    }

    /// The paragraph properties of `style`: those of a paragraph that sets
    /// them all itself.
    fn paragraph_style_props(&self, style: &OwnStyle) -> String {
        let Ok(id) = BlockId::new("style") else {
            return String::new();
        };
        let block = Block {
            id,
            dir: Direction::Auto,
            lang: None,
            span: None,
            sidebar: None,
            format: style.format.clone(),
            track: BlockTrack::NONE,
            content: BlockContent::Paragraph {
                style: ParagraphStyle::Normal,
                align: style.align,
                inlines: Vec::new(),
            },
        };
        self.text_props(&block).0
    }
}
