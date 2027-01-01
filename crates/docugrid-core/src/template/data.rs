//! The data of a template (Phase 12): tables with sample figures, the key
//! figures worked out from them, pivot tables, and the charts that read
//! them. Written in the template as plain lists; made here into the
//! report's workbook, charts and Data panel views.

use std::collections::{BTreeMap, BTreeSet};

use docugrid_ast::Setting;
use docugrid_calc::{
    CalcError, CalcWorkbook, CellInput, CellLook, CellRange, FormatChange, MergeChange, TableSpec,
};
use docugrid_charts::{ChartBinding, ChartKind, ChartSet};
use docugrid_pipeline::{
    DataQueries, Id, Input as PipelineInput, Limits, Pipeline, Source as DataSource, SourceKind,
};
use serde::{Deserialize, Serialize};

pub use super::pivot::TemplatePivot;
use super::pivot::{Made, Source};
use super::{Report, is_name, replace_places};
use crate::calcdoc::add_table_sheet;
use crate::docsettings::calc_values;
use crate::ipc::SeriesColumn;
use crate::pivot::{column_formats, format_columns};
use crate::samples;
use crate::session::{empty_queries, fill_from_table, new_spec};

/// Most tables, charts and pivot tables of each kind in one template.
pub const MAX_PARTS: usize = 64;
/// Most key figures in one template.
pub const MAX_FIGURES: usize = 256;
/// The sheet the key figures stand on.
const FIGURES_SHEET: &str = "Key figures";

/// A table with its sample figures. It stands on a sheet of its own in
/// Calc, named after it, from cell A1: the column names are row 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TemplateTable {
    /// The columns, from the left.
    pub columns: Vec<TemplateColumn>,
    /// The rows: one value for each column. A number, `true`, `false`,
    /// `null` (an empty cell), or a text; a text that starts with `=` is a
    /// formula, and one can hold `{{name}}`.
    pub rows: Vec<Vec<TemplateCell>>,
    /// How some of the cells look.
    #[serde(default)]
    pub looks: Vec<TemplateLook>,
    /// Cells made into one, e.g. `["A1:B1"]`.
    #[serde(default)]
    pub merges: Vec<String>,
    /// `false` when the figures are to stay as they are (a scale, a list
    /// of steps). Otherwise DocuGrid reminds the writer to replace them.
    #[serde(default = "yes")]
    pub sample: bool,
}

fn yes() -> bool {
    true
}

/// A column of a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TemplateColumn {
    /// Its name, in the first row.
    pub name: String,
    /// The number format of its cells, e.g. `#,##0.00`.
    #[serde(default)]
    pub format: Option<String>,
    /// `left`, `center` or `right`; numbers go right by themselves.
    #[serde(default)]
    pub align: Option<String>,
}

/// What one cell holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TemplateCell {
    /// An empty cell.
    Empty(()),
    /// `true` or `false`.
    Bool(bool),
    /// A number.
    Number(f64),
    /// A text, or a formula when it starts with `=`.
    Text(String),
}

/// How a cell, or a range of cells, looks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TemplateLook {
    /// The cells, e.g. `A6:C6`; row 1 has the column names.
    pub range: String,
    /// Bold, colours, alignment and borders.
    #[serde(default)]
    pub look: CellLook,
    /// Their number format, when it isn't the column's.
    #[serde(default)]
    pub format: Option<String>,
}

/// One figure worked out from the tables, for live values in the text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TemplateFigure {
    /// The formula, e.g. `=SUM(Deposits[Balance])`.
    pub formula: String,
    /// What it is, beside it in Calc; its key when left out.
    #[serde(default)]
    pub label: Option<String>,
    /// Its number format, e.g. `0.0%`.
    #[serde(default)]
    pub format: Option<String>,
}

/// A chart that reads a table or a pivot table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TemplateChart {
    /// What kind of chart; every kind but `scatter`.
    pub kind: ChartKind,
    /// A key of `tables` or `pivots`.
    pub table: String,
    /// The column with the names along the axis (or of the slices).
    #[serde(default)]
    pub category: Option<String>,
    /// The columns that are drawn; `right_axis` for `dual_axis_combo`.
    pub series: Vec<SeriesColumn>,
    /// The title drawn on it.
    #[serde(default)]
    pub title: Option<String>,
    /// Its name in the Charts panel; the title or the key when left out.
    #[serde(default)]
    pub name: Option<String>,
    /// Leave out the rows that say "Total".
    #[serde(default)]
    pub skip_totals: bool,
    /// Write the values on it.
    #[serde(default)]
    pub data_labels: bool,
    /// The bars that are running totals (`waterfall`): 0 is the first.
    #[serde(default)]
    pub totals: Vec<usize>,
    /// Its colours in order, as `#RRGGBB`.
    #[serde(default)]
    pub palette: Vec<String>,
}

/// The data parts of a template, as written.
#[derive(Debug, Clone, Default)]
pub struct TemplateData {
    /// Tables by name.
    pub tables: BTreeMap<String, TemplateTable>,
    /// Key figures by name.
    pub figures: BTreeMap<String, TemplateFigure>,
    /// Pivot tables by the name of the table with their result.
    pub pivots: BTreeMap<String, TemplatePivot>,
    /// Charts by ID.
    pub charts: BTreeMap<String, TemplateChart>,
    /// The tables, pivot tables and figures that the open file has already
    /// ([`TemplateData::fit`]): the document reads the file's.
    pub(super) shared: BTreeSet<String>,
}

/// The data parts as a report has them.
#[derive(Debug)]
pub(crate) struct ReportData {
    pub calc: CalcWorkbook,
    pub charts: ChartSet,
    pub queries: DataQueries,
    /// The marks of the tables with sample figures
    /// ([`docugrid_ast::Document::sample_data`]).
    pub samples: Vec<String>,
}

/// Whether `view` stands right on the Calc table `table`.
pub(super) fn reads_table(queries: &DataQueries, view: &Pipeline, table: &str) -> bool {
    let PipelineInput::Source(source) = &view.input else {
        return false;
    };
    queries.source(source).is_some_and(
        |s| matches!(&s.kind, SourceKind::CalcTable { table: t } if t.eq_ignore_ascii_case(table)),
    )
}

pub(super) fn is_formula(text: &str) -> bool {
    text.trim_start().starts_with('=')
}

fn cell_input(cell: &TemplateCell) -> CellInput {
    match cell {
        TemplateCell::Empty(()) => CellInput::Empty,
        TemplateCell::Bool(b) => CellInput::Bool(*b),
        TemplateCell::Number(n) => CellInput::Number(*n),
        TemplateCell::Text(t) if is_formula(t) => CellInput::Formula(t.trim().to_owned()),
        TemplateCell::Text(t) if t.is_empty() => CellInput::Empty,
        // As typed in Calc: a quote first makes a text of it.
        TemplateCell::Text(t) if t.starts_with("'=") => CellInput::Text(t[1..].to_owned()),
        TemplateCell::Text(t) => CellInput::Text(t.clone()),
    }
}

/// A number typed as text: `1,250.5`.
fn number(text: &str) -> Option<f64> {
    let n = text.trim().replace(',', "").parse::<f64>().ok()?;
    n.is_finite().then_some(n)
}

/// Calc's row number for the table's row `i` (from 0).
fn calc_row(i: usize) -> i32 {
    i32::try_from(i).unwrap_or(i32::MAX - 2) + 2
}

fn calc_column(i: usize) -> i32 {
    i32::try_from(i).unwrap_or(i32::MAX - 1) + 1
}

impl TemplateData {
    /// Every text that may hold `{{name}}`, with where it is.
    pub(super) fn texts_mut(&mut self) -> Vec<(String, &mut String)> {
        let mut out = Vec::new();
        for (name, t) in &mut self.tables {
            for (r, row) in t.rows.iter_mut().enumerate() {
                for (c, cell) in row.iter_mut().enumerate() {
                    if let TemplateCell::Text(text) = cell {
                        out.push((format!("tables.{name}.rows[{r}][{c}]"), text));
                    }
                }
            }
        }
        for (id, c) in &mut self.charts {
            for (key, text) in [("title", &mut c.title), ("name", &mut c.name)] {
                if let Some(text) = text {
                    out.push((format!("charts.{id}.{key}"), text));
                }
            }
        }
        out
    }

    /// Fills in the fields. A cell that is one field and nothing else holds
    /// a number when a number is filled in; never a formula.
    pub(super) fn fill(&mut self, values: &BTreeMap<String, String>) {
        let cells = self.tables.values_mut().flat_map(|t| &mut t.rows).flatten();
        for cell in cells {
            let TemplateCell::Text(text) = cell else {
                continue;
            };
            if !text.contains("{{") {
                continue;
            }
            let whole = text.trim();
            let whole = whole.starts_with("{{") && whole.find("}}") == Some(whole.len() - 2);
            let filled = replace_places(text, values);
            *cell = match number(&filled).filter(|_| whole) {
                Some(n) => TemplateCell::Number(n),
                None if is_formula(&filled) => TemplateCell::Text(format!("'{filled}")),
                None => TemplateCell::Text(filled),
            };
        }
        for (_, text) in self.texts_mut() {
            *text = replace_places(text, values);
        }
    }

    /// Whether a table has a field in one of its cells: what is worked out
    /// from it isn't known until the field is filled in.
    pub(super) fn has_open_cells(&self) -> bool {
        let mut cells = self.tables.values().flat_map(|t| &t.rows).flatten();
        cells.any(|c| matches!(c, TemplateCell::Text(t) if t.contains("{{")))
    }

    /// Whether `name` is a table or a pivot table, whatever its capitals.
    pub(super) fn has_table(&self, name: &str) -> bool {
        let mut names = self.tables.keys().chain(self.pivots.keys());
        names.any(|n| n.eq_ignore_ascii_case(name))
    }

    /// Checks what can be seen without working anything out.
    pub(super) fn check(&self, report: &mut Report) {
        for (what, len, most) in [
            ("tables", self.tables.len(), MAX_PARTS),
            ("pivots", self.pivots.len(), MAX_PARTS),
            ("charts", self.charts.len(), MAX_PARTS),
            ("figures", self.figures.len(), MAX_FIGURES),
        ] {
            if len > most {
                report.error(what, format!("has more than {most} {what}"));
            }
        }
        for (name, t) in &self.tables {
            let at = format!("tables.{name}");
            for (r, row) in t.rows.iter().enumerate() {
                if row.len() != t.columns.len() {
                    report.error(
                        format!("{at}.rows[{r}]"),
                        format!(
                            "has {} values, but the table has {} columns. Use null for an empty cell",
                            row.len(),
                            t.columns.len()
                        ),
                    );
                }
                for (c, cell) in row.iter().enumerate() {
                    let TemplateCell::Text(text) = cell else {
                        continue;
                    };
                    let at = format!("{at}.rows[{r}][{c}]");
                    if is_formula(text) && text.contains("{{") {
                        report.error(at, "a formula can't hold a field. Put the field in a cell of its own and use that cell in the formula");
                    } else if number(text).is_some() {
                        report.warn(at, format!("\"{text}\" is a text. Write it without quotes and commas to make it a number"));
                    }
                }
            }
            for (c, column) in t.columns.iter().enumerate() {
                if column.name.contains("{{") {
                    report.error(
                        format!("{at}.columns[{c}].name"),
                        "a column's name can't hold a field, because formulas and charts name it",
                    );
                }
            }
        }
        for name in self.pivots.keys() {
            if self.tables.keys().any(|t| t.eq_ignore_ascii_case(name)) {
                report.error(
                    format!("pivots.{name}"),
                    "a table has this name too. A pivot table makes a table of its own, so give it another name",
                );
            }
        }
        for (name, f) in &self.figures {
            let at = format!("figures.{name}");
            if !is_formula(&f.formula) {
                report.error(
                    at.clone(),
                    "\"formula\" must start with =, e.g. \"=SUM(Deposits[Balance])\"",
                );
            }
            if !is_name(name) {
                report.error(at, format!("\"{name}\" can't be a figure's name: use a lower-case letter, then lower-case letters, digits or _, at most 40, e.g. \"total_deposits\""));
            }
        }
        for (id, c) in &self.charts {
            let at = format!("charts.{id}");
            if !self.has_table(&c.table) {
                report.error(
                    at,
                    format!(
                        "reads \"{}\", which isn't in \"tables\" or \"pivots\"",
                        c.table
                    ),
                );
            } else if c.kind == ChartKind::Scatter {
                report.error(
                    at,
                    "a template can't hold a scatter chart yet. Use another kind",
                );
            }
        }
    }

    /// Makes the workbook, the charts and the Data panel's views. `None`
    /// when something was wrong; the report says what. Formulas and pivot
    /// tables read `settings`.
    pub(crate) fn build(&self, settings: &[Setting], report: &mut Report) -> Option<ReportData> {
        let mut made = ReportData {
            calc: CalcWorkbook::new(),
            charts: ChartSet::default(),
            queries: empty_queries(),
            samples: Vec::new(),
        };
        self.build_onto(&mut made, settings, report).then_some(())?;
        if !self.tables.is_empty()
            && let Some(blank) = CalcWorkbook::new().sheet_names().first()
        {
            // The empty sheet every workbook starts with.
            let _ = made.calc.delete_sheet(blank);
            made.calc.evaluate();
        }
        Some(made)
    }

    /// Adds them to what `made` has: all but those the file has already.
    /// False when something was wrong; `made` is then half done.
    pub(crate) fn build_onto(
        &self,
        made: &mut ReportData,
        settings: &[Setting],
        report: &mut Report,
    ) -> bool {
        let before = report.errors.len();
        made.calc.set_settings(calc_values(settings));
        self.make_tables(&mut made.calc, report);
        if report.errors.len() > before {
            return false;
        }
        made.calc.evaluate();
        self.make_pivots(made, settings, report);
        self.make_figures(&mut made.calc, report);
        made.calc.evaluate();
        self.make_charts(made, report);
        let is_sample = |name: &str| {
            let mut tables = self.new_tables();
            tables.any(|(n, t)| n.eq_ignore_ascii_case(name) && t.sample && !t.rows.is_empty())
        };
        let pivots = self.pivots.iter().filter(|(_, p)| is_sample(&p.from));
        let tables = self.tables.keys().filter(|name| is_sample(name));
        for name in tables.chain(pivots.map(|(name, _)| name)) {
            made.samples.extend(samples::mark(&made.calc, name));
        }
        report.errors.len() == before
    }

    fn is_new<T>(&self, part: &(&String, &T)) -> bool {
        !self.shared.contains(part.0)
    }

    fn new_tables(&self) -> impl Iterator<Item = (&String, &TemplateTable)> {
        self.tables.iter().filter(|t| self.is_new(t))
    }

    fn make_tables(&self, calc: &mut CalcWorkbook, report: &mut Report) {
        for (name, t) in self.new_tables() {
            if let Err(e) = t.make(calc, name) {
                report.error(format!("tables.{name}"), e.to_string());
            }
        }
        // Formulas last: they may name any of the tables.
        for (name, t) in self.new_tables() {
            let Some(sheet) = calc.table(name).map(|t| t.sheet.clone()) else {
                continue;
            };
            for (r, row) in t.rows.iter().enumerate() {
                for (c, cell) in row.iter().enumerate() {
                    let input = cell_input(cell);
                    if !matches!(input, CellInput::Formula(_)) {
                        continue;
                    }
                    if let Err(e) = calc.set_cell(&sheet, calc_row(r), calc_column(c), input) {
                        report.error(format!("tables.{name}.rows[{r}][{c}]"), e.to_string());
                    }
                }
            }
        }
    }

    fn make_figures(&self, calc: &mut CalcWorkbook, report: &mut Report) {
        let mut figures = self.figures.iter().filter(|f| self.is_new(f)).peekable();
        if figures.peek().is_none() {
            return;
        }
        let sheet = match add_table_sheet(calc, FIGURES_SHEET) {
            Ok(sheet) => sheet,
            Err(e) => {
                report.error("figures", e.to_string());
                return;
            }
        };
        for (i, (name, f)) in figures.enumerate() {
            let row = calc_row(i) - 1;
            let made = f.make(calc, name, &sheet, row);
            if let Err(e) = made {
                report.error(format!("figures.{name}"), e.to_string());
            }
        }
    }

    /// Each pivot table: a view in the Data panel on the table it reads, and
    /// a Calc table with its result, which a refresh fills again.
    fn make_pivots(&self, made: &mut ReportData, settings: &[Setting], report: &mut Report) {
        let mut inputs: BTreeMap<String, Id> = BTreeMap::new();
        for (name, p) in self.pivots.iter().filter(|p| self.is_new(p)) {
            let at = format!("pivots.{name}");
            let result = (|| -> Result<(), String> {
                let source = source_rows(&made.calc, &p.from).ok_or_else(|| {
                    format!("reads the table \"{}\", which isn't in \"tables\"", p.from)
                })?;
                if !self.tables.keys().any(|t| t.eq_ignore_ascii_case(&p.from)) {
                    return Err("must read one of \"tables\", not another pivot table".into());
                }
                let result = p.make(&source, settings)?;
                let key = p.from.to_lowercase();
                let input = match inputs.get(&key) {
                    Some(id) => id.clone(),
                    None => {
                        let id = add_source(made, &p.from)?;
                        inputs.insert(key, id.clone());
                        id
                    }
                };
                let view = made.queries.next_id("pivot")?;
                add_pivot(made, name, p, input, &view, result)
            })();
            if let Err(e) = result {
                report.error(at, e);
            }
        }
        // The same check as opening a file.
        let checked = made
            .queries
            .to_json()
            .and_then(|json| DataQueries::from_json(&json, &Limits::default()));
        if let Err(e) = checked {
            report.error("pivots", e.to_string());
        }
    }

    fn make_charts(&self, made: &mut ReportData, report: &mut Report) {
        for (id, c) in &self.charts {
            match c.make(&made.calc, id) {
                Ok((spec, binding)) => {
                    made.charts.charts.insert(id.clone(), spec);
                    made.charts.bindings.insert(id.clone(), binding);
                }
                Err(e) => report.error(format!("charts.{id}"), e),
            }
        }
        // The same check as opening a file.
        let checked = serde_json::to_vec(&made.charts)
            .map_err(|e| e.to_string())
            .and_then(|json| ChartSet::from_json(&json).map_err(|e| e.to_string()));
        if let Err(e) = checked {
            report.error("charts", e);
        }
    }

    /// What nothing in the document or the other parts uses.
    pub(super) fn warn_unused(&self, used: &[String], report: &mut Report) {
        let mut named: Vec<String> = used.iter().map(|u| u.to_lowercase()).collect();
        named.extend(self.charts.values().map(|c| c.table.to_lowercase()));
        named.extend(self.pivots.values().map(|p| p.from.to_lowercase()));
        named.extend(self.figures.values().map(|f| f.formula.to_lowercase()));
        let cells = self.tables.values().flat_map(|t| &t.rows).flatten();
        named.extend(cells.filter_map(|c| match c {
            TemplateCell::Text(t) if is_formula(t) => Some(t.to_lowercase()),
            _ => None,
        }));
        let parts = [
            ("tables", self.tables.keys().collect::<Vec<_>>()),
            ("pivots", self.pivots.keys().collect()),
            ("figures", self.figures.keys().collect()),
            ("charts", self.charts.keys().collect()),
        ];
        for (part, names) in parts {
            for name in names {
                let lower = name.to_lowercase();
                if !named.iter().any(|n| n.contains(&lower)) {
                    report.warn(format!("{part}.{name}"), "is never used in the document");
                }
            }
        }
    }
}

impl TemplateTable {
    /// The table with all but its formulas.
    fn make(&self, calc: &mut CalcWorkbook, name: &str) -> Result<(), CalcError> {
        calc.check_free_name(name, None)?;
        let sheet = add_table_sheet(calc, name)?;
        let rows = self
            .rows
            .iter()
            .map(|row| {
                let plain = row.iter().map(|c| match cell_input(c) {
                    CellInput::Formula(_) => CellInput::Empty,
                    input => input,
                });
                plain.collect()
            })
            .collect();
        calc.create_table(
            TableSpec {
                name: name.to_owned(),
                sheet: sheet.clone(),
                header_row: 1,
                left_col: 1,
                columns: self.columns.iter().map(|c| c.name.clone()).collect(),
            },
            rows,
        )?;
        let bottom = calc_row(self.rows.len()) - 1;
        for (i, column) in self.columns.iter().enumerate() {
            let col = calc_column(i);
            let cells = |top| CellRange {
                top,
                left: col,
                bottom,
                right: col,
            };
            if let Some(format) = &column.format
                && bottom > 1
            {
                calc.format_range(
                    &sheet,
                    cells(2),
                    &FormatChange::NumberFormat(format.clone()),
                )?;
            }
            if let Some(align) = &column.align {
                calc.format_range(&sheet, cells(1), &FormatChange::Align(align.clone()))?;
            }
        }
        let whole = CellRange {
            top: 1,
            left: 1,
            bottom,
            right: calc_column(self.columns.len()) - 1,
        };
        for l in &self.looks {
            let range = range_in(calc, &sheet, &l.range, whole)?;
            for row in range.top..=range.bottom {
                for col in range.left..=range.right {
                    calc.set_look(&sheet, row, col, &l.look, l.format.as_deref())?;
                }
            }
        }
        for m in &self.merges {
            let range = range_in(calc, &sheet, m, whole)?;
            calc.merge_range(&sheet, range, MergeChange::Merge)?;
        }
        Ok(())
    }
}

/// `text` as cells inside `whole`.
fn range_in(
    calc: &CalcWorkbook,
    sheet: &str,
    text: &str,
    whole: CellRange,
) -> Result<CellRange, CalcError> {
    calc.locate(sheet, text)
        .filter(|l| l.sheet == sheet)
        .map(|l| l.range)
        .filter(|r| r.bottom <= whole.bottom && r.right <= whole.right)
        .ok_or_else(|| {
            CalcError::Cell(format!(
                "\"{text}\" isn't a range inside the table, which is {}",
                whole.a1()
            ))
        })
}

impl TemplateFigure {
    fn make(
        &self,
        calc: &mut CalcWorkbook,
        name: &str,
        sheet: &str,
        row: i32,
    ) -> Result<(), CalcError> {
        let label = self.label.clone().unwrap_or_else(|| name.to_owned());
        calc.set_cell(sheet, row, 1, CellInput::Text(label))?;
        let formula = CellInput::Formula(self.formula.trim().to_owned());
        calc.set_cell(sheet, row, 2, formula)?;
        if let Some(format) = &self.format {
            let cell = CellRange::cell(row, 2);
            calc.format_range(sheet, cell, &FormatChange::NumberFormat(format.clone()))?;
        }
        calc.define_name(name, None, &format!("'{sheet}'!$B${row}"))
    }
}

impl TemplateChart {
    fn make(
        &self,
        calc: &CalcWorkbook,
        id: &str,
    ) -> Result<(docugrid_charts::ChartSpec, ChartBinding), String> {
        let binding = ChartBinding {
            table: self.table.clone(),
            view: None,
            category_column: self.category.clone(),
            series_columns: self.series.iter().map(|s| s.column.clone()).collect(),
            skip_totals: self.skip_totals,
        };
        let mut spec = new_spec(self.kind, &self.series)?;
        fill_from_table(calc, &binding, &mut spec)?;
        spec.title.clone_from(&self.title);
        spec.name = self
            .name
            .clone()
            .or_else(|| self.title.clone())
            .or_else(|| Some(id.to_owned()));
        spec.data_labels = self.data_labels;
        spec.totals.clone_from(&self.totals);
        spec.palette.clone_from(&self.palette);
        spec.validate().map_err(|e| e.to_string())?;
        Ok((spec, binding))
    }
}

/// The values of a table, for a pivot table to read.
fn source_rows(calc: &CalcWorkbook, table: &str) -> Option<Source> {
    let t = calc.table(table)?;
    let rows = (0..t.rows).map(|r| {
        let cells = (0..t.columns.len()).map(|c| {
            let col = t.left_col - 1 + calc_column(c);
            calc.value(&t.sheet, t.header_row + 1 + r, col)
                .unwrap_or(docugrid_calc::CalcValue::Empty)
        });
        cells.collect()
    });
    Some(Source {
        columns: t.columns.clone(),
        rows: rows.collect(),
    })
}

/// A Calc table as a source in the Data panel, unless it is one; answers
/// its view.
fn add_source(made: &mut ReportData, table: &str) -> Result<Id, String> {
    if let Some(view) = made
        .queries
        .pipelines
        .iter()
        .find(|p| p.steps.is_empty() && reads_table(&made.queries, p, table))
    {
        return Ok(view.id.clone());
    }
    let table = made
        .calc
        .table(table)
        .map_or_else(|| table.to_owned(), |t| t.name.clone());
    let source = made.queries.next_id("src")?;
    let view = made.queries.next_id("view")?;
    made.queries.sources.push(DataSource {
        id: source.clone(),
        display_name: format!("Calc: {table}"),
        kind: SourceKind::CalcTable { table },
    });
    made.queries.pipelines.push(Pipeline {
        id: view.clone(),
        input: PipelineInput::Source(source),
        steps: Vec::new(),
        off: Vec::new(),
        name: None,
        pivot: None,
    });
    Ok(view)
}

fn add_pivot(
    made: &mut ReportData,
    name: &str,
    pivot: &TemplatePivot,
    input: Id,
    view: &Id,
    result: Made,
) -> Result<(), String> {
    made.queries.pipelines.push(Pipeline {
        id: view.clone(),
        input: PipelineInput::Pipeline(input),
        steps: result.steps.clone(),
        off: Vec::new(),
        name: Some(name.to_owned()),
        pivot: Some(pivot.layout()),
    });
    let layout = pivot.layout();
    let calc = &mut made.calc;
    let table = (|| {
        calc.check_free_name(name, None)?;
        let sheet = add_table_sheet(calc, name)?;
        calc.create_table(
            TableSpec {
                name: name.to_owned(),
                sheet,
                header_row: 1,
                left_col: 1,
                columns: result.columns,
            },
            result.rows,
        )?;
        format_columns(calc, name, &column_formats(&layout, &result.steps))?;
        calc.set_table_source(name, Some(view.to_string()))
    })();
    table.map_err(|e: CalcError| e.to_string())
}
