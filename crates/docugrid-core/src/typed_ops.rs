//! The warning when an agent or script types a figure itself (rule 5): the
//! app calculates, never the AI. `dgd` asks for [`Session::typed_before`]
//! ahead of each command that changes the file and for [`Session::typed_since`]
//! after it, so a new command is covered without a word. It is a warning,
//! never a refusal, and the window, where a person types, doesn't ask.
//!
//! A figure is warned of once: one that was in the file's texts or charts
//! before, or that its tables, cells or settings have, is no new one. What
//! counts as a figure is in `figures.rs`.

use std::collections::BTreeSet;

use docugrid_ast::{Block, BlockContent, Document, Inline, SettingValue};
use docugrid_calc::CalcValue;
use docugrid_calc::structref::column_letters;
use docugrid_charts::ChartSpec;

use super::Session;
use crate::figures::{Figure, figures};
use crate::host::Host;
use crate::ipc::Request;

/// Most figures named in one warning.
const MAX_SHOWN: usize = 5;

/// What was typed in the file before a command.
#[derive(Debug, Default)]
pub struct TypedBefore {
    known: BTreeSet<(u64, u64)>,
    /// Cells the command writes to that have a formula: sheet, row, column.
    formulas: Vec<(String, i32, i32)>,
    /// Whether the command's text takes live values in braces.
    braces: bool,
}

/// What a command typed itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedFigures {
    /// How many figures.
    pub count: usize,
    /// What to tell the agent: which they are, and what to do instead.
    pub warning: String,
}

/// Whether a command only brings back what was typed before, or starts from
/// another file's text.
fn brings_back(request: &Request) -> bool {
    matches!(
        request,
        Request::Undo
            | Request::Redo
            | Request::CalcUndo
            | Request::CalcRedo
            | Request::RestoreDeleted
            | Request::SettleChanges { .. }
            | Request::NewDocument { .. }
            | Request::TemplateCreate { .. }
    )
}

/// The figures in the words of a text. What isn't typed words, such as a live
/// value, and raised or lowered signs (a note's mark, m²) stand between them.
fn in_words(inlines: &[Inline], out: &mut Vec<Figure>) {
    let mut words = String::new();
    for i in inlines.iter().filter(|i| !i.is_deleted()) {
        match i {
            Inline::Text { text, marks } if marks.script.is_none() => words.push_str(text),
            Inline::LineBreak { .. } => words.push('\n'),
            _ => words.push('\u{fffc}'),
        }
    }
    out.extend(figures(&words));
}

fn in_block(block: &Block, out: &mut Vec<Figure>) {
    block.texts(|_, inlines| in_words(inlines, out));
    if let BlockContent::Image { alt, .. } = &block.content {
        out.extend(figures(alt));
    }
}

fn in_document(doc: &Document, out: &mut Vec<Figure>) {
    out.extend(figures(&doc.title));
    for section in &doc.sections {
        out.extend(section.title.iter().flat_map(|t| figures(t)));
        section.blocks.iter().for_each(|b| in_block(b, out));
    }
    let saved = doc.saved_texts.iter().flat_map(|t| &t.blocks);
    saved.for_each(|b| in_block(b, out));
}

/// The words in the headers, footers and watermarks of a look: each `text` in
/// it that is a text.
fn in_look(look: &serde_json::Value, out: &mut Vec<Figure>) {
    match look {
        serde_json::Value::Object(fields) => {
            for (name, value) in fields {
                match value {
                    serde_json::Value::String(s) if name == "text" => out.extend(figures(s)),
                    _ => in_look(value, out),
                }
            }
        }
        serde_json::Value::Array(all) => all.iter().for_each(|v| in_look(v, out)),
        _ => {}
    }
}

/// The figures of `all` that are new, each once.
fn new_ones(all: impl IntoIterator<Item = Figure>, known: &BTreeSet<(u64, u64)>) -> Vec<Figure> {
    let mut seen = known.clone();
    let new = all.into_iter().filter(|f| seen.insert(f.key()));
    new.collect()
}

/// `42%, Tk 1,300 and 3 more`.
fn listed(figures: &[Figure]) -> String {
    // The two ends of a range are shown as one.
    let mut names: Vec<&str> = figures.iter().map(|f| f.shown.as_str()).collect();
    names.dedup();
    let more = names.len().saturating_sub(MAX_SHOWN);
    names.truncate(MAX_SHOWN);
    let names = names.join(", ");
    match more {
        0 => names,
        n => format!("{names} and {n} more"),
    }
}

/// The numbers a chart draws.
fn chart_numbers(spec: &ChartSpec) -> impl Iterator<Item = f64> {
    let across = spec.x_values.iter().flatten().copied();
    let values = spec.series.iter().flat_map(|s| &s.values);
    across.chain(values.flatten().copied())
}

/// The same as figures; a zero says nothing.
fn chart_figures(spec: &ChartSpec) -> impl Iterator<Item = Figure> {
    chart_numbers(spec)
        .filter(|v| *v != 0.0)
        .map(Figure::of_value)
}

impl<H: Host> Session<H> {
    /// Looks at what is typed in the file before `request` runs; `None` when
    /// it only brings back what was there.
    pub fn typed_before(&self, request: &Request) -> Option<TypedBefore> {
        if brings_back(request) {
            return None;
        }
        let charts = self.doc.charts.charts.values();
        let all = self.typed_words().into_iter();
        let all = all.chain(charts.flat_map(chart_figures));
        Some(TypedBefore {
            known: all.map(|f| f.key()).collect(),
            formulas: self.formulas_under(request),
            braces: matches!(request, Request::AddText { .. } | Request::Insert { .. }),
        })
    }

    /// The figures typed since `before` that nothing in the file has.
    pub fn typed_since(&self, before: &TypedBefore) -> Option<TypedFigures> {
        let set = &self.doc.charts;
        let fixed = set
            .charts
            .iter()
            .filter(|(id, _)| !set.bindings.contains_key(*id));
        let mut words = new_ones(self.typed_words(), &before.known);
        let mut charts: Vec<(&str, Vec<Figure>)> = fixed
            .map(|(id, spec)| {
                let name = spec.name.as_ref().or(spec.title.as_ref()).unwrap_or(id);
                (name.as_str(), new_ones(chart_figures(spec), &before.known))
            })
            .collect();
        let new: Vec<&Figure> = words
            .iter()
            .chain(charts.iter().flat_map(|c| &c.1))
            .collect();
        if !new.is_empty() {
            let data = self.in_data(&new);
            words.retain(|f| !data.contains(&f.key()));
            for (_, values) in &mut charts {
                values.retain(|f| !data.contains(&f.key()));
            }
        }
        charts.retain(|(_, values)| !values.is_empty());

        let mut lines = Vec::new();
        if !words.is_empty() {
            let cell = self.example_cell();
            let edit = if before.braces {
                String::new()
            } else {
                format!(
                    " (so in add_text and insert; in edit it is \
                     {{\"type\":\"data_pill\",\"reference\":\"{cell}\"}})"
                )
            };
            lines.push(format!(
                "Typed by hand, and in no table here: {}. DocuGrid works figures out: put the number or its \
                 formula in a Calc cell, and write that cell in the text as a live value, such as \
                 {{{cell}}}{edit}. Keep a typed figure only if your user gave it to you.",
                listed(&words)
            ));
        }
        for (name, values) in &charts {
            lines.push(format!(
                "Typed into the chart {name}, and in no table here: {}. Put the values in a Calc table, make the \
                 chart with chart_from_table, and give chart_save a binding (table, category_column, \
                 series_columns), so that the chart follows \
                 the table. Keep typed values only if your user gave them to you.",
                listed(values)
            ));
        }
        let lost = before.formulas.iter().filter(|(sheet, row, col)| {
            let calc = &self.doc.calc;
            calc.formula(sheet, *row, *col).is_none()
                && matches!(calc.value(sheet, *row, *col), Ok(CalcValue::Number(_)))
        });
        let lost: Vec<String> = lost
            .map(|(sheet, row, col)| format!("{sheet}!{}{row}", column_letters(*col)))
            .collect();
        if !lost.is_empty() {
            let more = lost.len().saturating_sub(MAX_SHOWN);
            let shown = lost[..lost.len() - more].join(", ");
            let more = if more > 0 {
                format!(" and {more} more")
            } else {
                String::new()
            };
            lines.push(format!(
                "A typed number took the place of a formula in {shown}{more}. undo brings the formula back."
            ));
        }
        let count = words.len() + charts.iter().map(|c| c.1.len()).sum::<usize>() + lost.len();
        (count > 0).then(|| TypedFigures {
            count,
            warning: lines.join(" "),
        })
    }

    /// The figures in the words of all the file's documents and its look.
    fn typed_words(&self) -> Vec<Figure> {
        let mut out = Vec::new();
        for (_, doc) in self.doc.package.documents() {
            in_document(doc, &mut out);
        }
        for spec in self.doc.charts.charts.values() {
            out.extend(spec.title.iter().flat_map(|t| figures(t)));
        }
        if let Ok(look) = serde_json::to_value(&self.doc.theme) {
            in_look(&look, &mut out);
        }
        out
    }

    /// The keys of those of `wanted` that the file's data has: its cells, the
    /// settings of its documents, and the charts that follow a table or view.
    fn in_data(&self, wanted: &[&Figure]) -> BTreeSet<(u64, u64)> {
        let calc = &self.doc.calc;
        let mut found = BTreeSet::new();
        let mut number = |of: f64, shows: &dyn Fn() -> Option<String>| {
            for f in wanted {
                let is = f.is(of)
                    || f.may_show(of)
                        && shows().is_some_and(|s| figures(&s).iter().any(|g| g.key() == f.key()));
                if is {
                    found.insert(f.key());
                }
            }
        };
        let mut texts = Vec::new();
        for (sheet, row, col, value) in calc.filled() {
            match value {
                CalcValue::Number(n) => number(n, &|| calc.formatted(sheet, row, col).ok()),
                CalcValue::Text(t) => texts.extend(figures(&t)),
                _ => {}
            }
        }
        for (_, doc) in self.doc.package.documents() {
            for setting in &doc.settings {
                match &setting.value {
                    SettingValue::Number(n) => number(*n, &|| None),
                    SettingValue::Text(t) => texts.extend(figures(t)),
                    SettingValue::Date(_) => {}
                }
            }
        }
        let set = &self.doc.charts;
        for id in set.bindings.keys() {
            for n in set.charts.get(id).into_iter().flat_map(chart_numbers) {
                number(n, &|| None);
            }
        }
        found.extend(texts.iter().map(Figure::key));
        found
    }

    /// The cells with a formula that `request` types over.
    fn formulas_under(&self, request: &Request) -> Vec<(String, i32, i32)> {
        let (sheet, cells): (_, Vec<(i32, i32)>) = match request {
            Request::CalcSetCell {
                sheet, row, col, ..
            } => (sheet, vec![(*row, *col)]),
            Request::CalcSetCells {
                sheet,
                top,
                left,
                rows,
            } => {
                let rows = (*top..).zip(rows);
                let cells =
                    rows.flat_map(|(r, cells)| (*left..).zip(cells).map(move |(c, _)| (r, c)));
                (sheet, cells.collect())
            }
            _ => return Vec::new(),
        };
        let calc = &self.doc.calc;
        let with = cells
            .into_iter()
            .filter(|(r, c)| calc.formula(sheet, *r, *c).is_some());
        with.map(|(r, c)| (sheet.clone(), r, c)).collect()
    }

    /// A cell to show how a live value is written: a named one, if there is
    /// one.
    fn example_cell(&self) -> String {
        let calc = &self.doc.calc;
        let named = calc.named_ranges().into_iter().find(|n| {
            let at = calc.locate("", &n.refers_to).map(|l| l.range);
            at.is_some_and(|r| (r.top, r.left) == (r.bottom, r.right))
        });
        named.map_or_else(|| "Sheet1!B2".to_owned(), |n| n.name)
    }
}
