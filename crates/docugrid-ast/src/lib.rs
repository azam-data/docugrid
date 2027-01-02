//! DocuGrid Canonical AST (blueprint v2.2 §3, §7 `document.json`).
//!
//! The AST is the single source of truth for a document. The editor never
//! edits it directly: every change is a [`Command`], applied through
//! [`History`], which records the inverse so the change can be undone and
//! redone. Raw Typst markup, raw SQL and raw HTML never appear in it; text is
//! text, formatting is a closed set of marks, and every reference (links,
//! data pills, assets, cross-references) is validated.
//!
//! * [`Document::from_json`] parses with `deny_unknown_fields` and then runs
//!   [`Document::validate`]: limits, ID uniqueness, colours as `#RRGGBB`,
//!   links restricted to `https:`, `mailto:` and `#block`, font names from a
//!   safe character set, and so on.
//! * [`Command`] is the only way to change a document. Each command checks
//!   its input and returns its exact inverse.
//! * [`History`] applies [`Transaction`]s atomically (all commands or none),
//!   with undo, redo, a depth limit and typing coalescing.

mod accept;
mod canvas;
mod cite;
mod command;
mod comments;
mod compare;
mod documents;
mod error;
mod find;
mod format;
mod history;
mod index;
mod list;
mod model;
mod ownlook;
mod restyle;
mod review;
mod rounding;
mod settings;
mod sidebar;
mod splice;
mod style;
mod track;
mod validate;

pub use accept::accept_blocks;
pub use canvas::{
    Canvas, CanvasPage, DrawPlan, Frame, FrameContent, FrameLine, Rect, Shape, TENTHS_PER_MM,
    fits_in_frame,
};
pub use cite::{Citations, RefEntry, RefRun, cite_label, for_each_citation};
pub use command::Command;
pub use compare::{Fate, compare_lists, compare_texts};
pub use documents::{DocumentEntry, DocumentGroup, DocumentId, DocumentList, Removed};
pub use error::AstError;
pub use find::{FindOptions, Finder, TextMatch, TextRef, TextSlot, WordCount};
pub use format::{
    BorderStyle, Indents, ParagraphBorder, ParagraphFormat, TabAlign, TabLeader, TabStop,
};
pub use history::{DEFAULT_HISTORY_LIMIT, History, Transaction, next_stamp};
pub use index::{IndexItem, IndexPlace, index_items, index_mark_at};
pub use list::{Counting, ListLook, Marker, Signs};
pub use model::{
    Align, AssetRef, Block, BlockContent, BlockId, ChartWidth, Citation, CitationStyle, Color,
    Comment, CommentId, CommentReply, ContentsList, Crop, Direction, Document, DocumentDetails,
    DropCap, EndnotePlace, FrameId, IndexTerm, Inline, Lang, Link, ListItem, Marks, ParagraphStyle,
    Placement, SAMPLE_MARK_CHARS, SCHEMA_VERSION, SavedText, Script, Section, SectionColumns,
    SectionId, Source, SourceId, SourceKind, Sparkline, SparklineStyle, TableLayout, TableLines,
    WRAP_GAP_MM, WRAP_TEXT_MM, endnote_number, image_width_mm,
};
pub use ownlook::{DocumentLook, StyleChange, TextPart, TypeChange};
pub use restyle::{CantMove, ListChange, MarksChange, SpacingChange, TextKind};
pub use review::{ReviewChange, ReviewPlace};
pub use rounding::{power_of_ten, round_to_show};
pub use settings::{SETTINGS_TABLE, Setting, SettingValue, date_parts, setting};
pub use sidebar::{Sidebar, SidebarRun, SidebarSide, SidebarText};
pub use splice::Spliced;
pub use style::{
    FormatPart, MAX_STYLES, OwnStyle, StyleId, StyleKind, Styles, styled_blocks, validate_styles,
};
pub use track::{
    BlockLook, BlockTrack, Change, ChangeKind, FormatChange, JoinedText, LookChange, PendingChange,
    StyledAs, Track,
};
pub use validate::Limits;
