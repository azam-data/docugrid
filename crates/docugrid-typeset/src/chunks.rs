//! Laying a long report out in pieces (Phase 6 part 2c).
//!
//! Typst keeps every laid-out page of a document in memory until the
//! document is done, about 1 to 1.7 MB a page at its peak, so one
//! 1,000-page report could not fit the blueprint's 520 MB (§8). A long
//! report is therefore laid out a piece at a time: sections, or parts of a
//! long section, grouped up to [`PIECE_BYTES`] of markup. Each piece is a
//! document of its own with the same prologue; what it needs to know about
//! the others is written in at its start:
//!
//! * the counters where the piece before it ended (page, heading, table,
//!   figure, equation and footnote numbers), so numbering runs on;
//! * for a reference or link to a block in another piece, the text the
//!   reference shows, and a `dgd-goto:<id>` link the joiner turns into a
//!   link to that block ([`crate::merge`]);
//! * for a contents list, a hidden stand-in for every heading or figure of
//!   the whole report, with its number and the page it lands on;
//! * for the index, the page of each place it lists in another piece;
//! * the page count, for footers that show it.
//!
//! Each piece also writes out (`<dg-ci>`) where its own headings, figures,
//! equations and link targets landed and the counters it ended with. A
//! piece is laid out again while what it was given changes (a contents
//! list moving later pages, say), at most [`MAX_SWEEPS`] times. Between
//! pieces the layout caches are emptied, so only one piece is ever held.
//!
//! A section is cut only between blocks, never in columns: after a page
//! break (exact), or before a heading, which then starts a new page.
//!
//! A document of a group ([`crate::group`]) goes this way too, short or
//! long: [`Around`] says what its pages need to know of the other documents.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::{Deserialize, Serialize};
use typst::foundations::{Label, Selector, Value};
use typst::introspection::{Introspector as _, MetadataElem};
use typst::utils::PicoStr;
use typst_layout::PagedDocument;

use crate::compile::{self, Compiled, lit, text};
use crate::job::{Job, JobOutput, Prepared};
use crate::world::{Cancel, SandboxWorld};
use crate::{BlockPages, PageMap, PagePlace, TypesetError};

/// Most markup in one piece (about 80 to 100 pages of text).
pub const PIECE_BYTES: usize = 320 * 1024;

/// Most times a piece is laid out.
pub const MAX_SWEEPS: usize = 4;

static BUDGET: AtomicUsize = AtomicUsize::new(PIECE_BYTES);

/// Sets the piece size (tests and benchmarks; 0 restores the default).
#[doc(hidden)]
pub fn set_piece_bytes(bytes: usize) {
    BUDGET.store(
        if bytes == 0 { PIECE_BYTES } else { bytes },
        Ordering::SeqCst,
    );
}

fn budget() -> usize {
    BUDGET.load(Ordering::SeqCst)
}

/// How a long report is laid out in pieces. Offsets are in bytes from the
/// start of the body (the markup after the prologue).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChunkPlan {
    /// Where the body starts in the markup.
    pub body_start: usize,
    /// The pieces, in order.
    pub pieces: Vec<Piece>,
    /// Headings, figures, equations and link targets, in order.
    pub elems: Vec<Elem>,
}

/// One piece: its section's `#set page(...)` line, then a stretch of body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    /// The `#set page(...)` line of the section the piece starts in.
    pub head: (usize, usize),
    /// The rest of the piece.
    pub rest: (usize, usize),
    /// A `#pagebreak()` that ends the piece, made weak so it does not add
    /// an empty page.
    pub weak_break: Option<usize>,
    /// Whether the piece holds a table of contents, a list of tables, a
    /// list of figures.
    pub outlines: [bool; 3],
}

/// A block other pieces may need to know about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Elem {
    /// Block id.
    pub id: String,
    /// The piece it is in.
    pub piece: usize,
    pub kind: ElemKind,
}

/// What a block is, with what a contents list shows for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ElemKind {
    Heading {
        level: u8,
        text: String,
    },
    Table {
        text: Option<String>,
    },
    Image {
        text: Option<String>,
    },
    Equation,
    /// A paragraph, list or page break that a link goes to, or words the
    /// index lists (Phase 11).
    Anchor,
}

/// What the pages of one document of a group ([`crate::group`]) need to know
/// of what lies around it. The default is a document by itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Around {
    /// The numbers it goes on from.
    pub start: Counters,
    /// Whether an odd number of pages comes before it (for facing pages).
    pub odd_before: bool,
    /// The page count to print, when it isn't the document's own.
    pub total: Option<i64>,
    /// What its contents list shows beside its own headings.
    pub listed: Vec<Listed>,
}

/// An entry of a contents list for something in another document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listed {
    /// Where its link goes, for `dgd-goto:`.
    pub id: String,
    pub level: u8,
    pub text: String,
    /// Its number, as shown.
    pub num: Option<String>,
    /// Its page, as shown.
    pub page: String,
}

/// A place a piece may start.
#[derive(Debug, Clone, Copy)]
struct Start {
    section: usize,
    block: usize,
    at: usize,
    /// 0: a section start or after a page break (exact); 1, 2: before a
    /// heading of that level.
    level: u8,
}

/// Plans the pieces of `compiled` (whose markup still holds the whole
/// report), or `None` when it fits one piece.
pub(crate) fn plan(compiled: &Compiled) -> Option<ChunkPlan> {
    let budget = budget();
    if compiled.body_len <= budget + budget / 4 || compiled.spans.is_empty() {
        return None;
    }
    let mut starts = Vec::new();
    for (si, span) in compiled.spans.iter().enumerate() {
        starts.push(Start {
            section: si,
            block: 0,
            at: span.start,
            level: 0,
        });
        for c in &span.cuts {
            starts.push(Start {
                section: si,
                block: c.block,
                at: c.at,
                level: c.level,
            });
        }
    }
    // Greedy: from each piece start, the furthest start within the budget,
    // preferring an exact one, then a level 1 heading.
    let end = compiled.body_len;
    let mut chosen = vec![0usize];
    let mut cur = 0usize;
    loop {
        let from = starts[cur].at;
        if end - from <= budget {
            break;
        }
        let mut j = cur + 1;
        while j < starts.len() && starts[j].at - from <= budget {
            j += 1;
        }
        if j == cur + 1 {
            // The next start is already past the budget: take it anyway.
            if j >= starts.len() {
                break;
            }
            chosen.push(j);
            cur = j;
            continue;
        }
        let window = cur + 1..j;
        // A contents list costs most to lay out (it carries a stand-in for
        // every heading and figure), so the sections that hold one end
        // their piece rather than share it with body text.
        let lists = |a: usize, b: usize| {
            compiled.spans[a..b]
                .iter()
                .any(|sp| !sp.outlines.is_empty())
        };
        let after_lists = window.clone().find(|&i| {
            let s = starts[i];
            s.block == 0
                && !lists(s.section, s.section + 1)
                && lists(starts[cur].section, s.section)
        });
        let pick = after_lists
            .or_else(|| {
                window
                    .clone()
                    .rev()
                    .find(|&i| starts[i].level == 0 && starts[i].at - from >= budget / 3)
                    .or_else(|| window.clone().rev().find(|&i| starts[i].level == 1))
                    .or_else(|| window.clone().rev().find(|&i| starts[i].level == 0))
            })
            .unwrap_or(j - 1);
        chosen.push(pick);
        cur = pick;
    }
    if chosen.len() < 2 {
        return None;
    }
    let mut pieces = Vec::new();
    for (n, &i) in chosen.iter().enumerate() {
        let s = starts[i];
        let span = &compiled.spans[s.section];
        let stop = chosen.get(n + 1).map_or(end, |&k| starts[k].at);
        let rest_from = if s.block == 0 { span.head_end } else { s.at };
        let weak_break = chosen.get(n + 1).and_then(|&k| {
            let next = starts[k];
            compiled.spans[next.section]
                .cuts
                .iter()
                .find(|c| c.at == next.at && c.level == 0)
                .and_then(|c| c.pagebreak)
        });
        let mut outlines = [false; 3];
        for &(at, list) in compiled.spans.iter().flat_map(|sp| &sp.outlines) {
            if (rest_from..stop).contains(&at) {
                outlines[list as usize] = true;
            }
        }
        pieces.push(Piece {
            head: (span.start, span.head_end),
            rest: (rest_from, stop),
            weak_break,
            outlines,
        });
    }
    let piece_of = |section: usize, block: usize| -> usize {
        chosen
            .iter()
            .rposition(|&i| (starts[i].section, starts[i].block) <= (section, block))
            .unwrap_or(0)
    };
    let elems = compiled
        .elems
        .iter()
        .map(|e| Elem {
            id: e.id.clone(),
            piece: piece_of(e.section, e.block),
            kind: e.kind.clone(),
        })
        .collect();
    Some(ChunkPlan {
        body_start: compiled.markup.len() - compiled.body_len,
        pieces,
        elems,
    })
}

/// The plan that lays `compiled` out in one piece.
pub(crate) fn plan_whole(compiled: &Compiled) -> ChunkPlan {
    let head = compiled
        .spans
        .first()
        .map_or((0, 0), |s| (s.start, s.head_end));
    let mut outlines = [false; 3];
    for &(_, list) in compiled.spans.iter().flat_map(|s| &s.outlines) {
        outlines[list as usize] = true;
    }
    ChunkPlan {
        body_start: compiled.markup.len() - compiled.body_len,
        pieces: vec![Piece {
            head,
            rest: (head.1, compiled.body_len),
            weak_break: None,
            outlines,
        }],
        elems: compiled
            .elems
            .iter()
            .map(|e| Elem {
                id: e.id.clone(),
                piece: 0,
                kind: e.kind.clone(),
            })
            .collect(),
    }
}

/// Whether `id` can stand in the markup and in a link.
fn is_plain_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_:.".contains(&b))
}

impl ChunkPlan {
    /// Checks the offsets against `markup` (the plan crosses into the render
    /// worker).
    fn check(&self, markup: &str) -> Result<(), TypesetError> {
        let bad =
            || TypesetError::Compile(vec!["the layout plan does not fit the document".into()]);
        let body = markup.get(self.body_start..).ok_or_else(bad)?;
        let ok = |a: usize, b: usize| a <= b && body.get(a..b).is_some();
        if self.pieces.is_empty() {
            return Err(bad());
        }
        for p in &self.pieces {
            if !ok(p.head.0, p.head.1) || !ok(p.rest.0, p.rest.1) {
                return Err(bad());
            }
            if let Some(w) = p.weak_break
                && !(w >= p.rest.0
                    && body.get(w..).is_some_and(|t| t.starts_with("#pagebreak()"))
                    && w + "#pagebreak()".len() <= p.rest.1)
            {
                return Err(bad());
            }
        }
        if self
            .elems
            .iter()
            .any(|e| e.piece >= self.pieces.len() || !is_plain_id(&e.id))
        {
            return Err(bad());
        }
        Ok(())
    }
}

/// The numbers where a piece ends: of its last page, heading, table, figure,
/// equation and footnote.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Counters {
    pub page: i64,
    pub heading: Vec<i64>,
    pub table: i64,
    pub image: i64,
    pub eq: i64,
    pub note: i64,
}

/// Where a block landed in its piece.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Landed {
    /// Page within the piece, from 1.
    pub page: usize,
    pub x: f64,
    pub y: f64,
    /// The page number as shown.
    pub shown: String,
    /// The number as a contents list shows it, and as a reference does.
    pub num: Option<String>,
    pub ref_num: Option<String>,
    /// "Table", "Section", ...
    pub supplement: String,
}

/// What a laid-out piece reports.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PieceInfo {
    pub carry: Counters,
    /// The number of its first page, as shown.
    pub first: String,
    pub pages: usize,
    pub landed: BTreeMap<String, Landed>,
}

impl Landed {
    /// What a link to the block is called (as Typst names its own links).
    pub(crate) fn alt(&self, kind: &ElemKind) -> String {
        match (kind, &self.ref_num) {
            (ElemKind::Anchor, _) => format!("Page {}", self.shown),
            (_, Some(n)) if self.supplement.is_empty() => n.clone(),
            (_, Some(n)) => format!("{} {n}", self.supplement),
            (_, None) => format!("{}, Page {}", self.supplement, self.shown),
        }
    }
}

const INFO_FN: &str = concat!(
    "#let dg-info(id) = {\n",
    "  let r = query(label(id))\n",
    "  if r.len() == 0 { return none }\n",
    "  let el = r.first()\n",
    "  let loc = el.location()\n",
    "  let p = loc.position()\n",
    "  let pn = loc.page-numbering()\n",
    "  let pg = numbering(if pn == none { \"1\" } else { pn }, ..counter(page).at(loc))\n",
    "  let num = none\n",
    "  let rnum = none\n",
    "  let sup = none\n",
    "  if el.func() == heading {\n",
    "    sup = el.supplement\n",
    "    if el.numbering != none { num = numbering(el.numbering, ..counter(heading).at(loc)); rnum = num }\n",
    "  } else if el.func() == figure {\n",
    "    sup = el.supplement\n",
    "    if el.numbering != none { num = numbering(el.numbering, ..el.counter.at(loc)); rnum = num }\n",
    "  } else if el.func() == math.equation {\n",
    "    sup = el.supplement\n",
    "    if el.numbering != none {\n",
    "      let v = counter(math.equation).at(loc)\n",
    "      num = numbering(el.numbering, ..v)\n",
    "      rnum = numbering(\"1\", ..v)\n",
    "    }\n",
    "  }\n",
    "  (id, p.page, p.x.pt(), p.y.pt(), pg, num, rnum, sup)\n",
    "}\n",
);

/// The markup of piece `k`, given what is known about the others, and
/// whether everything it needs was known.
fn piece_markup(
    markup: &str,
    plan: &ChunkPlan,
    k: usize,
    infos: &[Option<PieceInfo>],
    around: &Around,
) -> (String, bool) {
    // A document in one piece lists its own headings and figures itself.
    let whole = plan.pieces.len() == 1;
    let body = &markup[plan.body_start..];
    let prologue = &markup[..plan.body_start];
    let piece = &plan.pieces[k];
    let mut complete = true;
    let landed =
        |id: &str, owner: usize| -> Option<&Landed> { infos.get(owner)?.as_ref()?.landed.get(id) };

    // References out of the piece.
    let mut text_of = String::new();
    text_of.push_str(&body[piece.head.0..piece.head.1]);
    text_of.push_str(&body[piece.rest.0..piece.rest.1]);
    let owner: BTreeMap<&str, (usize, &ElemKind)> = plan
        .elems
        .iter()
        .map(|e| (e.id.as_str(), (e.piece, &e.kind)))
        .collect();
    let mut far: BTreeMap<String, Option<String>> = BTreeMap::new();
    for (pat, is_ref) in [("#dg-ref(", true), ("#dg-link(", false)] {
        let mut from = 0;
        while let Some(i) = text_of[from..].find(pat) {
            let at = from + i + pat.len();
            from = at;
            let Some(id) = text_of[at..]
                .strip_prefix('"')
                .and_then(|t| t.split_once('"'))
                .map(|(id, _)| id)
            else {
                continue;
            };
            let Some(&(p, kind)) = owner.get(id) else {
                continue;
            };
            if p == k {
                continue;
            }
            let entry = far.entry(id.to_string()).or_insert(None);
            if is_ref {
                let shown = match landed(id, p) {
                    Some(l) => {
                        let n = l.ref_num.clone().unwrap_or_default();
                        if l.supplement.is_empty() {
                            text(&n)
                        } else {
                            format!("{}#sym.space.nobreak{}", text(&l.supplement), text(&n))
                        }
                    }
                    None => {
                        complete = false;
                        let sup = match kind {
                            ElemKind::Heading { .. } => "Section",
                            ElemKind::Table { .. } => "Table",
                            ElemKind::Image { .. } => "Figure",
                            ElemKind::Equation => "Equation",
                            ElemKind::Anchor => "",
                        };
                        format!("{}#sym.space.nobreak{}", text(sup), text("0"))
                    }
                };
                *entry = Some(format!("[{shown}]"));
            }
        }
    }

    // Contents lists: a stand-in for every heading or figure, and its page.
    let mut phantoms = String::new();
    let mut pages = BTreeMap::new();
    for e in plan.elems.iter().filter(|_| !whole) {
        let (want, call) = match &e.kind {
            ElemKind::Heading { level, text: t } if piece.outlines[0] => (
                true,
                format!(
                    "#heading(level: {level}, numbering: NUM, outlined: true, bookmarked: false)[{}]",
                    text(t)
                ),
            ),
            ElemKind::Table { text: t } if piece.outlines[1] => (
                true,
                format!(
                    "#figure(kind: table, numbering: NUM, outlined: true, caption: {}, [])",
                    t.as_deref()
                        .map_or_else(|| "none".to_string(), |t| format!("[{}]", text(t)))
                ),
            ),
            ElemKind::Image { text: t } if piece.outlines[2] => (
                true,
                format!(
                    "#figure(kind: image, numbering: NUM, outlined: true, caption: {}, [])",
                    t.as_deref()
                        .map_or_else(|| "none".to_string(), |t| format!("[{}]", text(t)))
                ),
            ),
            _ => (false, String::new()),
        };
        if !want {
            continue;
        }
        let (num, shown) = match landed(&e.id, e.piece) {
            Some(l) => (
                l.num
                    .as_ref()
                    .map_or_else(|| "none".to_string(), |n| format!("(..n) => {}", lit(n))),
                l.shown.clone(),
            ),
            None => {
                complete = false;
                ("(..n) => \"0\"".to_string(), "0".to_string())
            }
        };
        let _ = writeln!(phantoms, "{} <dgp:{}>", call.replacen("NUM", &num, 1), e.id);
        pages.insert(e.id.as_str(), shown);
    }

    for e in around.listed.iter().filter(|_| piece.outlines[0]) {
        let num = e
            .num
            .as_ref()
            .map_or_else(|| "none".to_string(), |n| format!("(..n) => {}", lit(n)));
        let _ = writeln!(
            phantoms,
            "#heading(level: {}, numbering: {num}, outlined: true, bookmarked: false)[{}] <dgp:{}>",
            e.level,
            text(&e.text),
            e.id
        );
        pages.insert(&e.id, e.page.clone());
    }

    // The index: the pages of the places in other pieces.
    for call in text_of.split("#dg-ix(").skip(1) {
        let ids = call.split_once(')').map_or(call, |(ids, _)| ids);
        for id in ids.split('"').skip(1).step_by(2) {
            let Some(&(p, _)) = owner.get(id) else {
                continue;
            };
            if p == k || pages.contains_key(id) {
                continue;
            }
            let shown = landed(id, p).map_or_else(
                || {
                    complete = false;
                    "0".to_string()
                },
                |l| l.shown.clone(),
            );
            pages.insert(id, shown);
        }
    }

    // The page count.
    let total = if !text_of.contains(PAGE_COUNT) {
        "none".to_string()
    } else if let Some(n) = around.total {
        n.to_string()
    } else if whole {
        "none".to_string()
    } else {
        let all: Option<Vec<&PieceInfo>> = infos.iter().map(Option::as_ref).collect();
        match all.and_then(|a| a.last().map(|l| l.carry.page)) {
            Some(n) => n.to_string(),
            None => {
                complete = false;
                "0".to_string()
            }
        }
    };

    let dict = |items: Vec<String>| {
        if items.is_empty() {
            "(:)".to_string()
        } else {
            format!("({},)", items.join(", "))
        }
    };
    let far_items = far
        .iter()
        .map(|(id, v)| format!("{}: {}", lit(id), v.as_deref().unwrap_or("none")))
        .collect();
    // Whether a page is a left or a right one goes by the pages before the
    // piece: only odd or even is told, so that one page more or less in an
    // earlier piece does not lay out again a piece that shows no difference.
    let before = if tells_facing(&text_of) {
        let pages: Option<usize> = infos[..k].iter().map(|i| i.as_ref().map(|i| i.pages)).sum();
        complete &= pages.is_some();
        (pages.unwrap_or(0) + usize::from(around.odd_before)) % 2
    } else {
        0
    };
    let unlisted = if whole {
        "#let dg-hx = (:)\n#let dg-fx = (:)\n"
    } else {
        "#let dg-hx = (outlined: false, bookmarked: true)\n#let dg-fx = (outlined: false)\n"
    };
    let defaults = format!(
        "{unlisted}#let dg-ph = {}\n#let dg-far = {}\n#let dg-total = {total}\n#let dg-before = {before}\n",
        dict(
            pages
                .iter()
                .map(|(id, shown)| format!("{}: {}", lit(id), lit(shown)))
                .collect()
        ),
        dict(far_items),
    );

    // The counters where the piece before ended.
    let mut inject = String::new();
    if !phantoms.is_empty() {
        let _ = writeln!(inject, "#place(hide(pdf.artifact[\n{phantoms}]))");
    }
    let carry = if k == 0 {
        Some(around.start.clone())
    } else {
        infos[k - 1].as_ref().map(|i| i.carry.clone())
    };
    let carry = carry.unwrap_or_else(|| {
        complete = false;
        Counters::default()
    });
    let goes_on = k > 0 || carry != Counters::default();
    if goes_on {
        let _ = writeln!(inject, "#counter(page).update({})", carry.page + 1);
    }
    if goes_on || !phantoms.is_empty() {
        let heading = if carry.heading.is_empty() {
            "0".to_string()
        } else {
            format!(
                "({},)",
                carry
                    .heading
                    .iter()
                    .map(i64::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        let _ = writeln!(
            inject,
            "#counter(heading).update({heading})\n#counter(figure.where(kind: table)).update({})\n#counter(figure.where(kind: image)).update({})\n#counter(math.equation).update({})\n#counter(footnote).update({})",
            carry.table, carry.image, carry.eq, carry.note
        );
    }
    let own: Vec<String> = plan
        .elems
        .iter()
        .filter(|e| e.piece == k)
        .map(|e| lit(&e.id))
        .collect();
    inject.push_str(INFO_FN);
    let _ = writeln!(
        inject,
        "#context [#metadata((first: numbering(if here().page-numbering() == none {{ \"1\" }} else {{ here().page-numbering() }}, ..counter(page).get()), page: counter(page).final().first(), heading: counter(heading).final(), table: counter(figure.where(kind: table)).final().first(), image: counter(figure.where(kind: image)).final().first(), eq: counter(math.equation).final().first(), note: counter(footnote).final().first(), items: ({}).map(dg-info))) <dg-ci>]",
        if own.is_empty() {
            String::new()
        } else {
            format!("{},", own.join(", "))
        }
    );

    let mut out = String::with_capacity(
        prologue.len() + defaults.len() + inject.len() + piece.rest.1 - piece.rest.0 + 512,
    );
    out.push_str(&prologue.replacen(compile::CHUNK_DEFAULTS, &defaults, 1));
    out.push_str(&body[piece.head.0..piece.head.1]);
    out.push_str(&inject);
    match piece.weak_break {
        Some(w) => {
            out.push_str(&body[piece.rest.0..w]);
            out.push_str("#pagebreak(weak: true)");
            out.push_str(&body[w + "#pagebreak()".len()..piece.rest.1]);
        }
        None => out.push_str(&body[piece.rest.0..piece.rest.1]),
    }
    (out, complete)
}

/// The markup that prints the page count.
const PAGE_COUNT: &str = "#dg-page-count();";

/// Whether `markup` goes by left and right pages.
fn tells_facing(markup: &str) -> bool {
    markup.contains("dg-before") || markup.contains("dg-pick(")
}

/// Whether the pages of `prepared` show the page count, and whether they go
/// by left and right pages: only then does [`Around`] need to say so.
pub(crate) fn needs(prepared: &Prepared) -> (bool, bool) {
    let start = prepared.chunks.as_ref().map_or(0, |c| c.body_start);
    let body = prepared.markup.get(start..).unwrap_or_default();
    (body.contains(PAGE_COUNT), tells_facing(body))
}

/// Reads the `<dg-ci>` report of a laid-out piece.
fn read_info(document: &PagedDocument) -> Result<PieceInfo, TypesetError> {
    let bad = |what: &str| TypesetError::Compile(vec![format!("layout piece report: {what}")]);
    let label = Label::new(PicoStr::intern("dg-ci")).ok_or_else(|| bad("label"))?;
    let intro = document.introspector();
    let found = intro.query(&Selector::Label(label));
    let meta = found
        .first()
        .and_then(|c| c.to_packed::<MetadataElem>())
        .ok_or_else(|| bad("missing"))?;
    let Value::Dict(d) = &meta.value else {
        return Err(bad("not a dictionary"));
    };
    let int = |k: &str| -> i64 {
        match d.get(k) {
            Ok(Value::Int(i)) => *i,
            _ => 0,
        }
    };
    let heading = match d.get("heading") {
        Ok(Value::Array(a)) => a
            .iter()
            .map(|v| if let Value::Int(i) = v { *i } else { 0 })
            .collect(),
        _ => Vec::new(),
    };
    let carry = Counters {
        page: int("page"),
        heading,
        table: int("table"),
        image: int("image"),
        eq: int("eq"),
        note: int("note"),
    };
    let s = |v: &Value| -> Option<String> {
        match v {
            Value::Str(s) => Some(s.to_string()),
            Value::Content(c) => Some(c.plain_text().to_string()),
            _ => None,
        }
    };
    let f = |v: &Value| -> f64 {
        match v {
            Value::Float(x) => *x,
            Value::Int(i) => *i as f64,
            _ => 0.0,
        }
    };
    let mut landed = BTreeMap::new();
    if let Ok(Value::Array(items)) = d.get("items") {
        for item in items.iter() {
            let Value::Array(v) = item else { continue };
            let v: Vec<&Value> = v.iter().collect();
            let [id, page, x, y, shown, num, rnum, sup] = v[..] else {
                continue;
            };
            let (Some(id), Value::Int(page)) = (s(id), page) else {
                continue;
            };
            landed.insert(
                id,
                Landed {
                    page: usize::try_from(*page).unwrap_or(1).max(1),
                    x: f(x),
                    y: f(y),
                    shown: s(shown).unwrap_or_default(),
                    num: s(num),
                    ref_num: s(rnum),
                    supplement: s(sup).unwrap_or_default(),
                },
            );
        }
    }
    Ok(PieceInfo {
        carry,
        first: d.get("first").ok().and_then(s).unwrap_or_default(),
        pages: document.pages().len(),
        landed,
    })
}

/// What a piece gave for the job.
enum Out {
    Pdf(Vec<u8>),
    Svg(Vec<String>),
    Map(PageMap, Vec<String>),
    Fonts(Vec<usize>),
}

/// Runs `job` on a report laid out in pieces.
pub(crate) fn run(
    prepared: Prepared,
    plan: &ChunkPlan,
    job: &Job,
    cancel: Cancel,
) -> Result<JobOutput, TypesetError> {
    let Prepared {
        markup,
        files,
        fonts,
        figures,
        ..
    } = prepared;
    plan.check(&markup)?;
    let alone = Around::default();
    let around = match job {
        Job::Part { around, .. } => around,
        _ => &alone,
    };
    if around.listed.iter().any(|e| !is_plain_id(&e.id)) {
        return Err(TypesetError::Compile(vec![
            "the group's contents do not fit the document".into(),
        ]));
    }
    let mut world = SandboxWorld::for_document(String::new(), files, fonts, cancel);
    let n = plan.pieces.len();
    let mut used: Vec<Option<String>> = vec![None; n];
    let mut infos: Vec<Option<PieceInfo>> = vec![None; n];
    let mut outs: Vec<Option<Out>> = (0..n).map(|_| None).collect();
    for sweep in 0..MAX_SWEEPS {
        let last = sweep + 1 == MAX_SWEEPS;
        let mut changed = false;
        for k in 0..n {
            let (text, complete) = piece_markup(&markup, plan, k, &infos, around);
            if used[k].as_deref() == Some(text.as_str()) && outs[k].is_some() {
                continue;
            }
            if used[k].as_deref() == Some(text.as_str()) && !complete && !last {
                continue;
            }
            world.set_main(text.clone());
            let compiled = typst::compile::<PagedDocument>(&world);
            let warnings: Vec<String> = compiled
                .warnings
                .iter()
                .map(|w| w.message.to_string())
                .collect();
            let document = compiled.output.map_err(|errs| {
                TypesetError::Compile(errs.iter().map(|e| e.message.to_string()).collect())
            })?;
            let info = read_info(&document)?;
            let before: usize = infos[..k]
                .iter()
                .map(|i| i.as_ref().map_or(0, |i| i.pages))
                .sum();
            outs[k] = if complete || last {
                Some(match job {
                    Job::Pdf { pdf, .. } | Job::Part { pdf, .. } => {
                        let start = k
                            .checked_sub(1)
                            .and_then(|p| infos[p].as_ref())
                            .map_or(0, |i| i.carry.heading.len());
                        Out::Pdf(crate::export_raw(
                            &document,
                            pdf,
                            u16::try_from(start).unwrap_or(0),
                        )?)
                    }
                    Job::Preview { max_pages } => {
                        let options = typst_svg::SvgOptions::default();
                        Out::Svg(
                            document
                                .pages()
                                .iter()
                                .take(max_pages.saturating_sub(before))
                                .map(|p| typst_svg::svg(p, &options))
                                .collect(),
                        )
                    }
                    Job::PageMap => Out::Map(crate::read_page_map(&document), warnings),
                    Job::Join { .. } => Out::Fonts(Vec::new()),
                    Job::UsedFonts => {
                        let mut seen = std::collections::HashSet::new();
                        let mut found = Vec::new();
                        for page in document.pages() {
                            crate::fonts_in(&page.frame, &mut seen, &mut found);
                        }
                        let all = world.font_list();
                        Out::Fonts(
                            found
                                .iter()
                                .filter_map(|f| {
                                    all.iter().position(|g| {
                                        g.data().as_ptr() == f.data().as_ptr()
                                            && g.index() == f.index()
                                    })
                                })
                                .collect(),
                        )
                    }
                })
            } else {
                None
            };
            drop(document);
            typst::comemo::evict(0);
            infos[k] = Some(info);
            used[k] = Some(text);
            changed = true;
        }
        if !changed {
            break;
        }
    }
    let infos: Vec<PieceInfo> = infos
        .into_iter()
        .map(|i| i.ok_or_else(|| TypesetError::Compile(vec!["a piece was not laid out".into()])))
        .collect::<Result<_, _>>()?;
    let outs: Vec<Out> = outs
        .into_iter()
        .map(|o| o.ok_or_else(|| TypesetError::Compile(vec!["a piece was not laid out".into()])))
        .collect::<Result<_, _>>()?;
    let total: usize = infos.iter().map(|i| i.pages).sum();
    let raws = |outs: Vec<Out>| -> Vec<Vec<u8>> {
        outs.into_iter()
            .filter_map(|o| if let Out::Pdf(p) = o { Some(p) } else { None })
            .collect()
    };
    match job {
        Job::Part { .. } => {
            let part = crate::group::part_info(plan, &infos);
            let mut raws = raws(outs);
            let pdf = if raws.len() == 1 {
                raws.remove(0)
            } else {
                crate::compact::save(crate::merge::merge(raws, plan, &infos)?)?
            };
            Ok(JobOutput::Part { pdf, part })
        }
        Job::Join { .. } => Err(TypesetError::Export(vec![
            "a group is joined from finished documents".into(),
        ])),
        Job::Pdf { layers, .. } => {
            let raws = raws(outs);
            let document = crate::merge::merge(raws, plan, &infos)?;
            let (pdf, report) = crate::finish(document, &figures, layers)?;
            Ok(JobOutput::Pdf {
                pdf,
                pages: total,
                warnings: report.warnings,
                layers: report.layers,
            })
        }
        Job::Preview { max_pages } => {
            let mut pages = Vec::new();
            for o in outs {
                if let Out::Svg(s) = o {
                    pages.extend(s);
                }
            }
            pages.truncate(*max_pages);
            Ok(JobOutput::Preview {
                pages,
                page_count: total,
            })
        }
        Job::PageMap => {
            let mut map = PageMap {
                numbers: Vec::new(),
                sections: Vec::new(),
                blocks: Vec::new(),
                layout_warnings: Vec::new(),
            };
            let mut seen_sections = BTreeSet::new();
            let mut offset = 0;
            for (o, info) in outs.into_iter().zip(&infos) {
                if let Out::Map(m, w) = o {
                    map.numbers.extend(m.numbers);
                    for s in m.sections {
                        if seen_sections.insert(s.id.clone()) {
                            map.sections.push(PagePlace {
                                id: s.id,
                                page: s.page + offset,
                            });
                        }
                    }
                    map.blocks.extend(m.blocks.into_iter().map(|b| BlockPages {
                        id: b.id,
                        page: b.page + offset,
                        end: b.end + offset,
                    }));
                    for w in w {
                        if !map.layout_warnings.contains(&w) {
                            map.layout_warnings.push(w);
                        }
                    }
                }
                offset += info.pages;
            }
            Ok(JobOutput::PageMap(map))
        }
        Job::UsedFonts => {
            let mut used = Vec::new();
            for o in outs {
                if let Out::Fonts(f) = o {
                    for i in f {
                        if !used.contains(&i) {
                            used.push(i);
                        }
                    }
                }
            }
            Ok(JobOutput::UsedFonts(used))
        }
    }
}
